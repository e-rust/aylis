//! O toque que repete até a resposta ([`RingtoneService`]) no desktop: o `WakeAppAction`
//! toca o `ringtone` por ele quando o sistema não tem um serviço de ações (o Android tem).
//!
//! O som é o toque do próprio sistema quando ele existe e o Symphonia abre (os `.wav` do
//! Windows, os `.oga` do tema freedesktop no Linux, os `.aiff` de `/System/Library/Sounds`
//! no macOS, pela feature `aiff` do Symphonia); sem ele, ou quando o arquivo não abre, um
//! toque sintetizado de dois tons. Toca na saída padrão, pelo mesmo [`AudioPlayer`] do
//! `Sound`, em repetição até o `stop` (o do app, o do `timeout` ou o da resposta na
//! notificação, pelo `Ui::fire_notification`).

use std::collections::HashMap;
use std::path::PathBuf;

use aylis_core::platform::{RingtoneKind, RingtoneService};

use crate::{AudioPlayer, AudioSource, OutputSpec, SymphoniaSource};

/// Os toques que estão tocando, um por dono (o caminho do componente).
#[derive(Default)]
pub(crate) struct DesktopRingtone {
    playing: HashMap<String, AudioPlayer>,
}

impl RingtoneService for DesktopRingtone {
    fn start(&mut self, owner: &str, kind: RingtoneKind) -> Result<(), String> {
        // O anterior do mesmo dono para antes (o player para ao ser solto).
        self.playing.remove(owner);
        let file = system_sound(kind);
        let opener: crate::AudioOpener = Box::new(move || {
            if let Some(path) = file
                && let Ok(source) = SymphoniaSource::open_file(&path)
            {
                return Ok(Box::new(source) as Box<dyn AudioSource>);
            }
            Ok(Box::new(SynthRing::new(kind)) as Box<dyn AudioSource>)
        });
        let player = AudioPlayer::open_on(opener, None, vec![OutputSpec::new("")])?;
        player.set_looping(true);
        player.play();
        self.playing.insert(owner.to_string(), player);
        Ok(())
    }

    fn stop(&mut self, owner: &str) {
        if let Some(player) = self.playing.remove(owner) {
            player.stop();
        }
    }

    fn is_playing(&self, owner: &str) -> bool {
        // O player do dono, e ainda tocando (a saída pode ter caído no meio).
        self.playing.get(owner).is_some_and(AudioPlayer::is_playing)
    }
}

/// O arquivo do toque do sistema, quando existe.
fn system_sound(kind: RingtoneKind) -> Option<PathBuf> {
    system_candidates(kind).into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
fn system_candidates(kind: RingtoneKind) -> Vec<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let media = root.join("Media");
    let names: &[&str] = match kind {
        RingtoneKind::Call => &["Ring01.wav", "Ring02.wav"],
        RingtoneKind::Alarm => &["Alarm01.wav", "Alarm02.wav"],
        RingtoneKind::Notification => &["Windows Notify System Generic.wav", "Windows Notify.wav"],
    };
    names.iter().map(|n| media.join(n)).collect()
}

#[cfg(target_os = "linux")]
fn system_candidates(kind: RingtoneKind) -> Vec<PathBuf> {
    let names: &[&str] = match kind {
        RingtoneKind::Call => &["phone-incoming-call.oga"],
        RingtoneKind::Alarm => &["alarm-clock-elapsed.oga"],
        RingtoneKind::Notification => &["message-new-instant.oga", "bell.oga"],
    };
    names.iter().map(|n| PathBuf::from("/usr/share/sounds/freedesktop/stereo").join(n)).collect()
}

/// Os sons curtos do macOS (`.aiff`), tocados em repetição; os toques de chamada de verdade
/// ficam numa framework privada (`ToneLibrary`), em `.m4r`, e não entram.
#[cfg(target_os = "macos")]
fn system_candidates(kind: RingtoneKind) -> Vec<PathBuf> {
    macos_names(kind).iter().map(|n| PathBuf::from("/System/Library/Sounds").join(n)).collect()
}

/// Os nomes dos sons do macOS por toque, do preferido ao de reserva (fora do `cfg` para o
/// teste rodar em qualquer sistema).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn macos_names(kind: RingtoneKind) -> &'static [&'static str] {
    match kind {
        RingtoneKind::Call => &["Submarine.aiff", "Glass.aiff"],
        RingtoneKind::Alarm => &["Sosumi.aiff", "Funk.aiff"],
        RingtoneKind::Notification => &["Glass.aiff", "Ping.aiff"],
    }
}

/// O navegador, o Android e o iOS: sem arquivo, fica o sintetizado (o Android toca pelo
/// `ActionService`, e o `aylis-media` só põe este serviço no desktop).
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn system_candidates(_kind: RingtoneKind) -> Vec<PathBuf> {
    Vec::new()
}

/// Um toque sintetizado sem fim: dois tons alternados em rajadas, com silêncio entre elas.
pub(crate) struct SynthRing {
    rate: u32,
    /// A amostra atual, contada do começo do ciclo.
    pos: u64,
    /// As frequências dos dois tons, a duração de cada tom e o ciclo inteiro (segundos).
    tones: (f32, f32),
    tone_len: f32,
    burst: f32,
    cycle: f32,
}

impl SynthRing {
    pub(crate) fn new(kind: RingtoneKind) -> Self {
        let (tones, tone_len, burst, cycle) = match kind {
            // O toque de telefone: 440/480 Hz alternando rápido, 2 s soando e 2 s parado.
            RingtoneKind::Call => ((440.0, 480.0), 0.05, 2.0, 4.0),
            // O alarme: bipes de 880/990 Hz, mais curtos e mais seguidos.
            RingtoneKind::Alarm => ((880.0, 990.0), 0.25, 1.0, 1.5),
            // A notificação: duas notas e uma pausa longa.
            RingtoneKind::Notification => ((660.0, 880.0), 0.15, 0.3, 2.0),
        };
        Self { rate: 44_100, pos: 0, tones, tone_len, burst, cycle }
    }
}

