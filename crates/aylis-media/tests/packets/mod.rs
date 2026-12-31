//! Os pacotes de verdade dos testes: 24 quadros de 320 x 192 a 10 por segundo, comprimidos pelo
//! codificador do Windows (o AV1, pelo `rav1e`), com um quadro-chave a cada 12. O quadro `i` é cinza com o brilho
//! `40 + 8 i`: o brilho do que sai diz qual quadro é.
#![allow(dead_code)]

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 192;
pub const FRAMES: usize = 24;

/// Um pacote: os dados em Annex-B e o instante, em segundos, na ordem de decodificar.
pub type Packet = (Vec<u8>, f64);

pub fn gray(frame: usize) -> u8 {
    40 + 8 * frame as u8
}

/// Os do arquivo `tests/data/<name>.packets`: o tamanho, o instante (100 ns) e os dados de cada um.
pub fn load(name: &str) -> Vec<Packet> {
    let path = format!("{}/tests/data/{name}.packets", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(path).unwrap();
    let mut rest = &bytes[..];
    let mut out = Vec::new();
    while let Some((head, tail)) = rest.split_at_checked(12) {
        let size = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
        let time = i64::from_le_bytes(head[4..].try_into().unwrap());
        out.push((tail[..size].to_vec(), time as f64 / 1e7));
        rest = &tail[size..];
    }
    assert_eq!(out.len(), FRAMES);
    out
}

/// O brilho do meio de um quadro BGRA ou RGBA.
pub fn brightness(image: &aylis_core::ImageSource) -> u8 {
    match image {
        aylis_core::ImageSource::Bgra { pixels, width, height } | aylis_core::ImageSource::Rgba { pixels, width, height } => pixels[((height / 2 * width + width / 2) * 4 + 1) as usize],
        _ => panic!("um quadro em pixels"),
    }
}
