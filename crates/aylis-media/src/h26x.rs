//! O H.264 e o H.265 por dentro, o bastante para gravar e decodificar pacotes sem recodificar:
//! separar os NALs (Annex-B ou tamanho e NAL), dizer se é quadro-chave, achar os parâmetros
//! (VPS, SPS, PPS), ler o tamanho da imagem e montar o `avcC` e o `hvcC`.

/// O formato do vídeo que chega comprimido.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PacketVideoCodec {
    #[default]
    H264,
    H265,
    /// Os quadros em OBUs, com o tamanho em cada um (como no MP4 e no MKV). Só decodifica.
    Av1,
    /// Outro formato, que só o provedor do app conhece: os pacotes vão como vieram. Só decodifica.
    Other,
}

impl aylis_core::PropEnum for PacketVideoCodec {
    const NAMES: &'static [&'static str] = &["h264", "h265", "av1", "other"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::H264, Self::H265, Self::Av1, Self::Other].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl PacketVideoCodec {
    /// O nome para as mensagens.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264",
            Self::H265 => "H.265",
            Self::Av1 => "AV1",
            Self::Other => "other",
        }
    }

    /// É feito de NALs, o que este módulo lê.
    pub(crate) fn has_nals(self) -> bool {
        matches!(self, Self::H264 | Self::H265)
    }

    /// O NAL traz parâmetros (VPS, SPS, PPS).
    pub(crate) fn is_parameter(self, nal: &[u8]) -> bool {
        match self {
            Self::H264 => matches!(self.kind(nal), 7 | 8),
            Self::H265 => matches!(self.kind(nal), 32..=34),
            Self::Av1 | Self::Other => false,
        }
    }

    pub(crate) fn is_sps(self, nal: &[u8]) -> bool {
        self.kind(nal) == if self == Self::H264 { 7 } else { 33 }
    }

    /// O tipo do NAL.
    pub(crate) fn kind(self, nal: &[u8]) -> u8 {
        let first = nal.first().copied().unwrap_or(0);
        if self == Self::H264 { first & 0x1F } else { (first >> 1) & 0x3F }
    }

    /// O NAL é um pedaço de um quadro por onde a decodificação pode começar.
    fn is_key(self, nal: &[u8]) -> bool {
        match self {
            Self::H264 => self.kind(nal) == 5,
            Self::H265 => (16..=21).contains(&self.kind(nal)),
            Self::Av1 | Self::Other => false,
        }
    }

    /// O NAL é um pedaço da imagem.
    pub(crate) fn is_picture(self, nal: &[u8]) -> bool {
        match self {
            Self::H264 => (1..=5).contains(&self.kind(nal)),
            Self::H265 => self.kind(nal) < 32,
            Self::Av1 | Self::Other => false,
        }
    }
}

/// Os NALs de um pacote, em tamanho (4 bytes) e NAL: só quando os tamanhos fecham certinho.
fn length_prefixed(data: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        let size = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let nal = rest.get(4..4usize.checked_add(size)?)?;
        // O bit proibido é sempre zero.
        if nal.first()? & 0x80 != 0 {
            return None;
        }
        out.push(nal);
        rest = &rest[4 + size..];
    }
    Some(out)
}

/// Os NALs de um pacote, em Annex-B (com os `00 00 01`) ou em tamanho e NAL. O tamanho de 256 a
/// 511 começa como um `00 00 01`: por isso vale primeiro o que fecha certinho.
pub(crate) fn nals(data: &[u8]) -> Vec<&[u8]> {
    if let Some(list) = length_prefixed(data) {
        return list;
    }
    let mut out = Vec::new();
    let mut begin = None;
    let mut i = 0;
    while i + 3 <= data.len() {
        // O terceiro byte acima de 1 não pertence a nenhum começo: pula os três.
        if data[i + 2] > 1 {
            i += 3;
        } else if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            if let Some(b) = begin {
                out.push(trimmed(&data[b..i]));
            }
            begin = Some(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    if let Some(b) = begin {
        out.push(trimmed(&data[b..]));
    }
    out.retain(|n| !n.is_empty());
    out
}

/// Sem os zeros do fim: são do `00 00 00 01` seguinte (o NAL nunca acaba em zero).
fn trimmed(nal: &[u8]) -> &[u8] {
    let end = nal.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    &nal[..end]
}

/// O pacote traz um quadro-chave.
pub(crate) fn is_keyframe(codec: PacketVideoCodec, nals: &[&[u8]]) -> bool {
    nals.iter().any(|n| codec.is_key(n))
}

/// Os NALs em Annex-B.
#[cfg_attr(not(any(windows, target_os = "linux", target_os = "android", feature = "ffmpeg")), allow(dead_code))]
pub(crate) fn annex_b<'a>(nals: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for n in nals {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(n);
    }
    out
}