impl AudioSource for SynthRing {
    fn sample_rate(&self) -> u32 {
        self.rate
    }

    fn channels(&self) -> u16 {
        1
    }

    fn read(&mut self, out: &mut Vec<f32>) -> bool {
        // Um vigésimo de segundo por leitura.
        let count = (self.rate / 20) as u64;
        let rate = self.rate as f32;
        let cycle_samples = (self.cycle * rate) as u64;
        for _ in 0..count {
            let in_cycle = (self.pos % cycle_samples.max(1)) as f32 / rate;
            let sample = if in_cycle < self.burst {
                let which = ((in_cycle / self.tone_len) as u64) % 2;
                let freq = if which == 0 { self.tones.0 } else { self.tones.1 };
                let t = self.pos as f32 / rate;
                // Entrada e saída suaves de 10 ms em cada rajada (sem estalo).
                let fade = (in_cycle / 0.01).min((self.burst - in_cycle) / 0.01).clamp(0.0, 1.0);
                (t * freq * std::f32::consts::TAU).sin() * 0.3 * fade
            } else {
                0.0
            };
            out.push(sample);
            self.pos += 1;
        }
        true
    }

    fn seek(&mut self, seconds: f64) {
        self.pos = (seconds.max(0.0) * self.rate as f64) as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_synthesized_ring_never_ends_and_has_sound_and_silence() {
        let mut ring = SynthRing::new(RingtoneKind::Call);
        let mut out = Vec::new();
        // 5 s: uma rajada de 2 s, 2 s de silêncio e o começo da seguinte.
        for _ in 0..100 {
            assert!(ring.read(&mut out), "o toque sintetizado não termina");
        }
        assert_eq!(out.len(), 44_100 * 5);
        let loud = |range: std::ops::Range<usize>| out[range].iter().any(|s| s.abs() > 0.1);
        assert!(loud(0..44_100), "o primeiro segundo soa");
        assert!(!loud(44_100 * 2 + 1_000..44_100 * 4 - 1_000), "entre as rajadas, silêncio");
        assert!(loud(44_100 * 4 + 1_000..44_100 * 5), "a rajada seguinte soa");
        assert!(out.iter().all(|s| s.abs() <= 0.31), "sem saturar");
    }

    /// Um AIFF mínimo (PCM de 16 bits, mono, 44,1 kHz, big-endian), como os sons do macOS.
    fn tiny_aiff(frames: u32) -> Vec<u8> {
        let mut ssnd = Vec::new();
        ssnd.extend_from_slice(&0u32.to_be_bytes()); // offset
        ssnd.extend_from_slice(&0u32.to_be_bytes()); // block size
        for i in 0..frames {
            // Uma onda quadrada de ~100 Hz, a um quarto do volume.
            let s: i16 = if (i / 220) % 2 == 0 { 8000 } else { -8000 };
            ssnd.extend_from_slice(&s.to_be_bytes());
        }
        let mut comm = Vec::new();
        comm.extend_from_slice(&1u16.to_be_bytes()); // canais
        comm.extend_from_slice(&frames.to_be_bytes());
        comm.extend_from_slice(&16u16.to_be_bytes()); // bits
        // 44100 em ponto flutuante estendido de 80 bits.
        comm.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
        let mut body = b"AIFF".to_vec();
        for (id, chunk) in [(b"COMM", &comm), (b"SSND", &ssnd)] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(chunk.len() as u32).to_be_bytes());
            body.extend_from_slice(chunk);
        }
        let mut file = b"FORM".to_vec();
        file.extend_from_slice(&(body.len() as u32).to_be_bytes());
        file.extend_from_slice(&body);
        file
    }

    #[test]
    fn the_symphonia_here_reads_aiff_like_the_macos_sounds() {
        let path = std::env::temp_dir().join(format!("aylis-ringtone-{}.aiff", std::process::id()));
        std::fs::write(&path, tiny_aiff(4_410)).unwrap();
        let mut out = Vec::new();
        let opened = SymphoniaSource::open_file(&path).map(|mut source| {
            while source.read(&mut out) && out.len() < 4_410 {}
            source.sample_rate()
        });
        let _ = std::fs::remove_file(&path);
        assert_eq!(opened, Ok(44_100), "a feature `aiff` do Symphonia lê o AIFF");
        assert!(out.iter().any(|s| s.abs() > 0.2), "o AIFF tem som ({} amostras)", out.len());
    }

    #[test]
    fn the_macos_candidates_are_aiff_in_the_system_sounds() {
        for kind in [RingtoneKind::Call, RingtoneKind::Alarm, RingtoneKind::Notification] {
            let names = macos_names(kind);
            assert!(!names.is_empty() && names.iter().all(|n| n.ends_with(".aiff")), "{kind:?}: {names:?}");
        }
        #[cfg(target_os = "macos")]
        assert!(system_candidates(RingtoneKind::Call).iter().all(|p| p.starts_with("/System/Library/Sounds")));
    }

    #[test]
    fn every_kind_has_a_sound() {
        for kind in [RingtoneKind::Call, RingtoneKind::Alarm, RingtoneKind::Notification] {
            let mut ring = SynthRing::new(kind);
            let mut out = Vec::new();
            for _ in 0..20 {
                ring.read(&mut out);
            }
            assert!(out.iter().any(|s| s.abs() > 0.1), "{kind:?} soa");
        }
    }
}
