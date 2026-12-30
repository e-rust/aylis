//! As imagens nas respostas do MCP (o form no designer, a tela do app) e a comparação com uma imagem
//! de referência.

use serde_json::{Value, json};

/// Uma resposta com texto e uma imagem PNG.
pub fn image_result(text: &str, png: &[u8]) -> Value {
    json!({ "content": [{ "type": "text", "text": text }, { "type": "image", "data": base64(png), "mimeType": "image/png" }], "isError": false })
}

pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let n = chunk.iter().enumerate().try_fold(0u32, |n, (i, &c)| Some(n | value(c)? << (18 - 6 * i)))?;
        for i in 0..chunk.len().saturating_sub(1) {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// `compare_image`: a imagem `png` contra a de referência (`reference`, um PNG). Devolve quanto difere,
/// em JSON, e a imagem das diferenças (em vermelho sobre a atual, apagada).
pub fn compare(reference: &str, png: &[u8]) -> Result<(String, Vec<u8>), String> {
    let a = image::load_from_memory(&std::fs::read(&reference).map_err(|e| format!("não consegui ler {reference}: {e}"))?).map_err(|e| format!("{reference}: {e}"))?.to_rgba8();
    let b = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
    let mut diff = image::RgbaImage::new(b.width(), b.height());
    let mut different = 0u64;
    for (x, y, p) in b.enumerate_pixels() {
        let gray = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3 / 2 + 128) as u8;
        let changed = x >= w || y >= h || {
            let q = a.get_pixel(x, y);
            (0..3).any(|i| (p[i] as i32 - q[i] as i32).abs() > 24)
        };
        if changed {
            different += 1;
            diff.put_pixel(x, y, image::Rgba([230, 30, 30, 255]));
        } else {
            diff.put_pixel(x, y, image::Rgba([gray, gray, gray, 255]));
        }
    }
    let total = (b.width() as u64 * b.height() as u64).max(1);
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(diff).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let text = json!({
        "different_percent": (different as f64 * 10000.0 / total as f64).round() / 100.0,
        "reference_size": [a.width(), a.height()],
        "current_size": [b.width(), b.height()],
        "note": "a imagem mostra em vermelho onde a tela atual difere da referência (tamanhos diferentes: o que sobra conta como diferente)"
    });
    Ok((text.to_string(), out))
}

#[cfg(test)]
mod tests {
    /// A captura do app chega em base64 e a comparação a lê de volta.
    #[test]
    fn base64_round_trips() {
        for bytes in [vec![], vec![1u8], vec![1, 2], vec![1, 2, 3], (0..=255u8).collect::<Vec<_>>()] {
            assert_eq!(super::unbase64(&super::base64(&bytes)).unwrap(), bytes);
        }
    }
}