/// O NAL sem os bytes de prevenção (`00 00 03` vira `00 00`).
fn unescaped(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

pub(crate) struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Bits { data, at: 0 }
    }

    pub(crate) fn bit(&mut self) -> Option<u32> {
        let byte = *self.data.get(self.at / 8)?;
        let v = byte >> (7 - self.at % 8) & 1;
        self.at += 1;
        Some(u32::from(v))
    }

    pub(crate) fn bits(&mut self, n: u32) -> Option<u32> {
        let mut v = 0;
        for _ in 0..n {
            v = v << 1 | self.bit()?;
        }
        Some(v)
    }

    pub(crate) fn skip(&mut self, n: usize) -> Option<()> {
        self.at += n;
        (self.at <= self.data.len() * 8).then_some(())
    }

    /// Exp-Golomb sem sinal.
    pub(crate) fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1u32 << zeros) - 1 + self.bits(zeros)?)
    }

    /// Exp-Golomb com sinal.
    fn se(&mut self) -> Option<i64> {
        let k = i64::from(self.ue()?);
        Some(if k % 2 == 1 { (k + 1) / 2 } else { -k / 2 })
    }
}

/// O que o SPS diz da imagem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sps {
    pub width: u32,
    pub height: u32,
    /// 0 cinza, 1 4:2:0, 2 4:2:2, 3 4:4:4.
    pub chroma: u8,
    pub luma_bits: u8,
    pub chroma_bits: u8,
    /// H.265: as camadas temporais menos uma.
    sub_layers: u8,
    /// Quantos quadros podem sair fora da ordem de entrada (`None`: o SPS não diz).
    pub reorder: Option<u32>,
}

/// Lê o SPS (com o cabeçalho do NAL). `None`: estragado ou fora do que se conhece.
pub(crate) fn read_sps(codec: PacketVideoCodec, nal: &[u8]) -> Option<Sps> {
    let sps = match codec {
        PacketVideoCodec::H264 => h264_sps(&unescaped(nal.get(1..)?)),
        PacketVideoCodec::H265 => h265_sps(&unescaped(nal.get(2..)?)),
        PacketVideoCodec::Av1 | PacketVideoCodec::Other => None,
    }?;
    // Vem de fora: um tamanho absurdo não vira memória.
    ((1..=16_384).contains(&sps.width) && (1..=16_384).contains(&sps.height)).then_some(sps)
}

/// Os perfis do H.264 que dizem o croma e os bits no SPS.
const HIGH_PROFILES: [u32; 13] = [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134, 135];

/// O começo do SPS do H.264, até o `log2_max_frame_num`: (croma, bits do Y, bits da cor).
fn h264_head(r: &mut Bits<'_>) -> Option<(u8, u8, u8)> {
    let profile = r.bits(8)?;
    r.skip(16)?;
    r.ue()?;
    let (mut chroma, mut luma_bits, mut chroma_bits) = (1, 8, 8);
    if HIGH_PROFILES.contains(&profile) {
        chroma = u8::try_from(r.ue()?).ok().filter(|c| *c <= 3)?;
        if chroma == 3 {
            r.bit()?;
        }
        luma_bits = u8::try_from(r.ue()?).ok()?.checked_add(8)?;
        chroma_bits = u8::try_from(r.ue()?).ok()?.checked_add(8)?;
        r.bit()?;
        if r.bit()? == 1 {
            for i in 0..if chroma == 3 { 12 } else { 8 } {
                if r.bit()? == 1 {
                    let (mut last, mut next) = (8i64, 8i64);
                    for _ in 0..if i < 6 { 16 } else { 64 } {
                        if next != 0 {
                            next = (last + r.se()?).rem_euclid(256);
                        }
                        if next != 0 {
                            last = next;
                        }
                    }
                }
            }
        }
    }
    r.ue()?;
    Some((chroma, luma_bits, chroma_bits))
}

