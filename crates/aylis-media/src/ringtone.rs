//! O toque que repete até a resposta ([`RingtoneService`]) no desktop: o `WakeAppAction`
//! toca o `ringtone` por ele quando o sistema não tem um serviço de ações (o Android tem).
//!
//! O som é o toque do próprio sistema quando ele existe e o Symphonia abre (os `.wav` do
//! Windows, os `.oga` do tema freedesktop no Linux); sem ele (o macOS só tem `.aiff`, que o
//! Symphonia daqui não lê), um toque sintetizado de dois tons. Toca na saída padrão, pelo
//! mesmo [`AudioPlayer`] do `Sound`, em repetição até o `stop`.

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
        self.playing.contains_key(owner)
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

/// O macOS só tem `.aiff` em `/System/Library/Sounds`: fica o sintetizado.
#[cfg(not(any(windows, target_os = "linux")))]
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
