//! [`PacketWriter`]: grava um MP4 ou um MKV com o que já vem comprimido (a câmera, a tela remota),
//! sem recodificar: o H.264 e o H.265 como estão, e o som em AAC, PCM ou G.711. Em Rust, igual em
//! todos os sistemas, e aos poucos no disco: na memória fica só o índice (~20 bytes por quadro).
//!
//! O MP4 abre em todo lugar, e o índice dele vai no fim: se o programa cair no meio, o arquivo não
//! abre. O MKV (feature `mkv`) guarda cada quadro com o tempo dele, e o que já foi gravado abre
//! mesmo depois de uma queda.
//!
//! O MP4 é escrito aqui mesmo: a `mp4-atom` só codifica as caixas (o índice, os parâmetros do
//! vídeo e o Annex-B ficariam por nossa conta), e a `muxide` só aceita Annex-B e AAC com ADTS, sem
//! PCM.

use std::path::{Path, PathBuf};

use crate::g711::{G711Law, g711_decode};
use crate::h26x::{self, PacketVideoCodec, Parameters};
use aylis_core::messages::{t, tf};

/// O arquivo que o [`PacketWriter`] grava.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PacketContainer {
    /// Abre em todo lugar; o índice vai no fim (a queda no meio perde o arquivo).
    #[default]
    Mp4,
    /// O que já foi gravado sobrevive a uma queda (a feature `mkv`).
    Mkv,
}

impl aylis_core::PropEnum for PacketContainer {
    const NAMES: &'static [&'static str] = &["mp4", "mkv"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Mp4, Self::Mkv].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O som que chega nos pacotes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PacketAudioCodec {
    /// AAC, cru ou com o cabeçalho ADTS: vai como está.
    #[default]
    Aac,
    /// PCM de 16 bits, o byte menor primeiro.
    Pcm,
    /// G.711 A-law (vira PCM no arquivo: os players não abrem o G.711 num MP4).
    Alaw,
    /// G.711 µ-law (idem).
    Ulaw,
}

impl aylis_core::PropEnum for PacketAudioCodec {
    const NAMES: &'static [&'static str] = &["aac", "pcm", "alaw", "ulaw"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Aac, Self::Pcm, Self::Alaw, Self::Ulaw].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A trilha de vídeo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PacketVideoTrack {
    pub codec: PacketVideoCodec,
    /// Os parâmetros (VPS, SPS, PPS), quando chegam à parte: em Annex-B (o `sprop` de uma câmera)
    /// ou o `avcC`/`hvcC`. Vazio: os de dentro do primeiro quadro-chave.
    pub parameters: Vec<u8>,
}

/// A trilha de som.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PacketAudioTrack {
    pub codec: PacketAudioCodec,
    pub rate: u32,
    pub channels: u16,
    /// AAC: o `AudioSpecificConfig` da origem (vazio: AAC-LC na taxa e nos canais acima).
    pub config: Vec<u8>,
}

/// O que o arquivo guarda de uma trilha de vídeo.
pub(crate) struct VideoSetup {
    pub codec: PacketVideoCodec,
    pub width: u32,
    pub height: u32,
    /// O corpo do `avcC` ou do `hvcC`.
    pub config: Vec<u8>,
}

/// O que o arquivo guarda de uma trilha de som: AAC com o config, ou PCM de 16 bits.
#[derive(Clone)]
pub(crate) struct AudioSetup {
    pub aac: Option<Vec<u8>>,
    pub rate: u32,
    pub channels: u16,
}

/// O tempo do vídeo por dentro: 90 kHz, como de costume.
pub(crate) const VIDEO_SCALE: u32 = 90_000;

/// As amostras de um quadro de AAC.
pub(crate) const AAC_FRAME: u32 = 1024;

/// Quem escreve o arquivo. Os tempos contam do começo da gravação.
pub(crate) trait Muxer: Send {
    /// Uma vez, antes de tudo.
    fn begin(&mut self, video: Option<VideoSetup>, audio: Option<AudioSetup>) -> Result<(), String>;
    /// Um quadro em tamanho e NAL, no tempo de [`VIDEO_SCALE`].
    fn video(&mut self, data: &[u8], time: i64, key: bool) -> Result<(), String>;
    /// Um quadro de AAC ou um pedaço de PCM (quadros inteiros).
    fn audio(&mut self, data: &[u8], time: f64) -> Result<(), String>;
    fn finish(&mut self) -> Result<(), String>;
}