fn h264_sps(rbsp: &[u8]) -> Option<Sps> {
    let mut r = Bits { data: rbsp, at: 0 };
    let (chroma, luma_bits, chroma_bits) = h264_head(&mut r)?;
    let order = r.ue()?;
    match order {
        0 => {
            r.ue()?;
        }
        1 => {
            r.bit()?;
            r.se()?;
            r.se()?;
            for _ in 0..r.ue()? {
                r.se()?;
            }
        }
        _ => {}
    }
    r.ue()?;
    r.bit()?;
    let columns = r.ue()?.checked_add(1)?;
    let rows = r.ue()?.checked_add(1)?;
    let fields = 2 - r.bit()?;
    if fields == 2 {
        r.bit()?;
    }
    r.bit()?;
    let (width, height) = (columns.checked_mul(16)?, rows.checked_mul(16)?.checked_mul(fields)?);
    // 1080 linhas são 1088 de macroblocos menos o corte.
    let (step_x, step_y) = (if matches!(chroma, 1 | 2) { 2 } else { 1 }, if chroma == 1 { 2 } else { 1 } * fields);
    let (cut_x, cut_y) = crop(&mut r, step_x, step_y)?;
    // O tipo 2 é "na ordem de entrada"; senão, a restrição da VUI, quando há.
    let reorder = if order == 2 { Some(0) } else { h264_reorder(&mut r) };
    Some(Sps { width: width.checked_sub(cut_x)?, height: height.checked_sub(cut_y)?, chroma, luma_bits, chroma_bits, sub_layers: 0, reorder })
}

/// O `max_num_reorder_frames` da VUI, com a leitura parada na marca dela.
fn h264_reorder(r: &mut Bits<'_>) -> Option<u32> {
    if r.bit()? == 0 {
        return None;
    }
    skip_vui(r)?;
    if r.bit()? == 0 {
        return None;
    }
    r.bit()?;
    for _ in 0..4 {
        r.ue()?;
    }
    r.ue()
}

/// O corte das bordas, em pixels (horizontal, vertical).
fn crop(r: &mut Bits<'_>, step_x: u32, step_y: u32) -> Option<(u32, u32)> {
    if r.bit()? == 0 {
        return Some((0, 0));
    }
    let (left, right, top, bottom) = (r.ue()?, r.ue()?, r.ue()?, r.ue()?);
    Some((left.checked_add(right)?.checked_mul(step_x)?, top.checked_add(bottom)?.checked_mul(step_y)?))
}

fn h265_sps(rbsp: &[u8]) -> Option<Sps> {
    let mut r = Bits { data: rbsp, at: 0 };
    r.bits(4)?;
    let sub_layers = r.bits(3)?;
    r.bit()?;
    // O perfil, o tier e o nível: 96 bits, e os de cada camada.
    r.skip(96)?;
    let mut present = Vec::new();
    for _ in 0..sub_layers {
        present.push((r.bit()? == 1, r.bit()? == 1));
    }
    if sub_layers > 0 {
        r.skip(2 * (8 - sub_layers as usize))?;
    }
    for (profile, level) in present {
        r.skip(if profile { 88 } else { 0 } + if level { 8 } else { 0 })?;
    }
    r.ue()?;
    let chroma = u8::try_from(r.ue()?).ok().filter(|c| *c <= 3)?;
    if chroma == 3 {
        r.bit()?;
    }
    let (width, height) = (r.ue()?, r.ue()?);
    let (cut_x, cut_y) = crop(&mut r, if matches!(chroma, 1 | 2) { 2 } else { 1 }, if chroma == 1 { 2 } else { 1 })?;
    let luma_bits = u8::try_from(r.ue()?).ok()?.checked_add(8)?;
    let chroma_bits = u8::try_from(r.ue()?).ok()?.checked_add(8)?;
    Some(Sps { width: width.checked_sub(cut_x)?, height: height.checked_sub(cut_y)?, chroma, luma_bits, chroma_bits, sub_layers: sub_layers as u8, reorder: h265_reorder(&mut r, sub_layers) })
}

