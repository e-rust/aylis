//! O formulário com arquivos (`multipart/form-data`), como o `<form>` de uma página e o `FormData`
//! mandam: lido aos pedaços, de uma memória ou direto da rede.

use std::io::{self, Read};

use aylis_core::messages::t;

use crate::ApiError;

/// O maior começo de uma parte (o nome do campo e o do arquivo).
const HEAD: usize = 16 * 1024;
/// As partes de um formulário: passando disso, é ataque, e não formulário.
const PARTS: usize = 1000;
const CHUNK: usize = 64 * 1024;

/// Um arquivo que veio num campo do formulário (o tipo `file` dos parâmetros).
///
/// O nome e o tipo são os que quem enviou disse: nunca use o nome para montar um caminho, e confira o
/// conteúdo antes de confiar no tipo.
#[derive(Clone, Default, PartialEq)]
pub struct ApiFile {
    /// O nome, sem a pasta.
    pub name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// Sem o conteúdo: ele encheria o log.
impl std::fmt::Debug for ApiFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ApiFile({:?}, {}, {} bytes)", self.name, self.content_type, self.bytes.len())
    }
}

impl ApiFile {
    pub fn new(name: &str, content_type: &str, bytes: Vec<u8>) -> Self {
        Self { name: name.into(), content_type: content_type.into(), bytes }
    }

    /// A extensão em minúsculas (vazia: não tem).
    pub fn extension(&self) -> String {
        extension(&self.name)
    }
}

pub(crate) fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

/// O começo de uma parte do formulário.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApiPart {
    /// O campo.
    pub name: String,
    /// O nome do arquivo, sem a pasta; `None`: é um campo comum.
    pub file_name: Option<String>,
    pub content_type: String,
}

/// O formulário lido uma parte por vez, sem guardar os arquivos na memória (o
/// [`ApiContext::form`](crate::ApiContext::form)). Depois do [`next_part`](Self::next_part), ler daqui
/// é ler o conteúdo da parte.
///
/// ```ignore
/// let mut form = ctx.form()?;
/// while let Some(part) = form.next_part()? {
///     if part.file_name.is_some() {
///         std::io::copy(&mut form, &mut arquivo)?;
///     } else {
///         let valor = form.text()?;
///     }
/// }
/// ```
pub struct ApiForm {
    source: Box<dyn Read + Send>,
    buffer: Vec<u8>,
    at: usize,
    ended: bool,
    /// `\r\n--` e a marca do formulário.
    mark: Vec<u8>,
    parts: usize,
    /// Já passou da última parte.
    done: bool,
}

fn broken() -> ApiError {
    ApiError::bad_request(t("O formulário está incompleto ou malformado"))
}

impl ApiForm {
    /// `content_type`: o do pedido, que tem a marca entre as partes.
    pub fn new(content_type: &str, source: impl Read + Send + 'static) -> Result<Self, ApiError> {
        let kind = content_type.split(';').next().unwrap_or_default().trim();
        let mark = parameter(content_type, "boundary").filter(|b| !b.is_empty() && b.len() <= 200);
        let (true, Some(mark)) = (kind.eq_ignore_ascii_case("multipart/form-data"), mark) else {
            return Err(ApiError::new(415, t("O corpo precisa ser um formulário (Content-Type: multipart/form-data)")));
        };
        // A primeira marca não tem a quebra de linha na frente: com esta, ela é como as outras.
        Ok(Self { source: Box::new(source), buffer: b"\r\n".to_vec(), at: 0, ended: false, mark: format!("\r\n--{mark}").into_bytes(), parts: 0, done: false })
    }

    /// Mais um pedaço da origem; `false`: acabou.
    fn fill(&mut self) -> io::Result<bool> {
        if self.ended {
            return Ok(false);
        }
        self.buffer.drain(..self.at);
        self.at = 0;
        let had = self.buffer.len();
        self.buffer.resize(had + CHUNK, 0);
        let n = loop {
            match self.source.read(&mut self.buffer[had..]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                other => break other,
            }
        };
        self.buffer.truncate(had + *n.as_ref().unwrap_or(&0));
        self.ended = n? == 0;
        Ok(!self.ended)
    }

    fn rest(&self) -> &[u8] {
        &self.buffer[self.at..]
    }

