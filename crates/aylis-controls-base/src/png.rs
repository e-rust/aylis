//! O PNG comprimido, pelo crate `image` que os controles já levam. O do núcleo
//! ([`aylis_core::image::encode_png`]) é sem compressão, para as imagens pequenas do sistema: uma
//! captura de tela nele tem o tamanho dos pixels.

use aylis_core::{Image, ImageSource};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};

/// Pixels RGBA (`width × height`, sem pré-multiplicar) num PNG comprimido. `None` se `rgba` não
/// tem o tamanho ou a imagem passa dos limites ([`aylis_core::image::checked_size`]). Uma imagem
/// grande leva tempo: numa thread (`ui.background`), a tela não espera.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if aylis_core::image::checked_size(width, height).ok()? != rgba.len() {
        return None;
    }
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::Adaptive).write_image(rgba, width, height, ExtendedColorType::Rgba8).ok()?;
    Some(out)
}

/// O tamanho em pixels de um arquivo de imagem, pelo cabeçalho (sem decodificar). `None` se os
/// bytes não são de um formato que o Aylis lê ou se a imagem passa dos limites.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    aylis_core::image::checked_size(width, height).ok()?;
    Some((width, height))
}

/// Uma [`Image`] num PNG comprimido: a de pixels (uma captura, um quadro) ou a de um arquivo de
/// outro formato (JPEG, BMP, GIF), decodificada. O arquivo que já é PNG volta como está. `None`
/// se não decodifica.
pub fn to_png(image: &Image) -> Option<Vec<u8>> {
    let ImageSource::Encoded(bytes) = image.source() else {
        let (width, height, rgba) = image.source().to_rgba8()?;
        return encode_png(width, height, &rgba);
    };
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(bytes.clone());
    }
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    aylis_core::image::checked_size(width, height).ok()?;
    let decoded = image::load_from_memory(bytes).ok()?.to_rgba8();
    encode_png(decoded.width(), decoded.height(), decoded.as_raw())
}