/// O `sps_max_num_reorder_pics` da última camada, com a leitura parada depois dos bits da cor.
fn h265_reorder(r: &mut Bits<'_>, sub_layers: u32) -> Option<u32> {
    r.ue()?;
    let mut reorder = 0;
    for _ in 0..if r.bit()? == 1 { sub_layers + 1 } else { 1 } {
        r.ue()?;
        reorder = r.ue()?;
        r.ue()?;
    }
    Some(reorder)
}

/// Os parâmetros do vídeo (VPS, SPS, PPS), sem repetir.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Parameters {
    pub nals: Vec<Vec<u8>>,
}

impl Parameters {
    /// Guarda os parâmetros que estiverem entre os NALs. Devolve se algum era novo.
    pub(crate) fn collect(&mut self, codec: PacketVideoCodec, nals: &[&[u8]]) -> bool {
        let mut fresh = false;
        for n in nals.iter().filter(|n| codec.is_parameter(n)) {
            if !self.nals.iter().any(|k| k == n) {
                self.nals.push(n.to_vec());
                fresh = true;
            }
        }
        fresh
    }

    /// Os parâmetros que chegaram com um pacote: o conjunto inteiro troca o de antes (a câmera
    /// mudou de tamanho); um pedaço se junta a ele. Devolve se algo mudou.
    pub(crate) fn update(&mut self, codec: PacketVideoCodec, nals: &[&[u8]]) -> bool {
        let mut fresh = Self::default();
        if !fresh.collect(codec, nals) || fresh.nals.iter().all(|n| self.nals.contains(n)) {
            return false;
        }
        if fresh.complete(codec) {
            *self = fresh;
        } else {
            self.nals.extend(fresh.nals.into_iter().filter(|n| !self.nals.contains(n)).collect::<Vec<_>>());
        }
        true
    }

    /// Os parâmetros do `parameters` do app: Annex-B, tamanho e NAL, `avcC` ou `hvcC`.
    pub(crate) fn from_bytes(codec: PacketVideoCodec, data: &[u8]) -> Self {
        let mut out = Self::default();
        if data.first() == Some(&1) {
            if let Some(list) = config_nals(codec, data) {
                out.collect(codec, &list);
                return out;
            }
        }
        out.collect(codec, &nals(data));
        out
    }

    fn of_kind(&self, codec: PacketVideoCodec, kind: u8) -> Vec<&[u8]> {
        self.nals.iter().map(Vec::as_slice).filter(|n| codec.kind(n) == kind).collect()
    }

    /// Há um de cada tipo.
    pub(crate) fn complete(&self, codec: PacketVideoCodec) -> bool {
        let kinds: &[u8] = if codec == PacketVideoCodec::H264 { &[7, 8] } else { &[32, 33, 34] };
        kinds.iter().all(|&k| self.nals.iter().any(|n| codec.kind(n) == k))
    }

    pub(crate) fn sps(&self, codec: PacketVideoCodec) -> Option<Sps> {
        self.nals.iter().filter(|n| codec.is_sps(n)).find_map(|n| read_sps(codec, n))
    }