    /// Até o fim da linha (sem ele), com no máximo `most` bytes.
    fn line(&mut self, most: usize) -> Result<Vec<u8>, ApiError> {
        let mut looked = 0;
        loop {
            if let Some(i) = self.rest()[looked..].windows(2).position(|w| w == b"\r\n") {
                let line = self.rest()[..looked + i].to_vec();
                self.at += line.len() + 2;
                return if line.len() > most { Err(broken()) } else { Ok(line) };
            }
            looked = self.rest().len().saturating_sub(1);
            if looked > most || !self.fill()? {
                return Err(broken());
            }
        }
    }

    /// A parte seguinte (o que faltava ler da atual é pulado); `None`: acabou.
    pub fn next_part(&mut self) -> Result<Option<ApiPart>, ApiError> {
        if self.done {
            return Ok(None);
        }
        let mut skip = [0u8; 8192];
        while self.read(&mut skip)? > 0 {}
        self.at += self.mark.len();
        while self.rest().len() < 2 {
            if !self.fill()? {
                return Err(broken());
            }
        }
        if self.rest().starts_with(b"--") {
            self.done = true;
            // O que vem depois não interessa, mas é lido: a conexão fica pronta para o próximo pedido.
            while self.fill()? {
                self.at = self.buffer.len();
            }
            return Ok(None);
        }
        // Só espaços entre a marca e o fim da linha.
        if self.line(HEAD)?.iter().any(|b| !b" \t".contains(b)) {
            return Err(broken());
        }
        self.parts += 1;
        if self.parts > PARTS {
            return Err(ApiError::new(413, t("O formulário tem partes demais")));
        }
        let mut part = ApiPart::default();
        let mut named = false;
        let mut left = HEAD;
        loop {
            let line = self.line(left)?;
            if line.is_empty() {
                break;
            }
            left = left.saturating_sub(line.len());
            let line = String::from_utf8_lossy(&line).into_owned();
            let Some((name, value)) = line.split_once(':') else { return Err(broken()) };
            match name.trim().to_ascii_lowercase().as_str() {
                "content-disposition" => {
                    part.name = parameter(value, "name").map(|n| unescape(&n)).ok_or_else(broken)?;
                    named = true;
                    let encoded = parameter(value, "filename*").and_then(|v| crate::server::decode(v.split_once("''")?.1, false));
                    let file = encoded.or_else(|| parameter(value, "filename").map(|n| unescape(&n)));
                    part.file_name = file.map(|f| f.rsplit(['/', '\\']).next().unwrap_or_default().chars().filter(|c| !c.is_control()).collect());
                }
                "content-type" => part.content_type = value.trim().to_string(),
                _ => {}
            }
        }
        if !named {
            return Err(broken());
        }
        if part.content_type.is_empty() {
            part.content_type = if part.file_name.is_some() { "application/octet-stream" } else { "text/plain" }.into();
        }
        Ok(Some(part))
    }

    /// O conteúdo da parte atual como texto (um campo comum), com até 1 MB.
    pub fn text(&mut self) -> Result<String, ApiError> {
        const MOST: u64 = 1024 * 1024;
        let mut bytes = Vec::new();
        self.by_ref().take(MOST + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MOST {
            return Err(ApiError::new(413, t("Um campo do formulário é grande demais")));
        }
        String::from_utf8(bytes).map_err(|_| broken())
    }
}

/// O conteúdo da parte atual, até a marca seguinte.
impl Read for ApiForm {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.done || out.is_empty() {
            return Ok(0);
        }
        loop {
            let rest = self.rest();
            // A marca inteira, ou o começo dela no fim do que já chegou.
            let stop = rest.iter().enumerate().filter(|(_, b)| **b == b'\r').map(|(i, _)| i).find(|i| {
                let found = &rest[*i..];
                found.starts_with(&self.mark) || self.mark.starts_with(found)
            });
            let ready = stop.unwrap_or(rest.len());
            if ready > 0 {
                let n = ready.min(out.len());
                out[..n].copy_from_slice(&rest[..n]);
                self.at += n;
                return Ok(n);
            }
            if rest.starts_with(&self.mark) {
                return Ok(0);
            }
            if !self.fill()? {
                return Err(io::Error::other(broken()));
            }
        }
    }
}