/// O maior salto entre dois tempos: além dele, o relógio de quem manda está errado (e o silêncio
/// que falta encheria o disco).
const MAX_JUMP: f64 = 3600.0;

/// Grava um MP4 ou um MKV sem recodificar. [`finish`](Self::finish) fecha o arquivo; solto sem ele,
/// o arquivo também é fechado, sem dizer se deu erro.
pub struct PacketWriter {
    muxer: Option<Box<dyn Muxer>>,
    path: PathBuf,
    video: Option<PacketVideoTrack>,
    audio: Option<PacketAudioTrack>,
    parameters: Parameters,
    /// O tempo do começo da gravação (o primeiro quadro-chave ou, sem vídeo, o primeiro som).
    origin: Option<f64>,
    last_video: Option<i64>,
    /// O tempo mais adiante que já entrou.
    end: f64,
    scratch: Vec<u8>,
}

impl PacketWriter {
    /// Cria o arquivo com as trilhas pedidas (pelo menos uma).
    pub fn create(path: &Path, container: PacketContainer, video: Option<PacketVideoTrack>, audio: Option<PacketAudioTrack>) -> Result<Self, String> {
        if video.is_none() && audio.is_none() {
            return Err(t("a gravação precisa de vídeo ou de som"));
        }
        if let Some(a) = &audio {
            if !(1..=384_000).contains(&a.rate) || !(1..=8).contains(&a.channels) {
                return Err(t("informe a taxa e os canais do som"));
            }
        }
        if let Some(v) = video.as_ref().filter(|v| !v.codec.has_nals()) {
            return Err(aylis_core::messages::tf("gravar o vídeo {0} por pacotes não existe: use o H.264 ou o H.265", &[&v.codec.label()]));
        }
        #[cfg(not(feature = "mkv"))]
        if container == PacketContainer::Mkv {
            return Err(t("gravar MKV precisa da feature media-mkv do projeto"));
        }
        let mut parameters = Parameters::default();
        if let Some(v) = video.as_ref().filter(|v| !v.parameters.is_empty()) {
            parameters = Parameters::from_bytes(v.codec, &v.parameters);
        }
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let muxer: Box<dyn Muxer> = match container {
            PacketContainer::Mp4 => Box::new(crate::mp4_mux::Mp4Mux::new(file)),
            #[cfg(feature = "mkv")]
            PacketContainer::Mkv => Box::new(crate::mkv_mux::MkvMux::new(file)),
            #[cfg(not(feature = "mkv"))]
            PacketContainer::Mkv => unreachable!("recusado acima"),
        };
        Ok(Self { muxer: Some(muxer), path: path.to_path_buf(), video, audio, parameters, origin: None, last_video: None, end: 0.0, scratch: Vec::new() })
    }

    fn begin(&mut self, time: f64) -> Result<(), String> {
        let video = match &self.video {
            Some(v) => {
                let config = self.parameters.config(v.codec)?;
                let size = self.parameters.sps(v.codec).ok_or_else(|| t("os parâmetros do vídeo (SPS e PPS) não chegaram ou estão estragados"))?;
                Some(VideoSetup { codec: v.codec, width: size.width, height: size.height, config })
            }
            None => None,
        };
        let audio = self.audio.as_ref().map(|a| AudioSetup {
            aac: (a.codec == PacketAudioCodec::Aac).then(|| if a.config.is_empty() { aac_config(a.rate, a.channels) } else { a.config.clone() }),
            rate: a.rate,
            channels: a.channels,
        });
        self.muxer()?.begin(video, audio)?;
        self.origin = Some(time);
        Ok(())
    }

    fn muxer(&mut self) -> Result<&mut Box<dyn Muxer>, String> {
        self.muxer.as_mut().ok_or_else(|| t("a gravação já acabou"))
    }

    /// Confere o tempo e o conta do começo da gravação.
    fn relative(&self, time: f64) -> Result<f64, String> {
        let relative = time - self.origin.unwrap_or(time);
        if !relative.is_finite() || relative > self.end + MAX_JUMP {
            return Err(tf("o tempo do pacote ({0} s) não faz sentido", &[&time]));
        }
        Ok(relative)
    }