    /// O corpo do `avcC` ou do `hvcC`: o que o MP4 e o MKV guardam para o decodificador abrir.
    pub(crate) fn config(&self, codec: PacketVideoCodec) -> Result<Vec<u8>, String> {
        let bad = || aylis_core::messages::t("os parâmetros do vídeo (SPS e PPS) não chegaram ou estão estragados");
        if !self.complete(codec) {
            return Err(bad());
        }
        let info = self.sps(codec).ok_or_else(bad)?;
        let push = |out: &mut Vec<u8>, list: &[&[u8]]| -> Result<(), String> {
            for n in list {
                out.extend_from_slice(&u16::try_from(n.len()).map_err(|_| bad())?.to_be_bytes());
                out.extend_from_slice(n);
            }
            Ok(())
        };
        if codec == PacketVideoCodec::H264 {
            let (sps, pps) = (self.of_kind(codec, 7), self.of_kind(codec, 8));
            let first = sps[0].get(1..4).ok_or_else(bad)?;
            let (sps, pps) = (&sps[..sps.len().min(31)], &pps[..pps.len().min(255)]);
            let mut out = vec![1, first[0], first[1], first[2], 0xFF, 0xE0 | sps.len() as u8];
            push(&mut out, sps)?;
            out.push(pps.len() as u8);
            push(&mut out, pps)?;
            if matches!(first[0], 100 | 110 | 122 | 144 | 244) {
                out.extend_from_slice(&[0xFC | info.chroma, 0xF8 | (info.luma_bits - 8) & 7, 0xF8 | (info.chroma_bits - 8) & 7, 0]);
            }
            return Ok(out);
        }
        // O perfil, o tier, as restrições e o nível: 12 bytes logo depois dos ids, no SPS.
        let sps = unescaped(self.of_kind(codec, 33)[0]);
        let mut out = vec![1];
        out.extend_from_slice(sps.get(3..15).ok_or_else(bad)?);
        out.extend_from_slice(&[0xF0, 0, 0xFC, 0xFC | info.chroma, 0xF8 | (info.luma_bits - 8) & 7, 0xF8 | (info.chroma_bits - 8) & 7, 0, 0]);
        out.push((info.sub_layers + 1) << 3 | (sps[2] & 1) << 2 | 3);
        out.push(3);
        for kind in [32, 33, 34] {
            let list = self.of_kind(codec, kind);
            out.push(0x80 | kind);
            out.extend_from_slice(&(list.len() as u16).to_be_bytes());
            push(&mut out, &list)?;
        }
        Ok(out)
    }
}

/// Os NALs de dentro de um `avcC` ou `hvcC`.
fn config_nals(codec: PacketVideoCodec, data: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    let mut at;
    let read = |at: &mut usize, count: usize, out: &mut Vec<_>| -> Option<()> {
        for _ in 0..count {
            let size = usize::from(u16::from_be_bytes(data.get(*at..*at + 2)?.try_into().ok()?));
            out.push(data.get(*at + 2..*at + 2 + size)?);
            *at += 2 + size;
        }
        Some(())
    };
    if codec == PacketVideoCodec::H264 {
        at = 6;
        read(&mut at, usize::from(data.get(5)? & 0x1F), &mut out)?;
        let count = usize::from(*data.get(at)?);
        at += 1;
        read(&mut at, count, &mut out)?;
    } else {
        at = 23;
        for _ in 0..*data.get(22)? {
            let count = usize::from(u16::from_be_bytes(data.get(at + 1..at + 3)?.try_into().ok()?));
            at += 3;
            read(&mut at, count, &mut out)?;
        }
    }
    Some(out)
}