/// Um parâmetro de um cabeçalho (`form-data; name="a"; filename="b;c.txt"`).
fn parameter(header: &str, wanted: &str) -> Option<String> {
    let mut rest = &header[header.find(';')? + 1..];
    loop {
        let (name, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let end = loop {
                match chars.next()? {
                    // Só o escape das aspas: a `\` de um caminho do Windows é uma letra comum.
                    (_, '\\') if chars.as_str().starts_with('"') => {
                        chars.next();
                        value.push('"');
                    }
                    (i, '"') => break i + 1,
                    (_, c) => value.push(c),
                }
            };
            (value, quoted[end..].split_once(';').map(|(_, n)| n))
        } else {
            let (value, next) = after.split_once(';').map_or((after, None), |(v, n)| (v, Some(n)));
            (value.trim().to_string(), next)
        };
        if name.trim().eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
        rest = next?;
    }
}

/// Desfaz o que os navegadores escapam num nome.
fn unescape(text: &str) -> String {
    text.replace("%22", "\"").replace("%0D", "\r").replace("%0A", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entrega de `0` em `0` bytes: os cortes caem em todo lugar.
    struct Slow(Vec<u8>, usize, usize);
    impl Read for Slow {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let n = self.2.min(out.len()).min(self.0.len() - self.1);
            out[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            Ok(n)
        }
    }

    fn all(body: &[u8], step: usize) -> Result<Vec<(ApiPart, Vec<u8>)>, ApiError> {
        let mut form = ApiForm::new("multipart/form-data; boundary=\"XX\"", Slow(body.to_vec(), 0, step))?;
        let mut out = Vec::new();
        while let Some(part) = form.next_part()? {
            let mut bytes = Vec::new();
            form.read_to_end(&mut bytes)?;
            out.push((part, bytes));
        }
        Ok(out)
    }

    #[test]
    fn the_parts_come_whole_wherever_the_network_cuts() {
        let content = b"a\r\n--X\r\n\r\r\n--\r\nfim\r\n";
        let mut body = b"--XX\r\nContent-Disposition: form-data; name=\"nome\"\r\n\r\nJo\xc3\xa3o\r\n--XX  \r\ncontent-disposition: form-data; name=\"arq%22\"; filename=\"C:\\dados\\a;b \\\"c\\\".txt\"\r\nContent-Type: text/csv\r\n\r\n".to_vec();
        body.extend_from_slice(content);
        body.extend_from_slice(b"\r\n--XX\r\nContent-Disposition: form-data; name=vazio; filename*=utf-8''%C3%A9.txt; filename=\"e.txt\"\r\n\r\n\r\n--XX--\r\nresto");
        for step in [1, 2, 3, 7, 50, 100_000] {
            let parts = all(&body, step).unwrap();
            assert_eq!(parts.len(), 3, "{step}");
            assert_eq!((parts[0].0.name.as_str(), &parts[0].0.file_name, parts[0].1.as_slice()), ("nome", &None, "João".as_bytes()));
            assert_eq!(parts[1].0, ApiPart { name: "arq\"".into(), file_name: Some("a;b \"c\".txt".into()), content_type: "text/csv".into() });
            assert_eq!(parts[1].1, content, "{step}");
            assert_eq!((parts[2].0.file_name.as_deref(), parts[2].1.len()), (Some("é.txt"), 0));
        }
    }

    #[test]
    fn a_broken_form_is_refused() {
        for bad in ["", "--XX", "--XX\r\n", "oi", "--XX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nsem fim", "--XX\r\nContent-Disposition: form-data\r\n\r\n\r\n--XX--", "--XX\r\nX: 1\r\n\r\n\r\n--XX--", "--XXX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n\r\n--XX--"] {
            assert!(all(bad.as_bytes(), 5).is_err(), "{bad:?}");
        }
        let long = format!("--XX\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n\r\n--XX--", "a".repeat(HEAD));
        assert!(all(long.as_bytes(), 1000).is_err());
        assert_eq!(all(&"--XX\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n\r\n".repeat(PARTS + 1).into_bytes(), 1000).unwrap_err().status, 413);
        assert_eq!(all(b"--XX--", 5).unwrap().len(), 0);
        for kind in ["application/json", "multipart/form-data", "multipart/form-data; boundary="] {
            assert_eq!(ApiForm::new(kind, io::empty()).err().map(|e| e.status), Some(415), "{kind}");
        }
    }
}
