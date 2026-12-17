//! O HTTPS direto na API: o certificado lido dos arquivos e trocado sozinho quando eles mudam (a
//! renovação do Let's Encrypt), sem reiniciar.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::ring::default_provider;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// De quanto em quanto tempo ver se os arquivos mudaram.
const CHECK: Duration = Duration::from_secs(30);

type Stamp = [Option<(SystemTime, u64)>; 2];

pub(crate) struct Https {
    cert: PathBuf,
    key: PathBuf,
    current: RwLock<Arc<ServerConfig>>,
}

/// Um caminho relativo é ao lado do executável, como a pasta do `ApiFiles`.
fn full(path: &str) -> PathBuf {
    let path = Path::new(path.trim());
    match std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(path))) {
        Some(beside) if path.is_relative() => beside,
        _ => path.to_path_buf(),
    }
}

fn read(cert: &Path, key: &Path) -> Result<Arc<ServerConfig>, String> {
    let wrong = |path: &Path, e: String| format!("{}: {e}", path.display());
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert).map_err(|e| wrong(cert, e.to_string()))?.collect::<Result<_, _>>().map_err(|e| wrong(cert, e.to_string()))?;
    if chain.is_empty() {
        return Err(wrong(cert, "não tem nenhum certificado (o tls_cert é um PEM)".into()));
    }
    let secret = PrivateKeyDer::from_pem_file(key).map_err(|e| wrong(key, format!("não é uma chave em PEM: {e}")))?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain, secret)
        .map_err(|e| format!("o tls_cert e o tls_key não servem juntos: {e}"))?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

impl Https {
    pub fn new(cert: &str, key: &str) -> Result<Self, String> {
        let (cert, key) = (full(cert), full(key));
        let current = RwLock::new(read(&cert, &key)?);
        Ok(Self { cert, key, current })
    }

    pub fn acceptor(&self) -> TlsAcceptor {
        TlsAcceptor::from(self.current.read().unwrap_or_else(|e| e.into_inner()).clone())
    }

    fn stamp(&self) -> Stamp {
        [&self.cert, &self.key].map(|p| std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len()))))
    }

    /// Troca o certificado quando os arquivos mudam; um que não serve (gravado pela metade) deixa o
    /// de antes.
    pub async fn watch(self: Arc<Self>) {
        let mut seen = self.stamp();
        loop {
            tokio::time::sleep(CHECK).await;
            let https = self.clone();
            let Ok((now, changed)) = tokio::task::spawn_blocking(move || {
                let now = https.stamp();
                (now, (now != seen).then(|| https.reload()))
            })
            .await
            else {
                return;
            };
            match changed {
                None => {}
                Some(Ok(())) => {
                    seen = now;
                    aylis_core::stderr_line!("API: o certificado foi trocado");
                }
                Some(Err(e)) => {
                    // Outra mudança nos arquivos tenta de novo; sem ela, avisar uma vez basta.
                    seen = now;
                    aylis_core::stderr_line!("API: o certificado mudou e não serve; continua o de antes: {e}");
                }
            }
        }
    }

    fn reload(&self) -> Result<(), String> {
        let config = read(&self.cert, &self.key)?;
        *self.current.write().unwrap_or_else(|e| e.into_inner()) = config;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_certificate_leaves_the_one_from_before() {
        let dir = std::env::temp_dir().join(format!("aylis_api_certificate_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).display().to_string();
        assert!(Https::new(&path("nada.crt"), &path("nada.key")).is_err());
        let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        std::fs::write(path("localhost.crt"), made.cert.pem()).unwrap();
        std::fs::write(path("localhost.key"), made.signing_key.serialize_pem()).unwrap();
        let https = Https::new(&path("localhost.crt"), &path("localhost.key")).unwrap();
        let before = https.current.read().unwrap().clone();
        https.reload().unwrap();
        let after = https.current.read().unwrap().clone();
        assert!(!Arc::ptr_eq(&before, &after));
        // Gravado pela metade.
        std::fs::write(path("localhost.crt"), &made.cert.pem()[..60]).unwrap();
        assert!(https.reload().unwrap_err().contains("localhost.crt"));
        assert!(Arc::ptr_eq(&after, &https.current.read().unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
