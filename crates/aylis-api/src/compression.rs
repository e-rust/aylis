//! A compactação do que sai: o que quem chama aceita, o gzip e o Brotli.

use std::io::{Read, Write};

use hyper::body::Bytes;
use hyper::header::HeaderMap;

use crate::model::ApiCompression;

/// Menor que isto, compactar não compensa.
pub(crate) const PACK_ABOVE: usize = 1024;
/// O nível do Brotli na hora da resposta: menor que o gzip e tão rápido quanto. O máximo fica para a
/// publicação.
#[cfg(feature = "brotli")]
const BROTLI_LEVEL: i32 = 5;

/// Uma forma de compactar, com o lugar dela em [`Packed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Encoding {
    Gzip,
    Brotli,
}

impl Encoding {
    /// O valor do `Content-Encoding`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Brotli => "br",
        }
    }

    /// O fim do `ETag`: o compactado é outro conteúdo.
    pub fn mark(self) -> &'static str {
        match self {
            Self::Gzip => "-gz",
            Self::Brotli => "-br",
        }
    }
}

/// O mesmo conteúdo em cada forma, feita para o primeiro que a pede; `None`: não compensa.
pub(crate) type Packed = [std::sync::OnceLock<Option<Bytes>>; 2];

/// O que o `Accept-Encoding` de um pedido aceita, com a preferência (0: não aceita).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Accepts {
    gzip: f32,
    brotli: f32,
}

impl Accepts {
    pub fn new(headers: &HeaderMap) -> Self {
        let (mut gzip, mut brotli, mut others) = (None, None, 0.0);
        for item in headers.get_all("accept-encoding").iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')) {
            let (name, parameters) = item.split_once(';').unwrap_or((item, ""));
            let quality = parameters.split(';').find_map(|p| p.trim().strip_prefix("q=").or_else(|| p.trim().strip_prefix("Q="))).map_or(Some(1.0), |q| q.trim().parse::<f32>().ok());
            // Um valor que não é número não é uma permissão.
            let quality = quality.filter(|q| (0.0..=1.0).contains(q)).unwrap_or(0.0);
            match name.trim().to_ascii_lowercase().as_str() {
                "gzip" | "x-gzip" => gzip = Some(quality),
                "br" => brotli = Some(quality),
                "*" => others = quality,
                _ => {}
            }
        }
        Self { gzip: gzip.unwrap_or(others), brotli: brotli.unwrap_or(others) }
    }

    /// Como responder com este modo; `None`: sem compactar.
    pub fn choose(self, mode: ApiCompression) -> Option<Encoding> {
        match mode {
            ApiCompression::None => None,
            ApiCompression::Brotli if self.brotli > 0.0 && self.brotli >= self.gzip => Some(Encoding::Brotli),
            _ => (self.gzip > 0.0).then_some(Encoding::Gzip),
        }
    }
}

/// O conteúdo compactado; `None`: não compensa.
pub(crate) fn pack(bytes: &[u8], encoding: Encoding) -> Option<Bytes> {
    if bytes.len() < PACK_ABOVE {
        return None;
    }
    let out = match encoding {
        Encoding::Gzip => {
            let mut out = flate2::write::GzEncoder::new(Vec::with_capacity(bytes.len() / 3), flate2::Compression::default());
            out.write_all(bytes).ok()?;
            out.finish().ok()?
        }
        Encoding::Brotli => brotli(bytes)?,
    };
    (out.len() < bytes.len() / 10 * 9).then(|| out.into())
}

#[cfg(feature = "brotli")]
fn brotli(bytes: &[u8]) -> Option<Vec<u8>> {
    let params = brotli::enc::BrotliEncoderParams { quality: BROTLI_LEVEL, size_hint: bytes.len(), ..Default::default() };
    let mut out = Vec::with_capacity(bytes.len() / 4);
    brotli::BrotliCompress(&mut &*bytes, &mut out, &params).ok()?;
    Some(out)
}

/// Sem a feature, o servidor nem liga com `compression = brotli`.
#[cfg(not(feature = "brotli"))]
fn brotli(_: &[u8]) -> Option<Vec<u8>> {
    None
}

/// O `.br` que veio pronto é mesmo o deste conteúdo: um esquecido de uma versão anterior entregaria
/// o arquivo velho.
#[cfg(feature = "brotli")]
pub(crate) fn is_brotli_of(ready: &[u8], bytes: &[u8]) -> bool {
    let mut open = brotli::Decompressor::new(ready, 16 * 1024);
    let (mut rest, mut part) = (bytes, vec![0; 64 * 1024]);
    loop {
        match open.read(&mut part) {
            Ok(0) => return rest.is_empty(),
            Ok(n) => match rest.split_at_checked(n) {
                Some((same, after)) if *same == part[..n] => rest = after,
                _ => return false,
            },
            Err(_) => return false,
        }
    }
}

#[cfg(not(feature = "brotli"))]
pub(crate) fn is_brotli_of(_: &[u8], _: &[u8]) -> bool {
    false
}

/// O gzip de dentro do programa, aberto.
pub(crate) fn open_gzip(packed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = flate2::read::GzDecoder::new(packed).read_to_end(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_caller_accepts() {
        use Encoding::{Brotli, Gzip};
        let choose = |text: &str, mode| {
            let mut headers = HeaderMap::new();
            if !text.is_empty() {
                headers.insert("accept-encoding", text.parse().unwrap());
            }
            Accepts::new(&headers).choose(mode)
        };
        for (text, gzip, brotli) in [
            ("", None, None),
            ("gzip, deflate, br, zstd", Some(Gzip), Some(Brotli)),
            ("br", None, Some(Brotli)),
            ("gzip", Some(Gzip), Some(Gzip)),
            ("GZIP;q=0.5, br;q=0", Some(Gzip), Some(Gzip)),
            ("gzip;q=1.0, br;q=0.5", Some(Gzip), Some(Gzip)),
            ("br;q=0.8, gzip;q=0.8", Some(Gzip), Some(Brotli)),
            ("*", Some(Gzip), Some(Brotli)),
            ("identity;q=1, *;q=0", None, None),
            ("*;q=0.5, gzip;q=0", None, Some(Brotli)),
            ("gzip;q=0.000", None, None),
            ("gzip;q=x", None, None),
        ] {
            assert_eq!(choose(text, ApiCompression::Gzip), gzip, "{text}");
            assert_eq!(choose(text, ApiCompression::Brotli), brotli, "{text}");
            assert_eq!(choose(text, ApiCompression::None), None, "{text}");
        }
    }

    #[cfg(feature = "brotli")]
    #[test]
    fn a_ready_file_of_another_version_is_not_used() {
        let text = "conteúdo da página ".repeat(5000);
        let ready = pack(text.as_bytes(), Encoding::Brotli).unwrap();
        assert!(is_brotli_of(&ready, text.as_bytes()));
        for other in [text.replace("página", "pagina"), text.clone() + "x", text[..text.len() - 1].to_string(), String::new()] {
            assert!(!is_brotli_of(&ready, other.as_bytes()));
        }
        assert!(!is_brotli_of(b"lixo", text.as_bytes()) && !is_brotli_of(&ready[..ready.len() / 2], text.as_bytes()));
    }
}