/// O SPS do H.264 dizendo que os quadros saem na ordem em que entram (`max_num_reorder_frames`
/// zero), quando é o caso (`pic_order_cnt_type` 2) e ele não diz. O decodificador de software do
/// Android segura quadros pelo nível do SPS quando ele se cala: numa câmera 1080p, 16 quadros,
/// 1,6 s de atraso. `None`: não precisa, ou pode haver quadro fora de ordem.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn sps_without_reorder(nal: &[u8]) -> Option<Vec<u8>> {
    let rbsp = unescaped(nal.get(1..)?);
    let mut r = Bits { data: &rbsp, at: 0 };
    h264_head(&mut r)?;
    if r.ue()? != 2 {
        return None;
    }
    let references = r.ue()?;
    r.bit()?;
    r.ue()?;
    r.ue()?;
    if r.bit()? == 0 {
        r.bit()?;
    }
    r.bit()?;
    crop(&mut r, 1, 1)?;
    let before_vui = r.at;
    let has_vui = r.bit()? == 1;
    let keep = if has_vui {
        skip_vui(&mut r)?;
        let at = r.at;
        if r.bit()? == 1 {
            r.bit()?;
            for _ in 0..4 {
                r.ue()?;
            }
            if r.ue()? == 0 {
                return None; // já diz
            }
        }
        at
    } else {
        before_vui
    };
    let mut w = BitWriter::default();
    let mut copy = Bits { data: &rbsp, at: 0 };
    for _ in 0..keep {
        w.bits(copy.bit()?, 1);
    }
    if !has_vui {
        // Há VUI, e nela nada das oito primeiras partes.
        w.bits(1, 1);
        w.bits(0, 8);
    }
    // A restrição: vetores fora da imagem, os limites padrão, nenhum quadro fora de ordem.
    w.bits(0b11, 2);
    for v in [2, 1, 16, 16, 0, references.max(1)] {
        w.ue(v);
    }
    w.bits(1, 1);
    let mut out = vec![nal[0]];
    let mut zeros = 0;
    for b in w.data {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    Some(out)
}

/// Pula a VUI até a `bitstream_restriction_flag`.
fn skip_vui(r: &mut Bits<'_>) -> Option<()> {
    if r.bit()? == 1 && r.bits(8)? == 255 {
        r.skip(32)?;
    }
    if r.bit()? == 1 {
        r.bit()?;
    }
    if r.bit()? == 1 {
        r.skip(4)?;
        if r.bit()? == 1 {
            r.skip(24)?;
        }
    }
    if r.bit()? == 1 {
        r.ue()?;
        r.ue()?;
    }
    if r.bit()? == 1 {
        r.skip(65)?;
    }
    let mut hrd = false;
    for _ in 0..2 {
        if r.bit()? == 1 {
            hrd = true;
            let count = r.ue()?;
            r.skip(8)?;
            for _ in 0..=count.min(31) {
                r.ue()?;
                r.ue()?;
                r.bit()?;
            }
            r.skip(20)?;
        }
    }
    if hrd {
        r.bit()?;
    }
    r.bit()?;
    Some(())
}

#[derive(Default)]
struct BitWriter {
    data: Vec<u8>,
    count: usize,
}

impl BitWriter {
    fn bits(&mut self, value: u32, n: u32) {
        for i in (0..n).rev() {
            if self.count % 8 == 0 {
                self.data.push(0);
            }
            if value >> i & 1 == 1 {
                if let Some(last) = self.data.last_mut() {
                    *last |= 0x80 >> (self.count % 8);
                }
            }
            self.count += 1;
        }
    }

