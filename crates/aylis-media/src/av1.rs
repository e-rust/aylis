//! O AV1 por dentro, o bastante para decodificar pacotes: separar os OBUs, dizer se é quadro-chave e
//! ler o tamanho da imagem no cabeçalho da sequência.

use crate::h26x::Bits;

const SEQUENCE_HEADER: u8 = 1;
const TEMPORAL_DELIMITER: u8 = 2;
const FRAME_HEADER: u8 = 3;
const FRAME: u8 = 6;

struct Obu<'a> {
    kind: u8,
    /// Com o cabeçalho.
    whole: &'a [u8],
    body: &'a [u8],
}

/// Os OBUs de um quadro (o formato de pouco peso, com o tamanho em cada um; o último pode não o
/// ter). `None`: não é AV1.
fn obus(data: &[u8]) -> Option<Vec<Obu<'_>>> {
    let mut out = Vec::new();
    let mut rest = data;
    while let Some(&first) = rest.first() {
        // O bit proibido é sempre zero.
        if first & 0x80 != 0 {
            return None;
        }
        let mut head = if first & 4 != 0 { 2 } else { 1 };
        let size = if first & 2 != 0 {
            let mut size = 0u64;
            for i in 0.. {
                let byte = *rest.get(head)?;
                head += 1;
                size |= u64::from(byte & 0x7F) << (7 * i);
                if byte & 0x80 == 0 {
                    break;
                }
                if i == 7 {
                    return None;
                }
            }
            usize::try_from(size).ok()?
        } else {
            rest.len().checked_sub(head)?
        };
        let end = head.checked_add(size)?;
        let whole = rest.get(..end)?;
        out.push(Obu { kind: first >> 3 & 15, whole, body: &whole[head..] });
        rest = &rest[end..];
    }
    Some(out)
}

/// O que o cabeçalho da sequência diz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sequence {
    pub width: u32,
    pub height: u32,
    pub yuv444: bool,
    /// Uma imagem só: todo quadro é chave.
    still: bool,
}

fn sequence(body: &[u8]) -> Option<Sequence> {
    let mut r = Bits::new(body);
    // O perfil 1 é o do 4:4:4.
    let yuv444 = r.bits(3)? == 1;
    r.bit()?;
    let still = r.bit()? == 1;
    if still {
        r.bits(5)?;
    } else {
        let mut decoder_model = None;
        if r.bit()? == 1 {
            r.skip(64)?;
            if r.bit()? == 1 {
                r.ue()?;
            }
            if r.bit()? == 1 {
                decoder_model = Some(r.bits(5)? + 1);
                r.skip(32 + 5 + 5)?;
            }
        }
        let display_delay = r.bit()? == 1;
        for _ in 0..=r.bits(5)? {
            r.bits(12)?;
            if r.bits(5)? > 7 {
                r.bit()?;
            }
            if let Some(n) = decoder_model
                && r.bit()? == 1
            {
                r.skip(2 * n as usize + 1)?;
            }
            if display_delay && r.bit()? == 1 {
                r.bits(4)?;
            }
        }
    }
    let (width_bits, height_bits) = (r.bits(4)? + 1, r.bits(4)? + 1);
    Some(Sequence { width: r.bits(width_bits)? + 1, height: r.bits(height_bits)? + 1, yuv444, still })
}

/// O cabeçalho da sequência de agora.
#[derive(Default)]
pub(crate) struct Av1State {
    header: Vec<u8>,
    pub sequence: Option<Sequence>,
}

/// Um quadro pronto para o decodificador.
pub(crate) struct Av1Packet {
    pub key: bool,
    pub data: Vec<u8>,
}

impl Av1State {
    /// O cabeçalho da sequência, como OBU.
    pub fn header(&self) -> &[u8] {
        &self.header
    }

    /// Lê um pacote (um quadro inteiro). O quadro-chave sai sempre com o cabeçalho da sequência.
    /// `None`: não tem imagem ou não é AV1.
    pub fn read(&mut self, packet: &[u8]) -> Option<Av1Packet> {
        let list = obus(packet)?;
        let header = list.iter().find(|o| o.kind == SEQUENCE_HEADER);
        if let Some(h) = header {
            self.sequence = sequence(h.body);
            self.header = h.whole.to_vec();
        }
        let first = list.iter().find(|o| matches!(o.kind, FRAME_HEADER | FRAME))?.body.first()?;
        // O `show_existing_frame` e o `frame_type` (0: chave).
        let key = self.sequence.is_some_and(|s| s.still) || first & 0xE0 == 0;
        let mut data = packet.to_vec();
        if key && header.is_none() {
            let at = list.first().filter(|o| o.kind == TEMPORAL_DELIMITER).map_or(0, |o| o.whole.len());
            data.splice(at..at, self.header.iter().copied());
        }
        Some(Av1Packet { key, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O delimitador, a sequência de 320 x 192 (perfil 0) e um quadro com o primeiro byte dado.
    fn packet(with_header: bool, frame: u8) -> Vec<u8> {
        // Perfil 0; sem tempo, sem atraso, um ponto de operação de nível 0; 9 bits de largura e 8 de altura.
        let bits = concat!("000", "0", "0", "0", "0", "00000", "000000000000", "00000", "1000", "0111", "100111111", "10111111");
        let mut body: Vec<u8> = bits.as_bytes().chunks(8).map(|c| c.iter().enumerate().fold(0, |b, (i, d)| b | (d - b'0') << (7 - i))).collect();
        body.push(0);
        let mut out = vec![0x12, 0];
        if with_header {
            out.extend([0x0A, body.len() as u8]);
            out.extend(body);
        }
        out.extend([0x32, 2, frame, 0]);
        out
    }

    #[test]
    fn the_keyframe_always_carries_the_sequence_header() {
        let mut s = Av1State::default();
        assert!(!s.read(&packet(false, 0x30)).unwrap().key);
        let full = packet(true, 0x10);
        let first = s.read(&full).unwrap();
        assert!(first.key && first.data == full);
        assert_eq!(s.sequence, Some(Sequence { width: 320, height: 192, yuv444: false, still: false }));
        // Sem ele, o quadro-chave ganha o último, depois do delimitador.
        assert_eq!(s.read(&packet(false, 0x10)).unwrap().data, full);
        assert!(!s.read(&packet(true, 0x90)).unwrap().key, "repete um quadro já mostrado");
    }

    #[test]
    fn broken_packets_are_refused() {
        let mut s = Av1State::default();
        let full = packet(true, 0x10);
        for n in 0..full.len() {
            let _ = s.read(&full[..n]);
        }
        assert!(s.read(&[]).is_none() && s.read(&[0x80, 1]).is_none() && s.read(&[0x0A, 200, 1]).is_none());
        assert!(s.read(&[0x0A, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 1]).is_none());
    }
}