    /// Grava um quadro (todos os NALs dele, em Annex-B ou em tamanho e NAL). `time`: o instante em
    /// que ele aparece, em segundos, em qualquer relógio (o mesmo do som). Devolve `false` enquanto
    /// espera o primeiro quadro-chave, que é por onde o arquivo começa.
    pub fn write_video(&mut self, packet: &[u8], time: f64) -> Result<bool, String> {
        let codec = self.video.as_ref().ok_or_else(|| t("a gravação não tem trilha de vídeo"))?.codec;
        let relative = self.relative(time)?;
        let nals = h26x::nals(packet);
        // Depois do começo, os parâmetros novos seguem dentro dos próprios quadros.
        if self.origin.is_none() {
            self.parameters.update(codec, &nals);
        }
        if !nals.iter().any(|n| codec.is_picture(n)) {
            return Ok(false); // só os parâmetros, que ficam guardados
        }
        let key = h26x::is_keyframe(codec, &nals);
        if self.origin.is_none() {
            if !key {
                return Ok(false);
            }
            self.begin(time)?;
        }
        // Os quadros de antes do primeiro (os B que o seguem na ordem) não têm como abrir.
        if relative < 0.0 {
            return Ok(false);
        }
        self.scratch.clear();
        for n in nals {
            self.scratch.extend_from_slice(&(n.len() as u32).to_be_bytes());
            self.scratch.extend_from_slice(n);
        }
        let mut ticks = (relative * f64::from(VIDEO_SCALE)).round() as i64;
        // Dois quadros no mesmo instante: o arquivo não aceita.
        if self.last_video == Some(ticks) {
            ticks += 1;
        }
        self.last_video = Some(ticks);
        self.end = self.end.max(relative);
        let data = std::mem::take(&mut self.scratch);
        let result = self.muxer()?.video(&data, ticks, key);
        self.scratch = data;
        result.map(|()| true)
    }

    /// Grava um pacote de som, com o instante dele no mesmo relógio do vídeo. Devolve `false` com o
    /// que vem antes do primeiro quadro do vídeo, que não entra.
    pub fn write_audio(&mut self, packet: &[u8], time: f64) -> Result<bool, String> {
        let (codec, rate, channels) = self.audio.as_ref().map(|a| (a.codec, a.rate, a.channels)).ok_or_else(|| t("a gravação não tem trilha de som"))?;
        let relative = self.relative(time)?;
        if self.origin.is_none() {
            if self.video.is_some() || packet.is_empty() {
                return Ok(false);
            }
            self.begin(time)?;
        }
        let frame = 2 * usize::from(channels);
        let seconds = match codec {
            PacketAudioCodec::Aac => {
                let frames = aac_frames(packet, rate)?;
                let step = f64::from(AAC_FRAME) / f64::from(rate);
                let mut at = relative;
                for f in frames {
                    if at >= 0.0 {
                        self.muxer()?.audio(f, at)?;
                    }
                    at += step;
                }
                at - relative
            }
            _ => {
                let decoded;
                let pcm = match codec {
                    PacketAudioCodec::Alaw | PacketAudioCodec::Ulaw => {
                        let law = if codec == PacketAudioCodec::Alaw { G711Law::A } else { G711Law::Mu };
                        decoded = g711_decode(law, packet).iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>();
                        &decoded[..]
                    }
                    _ => packet,
                };
                let frames = pcm.len() / frame;
                // O pedaço de antes do vídeo sai.
                let early = ((-relative).max(0.0) * f64::from(rate)).round() as usize;
                let pcm = &pcm[early.min(frames) * frame..frames * frame];
                if !pcm.is_empty() {
                    self.muxer()?.audio(pcm, relative.max(0.0))?;
                }
                frames as f64 / f64::from(rate)
            }
        };
        if relative + seconds <= 0.0 {
            return Ok(false);
        }
        self.end = self.end.max(relative + seconds);
        Ok(true)
    }

    /// Quanto já foi gravado, em segundos.
    pub fn duration(&self) -> f64 {
        self.end
    }

