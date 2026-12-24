//! O download que continua de onde parou: o pedaço fica em `<arquivo>.part`, com o que diz de qual
//! versão ele é em `<arquivo>.part.json`, e o próximo pedido só busca o resto (`Range`, com o
//! `If-Range`). O servidor que ignora o `Range`, ou cujo arquivo mudou, manda tudo de novo, e o
//! pedaço é jogado fora.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aylis_core::providers::HttpRequest;
use serde::{Deserialize, Serialize};

use super::error::{HttpError, HttpErrorKind};

/// De que versão do arquivo é o pedaço.
#[derive(Serialize, Deserialize)]
struct Info {
    url: String,
    /// O `ETag` forte ou o `Last-Modified`.
    validator: String,
    total: Option<u64>,
}

pub(super) struct Partial {
    path: PathBuf,
    part: PathBuf,
    note: PathBuf,
    url: String,
    /// `None` depois de fechado.
    file: Option<File>,
    info: Option<Info>,
    /// O tamanho do que já há no `.part`.
    have: u64,
    /// De onde o pedido em curso começa.
    from: u64,
    /// O tamanho do arquivo inteiro, quando o servidor diz.
    pub total: Option<u64>,
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(end);
    path.with_file_name(name)
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim()).filter(|v| !v.is_empty())
}

/// O que identifica esta versão do arquivo sem dúvida: juntar dois pedaços de versões diferentes
/// estragaria o arquivo.
fn validator(headers: &[(String, String)]) -> Option<String> {
    // Compactado na hora, os bytes podem mudar de uma resposta para a outra.
    if header(headers, "content-encoding").is_some_and(|e| !e.eq_ignore_ascii_case("identity")) {
        return None;
    }
    if let Some(tag) = header(headers, "etag").filter(|t| t.starts_with('"')) {
        return Some(tag.to_string());
    }
    // A data só serve se o arquivo não mudou no mesmo segundo da resposta.
    let changed = header(headers, "last-modified")?;
    (header(headers, "date")? != changed).then(|| changed.to_string())
}

/// O começo e o total de um `Content-Range: bytes 10-19/20`.
fn content_range(text: &str) -> Option<(u64, u64, Option<u64>)> {
    let (range, total) = text.trim().strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    Some((first.trim().parse().ok()?, last.trim().parse().ok()?, if total.trim() == "*" { None } else { Some(total.trim().parse().ok()?) }))
}

impl Partial {
    /// Um pedido que dá para continuar: um `GET` simples, sem o `Range` do próprio app.
    pub fn accepts(request: &HttpRequest) -> bool {
        request.method == "GET" && request.body.is_empty() && request.header_value("range").is_none()
    }

    fn fault(&self, e: std::io::Error) -> HttpError {
        HttpError::new(HttpErrorKind::File, format!("HTTP: {}: {e}", self.path.display()))
    }

