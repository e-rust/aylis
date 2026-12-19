//! O `WindowsOcr` pelo `Windows.Media.Ocr` (WinRT). Roda na thread do pedido (a do
//! `Ui::background`): as esperas (`join`) bloqueiam só ela. A thread não precisa iniciar o COM:
//! o `windows` entra no apartamento multithread sozinho na primeira ativação.

use aylis_core::Image;
use aylis_core::image::{ImageSource, checked_size};
use aylis_core::providers::{OcrLine, OcrResult};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, IBuffer, InMemoryRandomAccessStream};
use windows::core::HSTRING;

/// O erro do WinRT com o passo em que aconteceu.
fn failed(step: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |e| format!("OCR do Windows: {step}: {}", e.message())
}

/// As línguas com o OCR instalado no Windows.
pub fn languages() -> Vec<String> {
    let Ok(list) = OcrEngine::AvailableRecognizerLanguages() else { return Vec::new() };
    let count = list.Size().unwrap_or(0);
    (0..count).filter_map(|i| list.GetAt(i).ok()).filter_map(|l| l.LanguageTag().ok()).map(|t| t.to_string()).collect()
}

/// O motor da língua (`pt-BR`), ou o das línguas do usuário com `language` vazio.
fn engine(language: &str) -> Result<OcrEngine, String> {
    let language = language.trim();
    let missing = "instale o \"Reconhecimento óptico de caracteres\" da língua em Configurações → Hora e idioma → Idioma";
    if language.is_empty() {
        return OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| format!("o Windows não tem o OCR de nenhuma língua do usuário ({missing})"));
    }
    let lang = Language::CreateLanguage(&HSTRING::from(language)).map_err(|_| format!("língua inválida: '{language}' (use o código BCP-47, como pt-BR)"))?;
    if !OcrEngine::IsLanguageSupported(&lang).unwrap_or(false) {
        return Err(format!("o Windows não tem o OCR da língua '{language}' ({missing})"));
    }
    OcrEngine::TryCreateFromLanguage(&lang).map_err(|_| format!("o Windows não tem o OCR da língua '{language}' ({missing})"))
}

fn buffer_of(bytes: &[u8]) -> Result<IBuffer, String> {
    let writer = DataWriter::new().map_err(failed("o buffer"))?;
    writer.WriteBytes(bytes).map_err(failed("o buffer"))?;
    writer.DetachBuffer().map_err(failed("o buffer"))
}

/// O arquivo de imagem (PNG, JPEG, BMP, GIF, TIFF...) em pixels BGRA sem pré-multiplicar, já
/// virado como diz o EXIF.
fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let stream = InMemoryRandomAccessStream::new().map_err(failed("o arquivo da imagem"))?;
    stream.WriteAsync(&buffer_of(bytes)?).and_then(|op| op.join()).map_err(failed("o arquivo da imagem"))?;
    stream.Seek(0).map_err(failed("o arquivo da imagem"))?;
    let decoder = BitmapDecoder::CreateAsync(&stream).and_then(|op| op.join()).map_err(|_| "OCR do Windows: formato de imagem não reconhecido".to_string())?;
    let (width, height) = (decoder.OrientedPixelWidth().map_err(failed("o tamanho"))?, decoder.OrientedPixelHeight().map_err(failed("o tamanho"))?);
    checked_size(width, height)?;
    let transform = BitmapTransform::new().map_err(failed("a imagem"))?;
    let data = decoder
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Straight, &transform, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)
        .and_then(|op| op.join())
        .map_err(failed("os pixels"))?;
    let pixels = data.DetachPixelData().map_err(failed("os pixels"))?.to_vec();
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("OCR do Windows: os pixels decodificados não batem com o tamanho".into());
    }
    Ok((width, height, pixels))
}

/// Sobre fundo branco: o transparente vira branco (o texto preto sobre fundo transparente de
/// um PNG ficaria preto sobre preto). `premultiplied`: as cores já vêm multiplicadas pelo alfa.
fn flatten(bgra: &mut [u8], premultiplied: bool) {
    for p in bgra.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 255 {
            continue;
        }
        for c in &mut p[..3] {
            let color = if premultiplied { *c as u32 } else { *c as u32 * a / 255 };
            *c = (color + 255 - a).min(255) as u8;
        }
        p[3] = 255;
    }
}