    /// Fecha o arquivo e devolve a duração. Sem nada gravado (o quadro-chave não chegou), apaga o
    /// arquivo vazio e devolve erro.
    pub fn finish(mut self) -> Result<f64, String> {
        self.close()?;
        Ok(self.end)
    }

    fn close(&mut self) -> Result<(), String> {
        let Some(mut muxer) = self.muxer.take() else { return Ok(()) };
        if self.origin.is_none() {
            drop(muxer);
            let _ = std::fs::remove_file(&self.path);
            return Err(t("nada foi gravado: nenhum quadro-chave chegou"));
        }
        muxer.finish()
    }
}

impl Drop for PacketWriter {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// As taxas do AAC, na ordem do índice.
const AAC_RATES: [u32; 13] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000, 7_350];

/// O `AudioSpecificConfig` do AAC-LC.
fn aac_config(rate: u32, channels: u16) -> Vec<u8> {
    // Oito canais são a configuração 7.
    let channels = u64::from(if channels == 8 { 7 } else { channels });
    match AAC_RATES.iter().position(|&r| r == rate) {
        Some(index) => (2u16 << 11 | (index as u16) << 7 | (channels as u16) << 3).to_be_bytes().to_vec(),
        None => {
            let bits = 2u64 << 35 | 15 << 31 | u64::from(rate) << 7 | channels << 3;
            bits.to_be_bytes()[3..].to_vec()
        }
    }
}

/// Os quadros de um pacote de AAC: o próprio pacote ou, com o cabeçalho ADTS, os de dentro dele.
fn aac_frames(packet: &[u8], rate: u32) -> Result<Vec<&[u8]>, String> {
    let mut out = Vec::new();
    let mut rest = packet;
    while !rest.is_empty() {
        let adts = rest.len() >= 7 && rest[0] == 0xFF && rest[1] & 0xF6 == 0xF0;
        if !adts {
            // Um quadro cru nunca vem depois de um com cabeçalho: é um cabeçalho pela metade.
            if !out.is_empty() {
                return Err(t("o pacote de AAC está cortado"));
            }
            out.push(rest);
            break;
        }
        let head = if rest[1] & 1 == 1 { 7 } else { 9 };
        let size = usize::from(rest[3] & 3) << 11 | usize::from(rest[4]) << 3 | usize::from(rest[5]) >> 5;
        let sent = AAC_RATES.get(usize::from(rest[2] >> 2 & 0x0F)).copied().unwrap_or(0);
        if sent != rate {
            return Err(tf("o AAC chegou a {0} Hz, e a gravação foi aberta com {1} Hz", &[&sent, &rate]));
        }
        let Some(frame) = rest.get(head..size) else {
            return Err(t("o pacote de AAC está cortado"));
        };
        out.push(frame);
        rest = &rest[size..];
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aac_config_says_the_rate_and_the_channels() {
        assert_eq!(aac_config(44_100, 2), vec![0x12, 0x10]);
        assert_eq!(aac_config(48_000, 1), vec![0x11, 0x88]);
        // Uma taxa fora da tabela vai por extenso: 5 + 4 + 24 + 4 + 3 bits.
        let long = aac_config(50_000, 2);
        assert_eq!(long.len(), 5);
        assert_eq!(long[0], 0b0001_0111);
        assert_eq!((u32::from(long[1] & 0x7F) << 17) | (u32::from(long[2]) << 9) | (u32::from(long[3]) << 1) | u32::from(long[4] >> 7), 50_000);
    }

    #[test]
    fn takes_the_adts_header_off() {
        // Dois quadros de 3 bytes, a 48 kHz.
        let frame = |b: u8| [0xFF, 0xF1, 0x4C, 0x80, 0x01, 0x5F, 0xFC, b, b, b];
        let two = [frame(1), frame(2)].concat();
        assert_eq!(aac_frames(&two, 48_000).unwrap(), vec![&[1u8; 3][..], &[2u8; 3][..]]);
        assert!(aac_frames(&two, 44_100).is_err(), "a taxa não bate");
        assert!(aac_frames(&two[..15], 48_000).is_err(), "cortado");
        assert_eq!(aac_frames(&[0x21, 0x10, 5], 48_000).unwrap(), vec![&[0x21, 0x10, 5][..]], "cru");
    }
}