    /// Abre (ou cria) o pedaço, só para este pedido.
    pub fn open(path: &Path, url: &str) -> Result<Self, HttpError> {
        let mut p = Self { path: path.to_path_buf(), part: beside(path, ".part"), note: beside(path, ".part.json"), url: url.to_string(), file: None, info: None, have: 0, from: 0, total: None };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| p.fault(e))?;
        }
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&p.part).map_err(|e| p.fault(e))?;
        // Um pedido acabado de cancelar ainda pode estar soltando o arquivo.
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
                Err(TryLockError::WouldBlock) => return Err(HttpError::new(HttpErrorKind::File, format!("HTTP: {} já está sendo baixado", path.display()))),
                // Um disco de rede pode não ter a trava: segue sem ela.
                Err(TryLockError::Error(_)) => break,
            }
        }
        p.have = file.metadata().map_err(|e| p.fault(e))?.len();
        p.info = std::fs::read(&p.note).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(|i: &Info| i.url == url && !i.validator.contains(['\r', '\n']));
        p.file = Some(file);
        Ok(p)
    }

    /// Os cabeçalhos do pedido: o resto do arquivo, se houver de onde continuar.
    pub fn ask(&mut self, request: &mut HttpRequest) {
        request.headers.retain(|(k, _)| !k.eq_ignore_ascii_case("range") && !k.eq_ignore_ascii_case("if-range"));
        // Compactada, a resposta não teria as posições do arquivo.
        request.set_header("Accept-Encoding", "identity");
        self.from = 0;
        let Some(info) = self.info.as_ref().filter(|i| self.have > 0 && i.total.is_none_or(|t| self.have <= t)) else { return };
        // Já inteiro (o programa fechou antes de renomear): o último byte confirma a versão.
        self.from = if info.total == Some(self.have) { self.have - 1 } else { self.have };
        request.set_header("Range", format!("bytes={}-", self.from));
        request.set_header("If-Range", info.validator.clone());
    }

    /// Acerta o pedaço com a resposta. `false`: ela não serve, e o pedido vai de novo, do começo.
    pub fn answered(&mut self, status: u16, headers: &[(String, String)]) -> Result<bool, HttpError> {
        let length = header(headers, "content-length").and_then(|v| v.parse::<u64>().ok());
        if self.from > 0 && status == 416 {
            self.info = None;
            return Ok(false);
        }
        if status == 206 {
            let range = header(headers, "content-range").and_then(content_range);
            let known = self.info.as_ref().and_then(|i| i.total);
            let same = header(headers, "etag").is_none_or(|t| !t.starts_with('"') || self.info.as_ref().is_some_and(|i| !i.validator.starts_with('"') || i.validator == t));
            match range {
                Some((first, last, total)) if self.from > 0 && first == self.from && same && last >= first && total.is_none_or(|t| last + 1 == t && known.is_none_or(|k| k == t)) => {
                    self.total = total.or(known);
                    let file = self.file.as_mut().ok_or_else(closed)?;
                    return file.set_len(self.from).and_then(|()| file.seek(SeekFrom::End(0))).map(|_| true).map_err(|e| self.fault(e));
                }
                _ if self.from > 0 => {
                    self.info = None;
                    return Ok(false);
                }
                // Uma parte que ninguém pediu.
                _ => return Err(HttpError::new(HttpErrorKind::Other, "HTTP: o servidor mandou só uma parte do arquivo")),
            }
        }
        // O arquivo inteiro: o pedaço de antes não serve mais.
        self.from = 0;
        self.info = None;
        let encoded = header(headers, "content-encoding").is_some_and(|e| !e.eq_ignore_ascii_case("identity"));
        self.total = length.filter(|_| !encoded);
        // Sem a nota antes de esvaziar: uma queda aqui não deixa a nota velha com o pedaço novo.
        let _ = std::fs::remove_file(&self.note);
        let file = self.file.as_mut().ok_or_else(closed)?;
        file.set_len(0).and_then(|()| file.rewind()).map_err(|e| self.fault(e))?;
        if let Some(validator) = validator(headers) {
            let info = Info { url: self.url.clone(), validator, total: self.total };
            // Sem a nota, o download segue; só não daria para continuar.
            let _ = std::fs::write(&self.note, serde_json::to_vec(&info).unwrap_or_default());
            self.info = Some(info);
        }
        Ok(true)
    }

    /// Quanto do arquivo já estava aqui.
    pub fn from(&self) -> u64 {
        self.from
    }

    pub fn file(&mut self) -> Result<&mut File, HttpError> {
        self.file.as_mut().ok_or_else(closed)
    }

    /// Chegou tudo: o arquivo ganha o nome certo.
    pub fn finish(mut self) -> Result<PathBuf, HttpError> {
        let file = self.file.take().ok_or_else(closed)?;
        let size = file.sync_all().and_then(|()| file.metadata()).map_err(|e| self.fault(e))?.len();
        if let Some(total) = self.total.filter(|t| *t != size) {
            return Err(HttpError::new(HttpErrorKind::Network, format!("HTTP: a resposta parou no meio ({size} de {total} bytes)")));
        }
        drop(file);
        std::fs::rename(&self.part, &self.path).map_err(|e| self.fault(e))?;
        let _ = std::fs::remove_file(&self.note);
        Ok(self.path)
    }

    /// Parou no meio. O pedaço só fica se der para continuar dele.
    pub fn stop(mut self, keep: bool) {
        self.file = None;
        if !keep || self.info.is_none() {
            let _ = std::fs::remove_file(&self.part);
            let _ = std::fs::remove_file(&self.note);
        }
    }
}

fn closed() -> HttpError {
    HttpError::new(HttpErrorKind::File, "HTTP: o arquivo do download já foi fechado")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_tells_the_version_of_a_file() {
        let v = |list: &[(&str, &str)]| validator(&list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>());
        assert_eq!(v(&[("etag", "\"a\"")]).as_deref(), Some("\"a\""));
        assert_eq!(v(&[("etag", "W/\"a\"")]), None);
        assert_eq!(v(&[("etag", "\"a\""), ("content-encoding", "gzip")]), None);
        assert_eq!(v(&[("last-modified", "x"), ("date", "y")]).as_deref(), Some("x"));
        assert_eq!((v(&[("last-modified", "x"), ("date", "x")]), v(&[("last-modified", "x")]), v(&[])), (None, None, None));
        assert_eq!(content_range("bytes 10-19/20"), Some((10, 19, Some(20))));
        assert_eq!((content_range("bytes 10-19/*"), content_range("bytes */20"), content_range("lixo")), (Some((10, 19, None)), None, None));
    }
}
