//! G.711, o som da telefonia e das câmeras (8 bits por amostra, quase sempre a 8 kHz em mono): a
//! A-law (Europa, Brasil) e a µ-law (Estados Unidos, Japão), codificar e decodificar.
//!
//! O microfone na taxa da telefonia vem do ponto de escuta com o formato pedido
//! ([`Microphone::audio_tap_as`](crate::Microphone::audio_tap_as)); o som G.711 que já vem pronto
//! grava pelo [`PacketWriter`](crate::PacketWriter).

/// A lei do G.711.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum G711Law {
    /// A-law (PCMA).
    #[default]
    A,
    /// µ-law (PCMU).
    Mu,
}

/// Uma amostra de 16 bits em A-law.
pub fn alaw_encode(sample: i16) -> u8 {
    // 13 bits com sinal; o negativo em complemento de um, para o −1 e o 0 terem códigos próprios.
    let (value, mask) = if sample >= 0 { (i32::from(sample) >> 3, 0xD5u8) } else { ((-i32::from(sample) - 1) >> 3, 0x55) };
    // O segmento: a posição do bit mais alto acima do quinto.
    let segment = (32 - (value as u32).leading_zeros()).saturating_sub(5);
    let mantissa = if segment < 2 { value >> 1 } else { value >> segment } & 0x0F;
    ((segment as u8) << 4 | mantissa as u8) ^ mask
}

/// Uma amostra A-law em 16 bits.
pub fn alaw_decode(code: u8) -> i16 {
    let code = code ^ 0x55;
    let segment = (code & 0x70) >> 4;
    let mut value = i32::from(code & 0x0F) << 4 | 8;
    if segment > 0 {
        value = (value | 0x100) << (segment - 1);
    }
    (if code & 0x80 != 0 { value } else { -value }) as i16
}

/// Uma amostra de 16 bits em µ-law.
pub fn ulaw_encode(sample: i16) -> u8 {
    const BIAS: i32 = 0x84;
    const CLIP: i32 = 32_635;
    let sign = if sample < 0 { 0x80u8 } else { 0 };
    let value = i32::from(sample).abs().min(CLIP) + BIAS;
    // O viés garante o bit 7: o segmento é a posição do bit mais alto acima dele.
    let segment = 24 - (value as u32).leading_zeros();
    let mantissa = (value >> (segment + 3)) & 0x0F;
    !(sign | (segment as u8) << 4 | mantissa as u8)
}

/// Uma amostra µ-law em 16 bits.
pub fn ulaw_decode(code: u8) -> i16 {
    let code = !code;
    let value = ((i32::from(code & 0x0F) << 3) + 0x84 << ((code & 0x70) >> 4)) - 0x84;
    (if code & 0x80 != 0 { -value } else { value }) as i16
}

/// PCM de 16 bits em G.711.
pub fn g711_encode(law: G711Law, samples: &[i16]) -> Vec<u8> {
    let encode = if law == G711Law::A { alaw_encode } else { ulaw_encode };
    samples.iter().map(|&s| encode(s)).collect()
}

/// G.711 em PCM de 16 bits.
pub fn g711_decode(law: G711Law, codes: &[u8]) -> Vec<i16> {
    let decode = if law == G711Law::A { alaw_decode } else { ulaw_decode };
    codes.iter().map(|&c| decode(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_of_the_standard() {
        // O silêncio e os extremos (saturados) das duas leis.
        assert_eq!([0, -1, i16::MAX, i16::MIN].map(alaw_encode), [0xD5, 0x55, 0xAA, 0x2A]);
        assert_eq!([0, i16::MAX, i16::MIN].map(ulaw_encode), [0xFF, 0x80, 0x00]);
        assert_eq!((ulaw_decode(0xFF), ulaw_decode(0x80), ulaw_decode(0x00)), (0, 32_124, -32_124));
        assert_eq!((alaw_decode(0xD5), alaw_decode(0xAA), alaw_decode(0x2A)), (8, 32_256, -32_256));
    }

    /// Todo código volta a ele mesmo (menos o zero negativo da µ-law, que vira o positivo).
    #[test]
    fn every_code_survives_the_round_trip() {
        for code in 0..=255u8 {
            assert_eq!(alaw_encode(alaw_decode(code)), code, "A-law {code:#x}");
            let back = ulaw_encode(ulaw_decode(code));
            assert_eq!(back, if code == 0x7F { 0xFF } else { code }, "µ-law {code:#x}");
        }
    }

    #[test]
    fn every_sample_comes_back_close() {
        for s in i16::MIN..=i16::MAX {
            let v = i32::from(s);
            for law in [G711Law::A, G711Law::Mu] {
                let back = i32::from(g711_decode(law, &g711_encode(law, &[s]))[0]);
                assert!((back - v).abs() <= (v.abs() / 16).max(16).min(1100), "{law:?} {v} -> {back}");
            }
        }
    }
}