/// Os pixels BGRA opacos da imagem.
fn bgra_of(image: &Image) -> Result<(u32, u32, Vec<u8>), String> {
    let (width, height, mut pixels, premultiplied) = match image.source() {
        ImageSource::Encoded(bytes) => {
            let (w, h, p) = decode(bytes)?;
            (w, h, p, false)
        }
        ImageSource::Bgra { width, height, pixels } => (*width, *height, pixels.clone(), true),
        source => {
            let (w, h, rgba) = source.to_rgba8().ok_or("OCR do Windows: imagem sem pixels")?;
            (w, h, rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(), false)
        }
    };
    if pixels.len() != checked_size(width, height)? {
        return Err(format!("OCR do Windows: a imagem {width} × {height} não tem {} bytes", width as usize * height as usize * 4));
    }
    flatten(&mut pixels, premultiplied);
    Ok((width, height, pixels))
}

/// A imagem reduzida `factor` vezes em cada lado (a média de cada bloco `factor` × `factor`).
fn shrink(width: u32, height: u32, pixels: &[u8], factor: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (width.div_ceil(factor), height.div_ceil(factor));
    let mut out = vec![0u8; w as usize * h as usize * 4];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for sy in y * factor..((y + 1) * factor).min(height) {
                for sx in x * factor..((x + 1) * factor).min(width) {
                    let i = (sy as usize * width as usize + sx as usize) * 4;
                    for (s, &v) in sum.iter_mut().zip(&pixels[i..i + 4]) {
                        *s += v as u32;
                    }
                    n += 1;
                }
            }
            let o = (y as usize * w as usize + x as usize) * 4;
            for (d, s) in out[o..o + 4].iter_mut().zip(sum) {
                *d = (s / n.max(1)) as u8;
            }
        }
    }
    (w, h, out)
}

/// Reconhece o texto de `image` na língua `language` (vazio: as do usuário).
pub fn recognize(image: &Image, language: &str) -> Result<OcrResult, String> {
    let engine = engine(language)?;
    let (mut width, mut height, mut pixels) = bgra_of(image)?;
    // O OCR do Windows recusa imagem maior que `MaxImageDimension` por lado: reduz e devolve
    // os retângulos na escala da original.
    let max = OcrEngine::MaxImageDimension().unwrap_or(4096).max(1);
    let factor = width.max(height).div_ceil(max).max(1);
    if factor > 1 {
        (width, height, pixels) = shrink(width, height, &pixels, factor);
    }
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer_of(&pixels)?, BitmapPixelFormat::Bgra8, width as i32, height as i32).map_err(failed("a imagem"))?;
    let result = engine.RecognizeAsync(&bitmap).and_then(|op| op.join()).map_err(failed("o reconhecimento"))?;
    let scale = factor as f32;
    let mut lines = Vec::new();
    let found = result.Lines().map_err(failed("as linhas"))?;
    for i in 0..found.Size().unwrap_or(0) {
        let Ok(line) = found.GetAt(i) else { continue };
        let text = line.Text().map(|t| t.to_string()).unwrap_or_default();
        // O retângulo da linha é a união dos das palavras.
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        if let Ok(words) = line.Words() {
            for j in 0..words.Size().unwrap_or(0) {
                let Ok(r) = words.GetAt(j).and_then(|w| w.BoundingRect()) else { continue };
                (left, top, right, bottom) = (left.min(r.X), top.min(r.Y), right.max(r.X + r.Width), bottom.max(r.Y + r.Height));
            }
        }
        let line = if left <= right {
            OcrLine { text, x: left * scale, y: top * scale, width: (right - left) * scale, height: (bottom - top) * scale }
        } else {
            OcrLine { text, ..Default::default() }
        };
        lines.push(line);
    }
    let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
    Ok(OcrResult { text, lines })
}
