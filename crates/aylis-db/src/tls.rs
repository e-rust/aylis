//! A criptografia das conexões.

/// Deixa o `ring` como o padrão do `rustls`: com dois motores no programa (o driver do SQL Server
/// traz o dele), quem não escolhe um entraria em pânico.
pub(crate) fn install() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[cfg(feature = "postgres")]
pub(crate) use config::config;

#[cfg(feature = "postgres")]
mod config {
    use std::sync::Arc;

    use aylis_core::providers::{DbError, DbErrorKind};
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme};
    use rustls_platform_verifier::BuilderVerifierExt;

    /// Aceita o certificado de qualquer um: a conexão é criptografada, e só.
    #[derive(Debug)]
    struct Anyone(Arc<CryptoProvider>);

    impl ServerCertVerifier for Anyone {
        fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
            verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
        }

        fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
            verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            self.0.signature_verification_algorithms.supported_schemes()
        }
    }

    pub(crate) fn config(verify: bool, ca_file: &str) -> Result<ClientConfig, DbError> {
        let wrong = |m: String| DbError::new(DbErrorKind::Connection, m);
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let builder = ClientConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions().map_err(|e| wrong(e.to_string()))?;
        if !verify {
            return Ok(builder.dangerous().with_custom_certificate_verifier(Arc::new(Anyone(provider))).with_no_client_auth());
        }
        if ca_file.is_empty() {
            return Ok(builder.with_platform_verifier().map_err(|e| wrong(e.to_string()))?.with_no_client_auth());
        }
        let bad = |e: String| wrong(format!("o ca_file '{ca_file}': {e}"));
        let mut roots = RootCertStore::empty();
        for cert in CertificateDer::pem_file_iter(ca_file).map_err(|e| bad(e.to_string()))? {
            roots.add(cert.map_err(|e| bad(e.to_string()))?).map_err(|e| bad(e.to_string()))?;
        }
        if roots.is_empty() {
            return Err(bad("não tem nenhum certificado".into()));
        }
        Ok(builder.with_root_certificates(roots).with_no_client_auth())
    }
}