    fn ue(&mut self, value: u32) {
        let size = 32 - (value + 1).leading_zeros();
        self.bits(0, size - 1);
        self.bits(value + 1, size);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Um SPS baseline montado bit a bit: o tamanho em macroblocos, o corte de baixo e o tipo da
    /// contagem de ordem.
    pub(crate) fn baseline_sps(columns: u32, rows: u32, cut_bottom: u32, order: u32) -> Vec<u8> {
        let mut w = BitWriter::default();
        for b in [66, 0, 31] {
            w.bits(b, 8);
        }
        w.ue(0);
        w.ue(0);
        w.ue(order);
        if order == 0 {
            w.ue(0);
        }
        w.ue(1);
        w.bits(0, 1);
        w.ue(columns - 1);
        w.ue(rows - 1);
        w.bits(0b11, 2);
        w.bits(u32::from(cut_bottom > 0), 1);
        if cut_bottom > 0 {
            for v in [0, 0, 0, cut_bottom] {
                w.ue(v);
            }
        }
        w.bits(0, 1);
        w.bits(1, 1);
        let mut out = vec![0x67];
        out.extend(w.data);
        out
    }

    #[test]
    fn splits_both_framings() {
        let annex = [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 9];
        let expected = vec![&[0x67, 1, 2][..], &[0x68, 3][..], &[0x65, 9][..]];
        assert_eq!(nals(&annex), expected);
        let sized = [0, 0, 0, 3, 0x67, 1, 2, 0, 0, 0, 2, 0x68, 3, 0, 0, 0, 2, 0x65, 9];
        assert_eq!(nals(&sized), expected);
        assert!(is_keyframe(PacketVideoCodec::H264, &nals(&annex)));
        assert!(!is_keyframe(PacketVideoCodec::H264, &nals(&annex[..12])));
        // Um tamanho entre 256 e 511 começa como um `00 00 01` do Annex-B.
        let mut long = vec![0, 0, 1, 44];
        long.push(0x41);
        long.extend([7; 299]);
        assert_eq!(nals(&long).len(), 1);
        assert_eq!(nals(&long)[0].len(), 300);
        assert!(nals(&[1, 2, 3, 4, 5]).is_empty(), "nem um nem outro");
        assert!(nals(&[]).is_empty());
        assert_eq!(annex_b(nals(&sized)).len(), sized.len());
    }

    #[test]
    fn reads_the_size_with_the_crop() {
        let c = PacketVideoCodec::H264;
        let size = |s: &[u8]| read_sps(c, s).map(|s| (s.width, s.height));
        assert_eq!(size(&baseline_sps(80, 45, 0, 0)), Some((1280, 720)));
        assert_eq!(size(&baseline_sps(120, 68, 4, 0)), Some((1920, 1080)));
        // Estragado, sem pânico: cada corte do SPS.
        let sps = baseline_sps(120, 68, 4, 0);
        for n in 0..sps.len() {
            let _ = read_sps(c, &sps[..n]);
            let _ = read_sps(PacketVideoCodec::H265, &sps[..n]);
        }
    }

    #[test]
    fn the_config_goes_and_comes_back() {
        let c = PacketVideoCodec::H264;
        let sps = baseline_sps(80, 45, 0, 0);
        let mut p = Parameters::default();
        assert!(p.collect(c, &[&sps, &[0x68, 1, 2], &[0x65, 1]]));
        assert!(!p.collect(c, &[&sps]), "repetido");
        assert!(p.complete(c));
        // O conjunto novo troca o antigo; um PPS sozinho se junta.
        let mut changed = p.clone();
        assert!(!changed.update(c, &[&sps, &[0x68, 1, 2]]));
        assert!(changed.update(c, &[&[0x68, 9]]) && changed.nals.len() == 3);
        assert!(changed.update(c, &[&baseline_sps(20, 20, 0, 0), &[0x68, 7]]) && changed.nals.len() == 2);
        let config = p.config(c).unwrap();
        assert_eq!(&config[..6], &[1, 66, 0, 31, 0xFF, 0xE1]);
        assert_eq!(Parameters::from_bytes(c, &config), p);
        assert!(Parameters::from_bytes(c, &[0, 0, 1, 0x68, 1]).config(c).is_err());
    }

    /// O SPS da ordem 2 passa a dizer que não reordena; relido, não há mais o que mudar.
    #[test]
    fn says_that_nothing_is_reordered() {
        let c = PacketVideoCodec::H264;
        // Sem VUI.
        let sps = baseline_sps(40, 30, 0, 2);
        let new = sps_without_reorder(&sps).expect("reescreve");
        assert_eq!(read_sps(c, &new), read_sps(c, &sps));
        assert_eq!(read_sps(c, &new).unwrap().reorder, Some(0));
        assert!(sps_without_reorder(&new).is_none());
        // Uma câmera de verdade: Main 5.1, 1920x1080 (codificado 1104), a VUI só com o tempo.
        let camera = [0x27, 0x4d, 0, 0x33, 0x9d, 0xa8, 0x1e, 0, 0x8b, 0xf8, 0xd8, 0x40, 0, 0, 3, 0, 0x40, 0, 0, 5, 0x21];
        let new = sps_without_reorder(&camera).expect("reescreve");
        assert_eq!(new[..8], camera[..8]);
        assert!(sps_without_reorder(&new).is_none());
        // Pode haver quadro B: fica como veio.
        assert!(sps_without_reorder(&baseline_sps(40, 30, 0, 0)).is_none());
    }
}
