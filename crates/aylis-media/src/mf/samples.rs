//! O leitor da placa sem esperar para sempre: os quadros chegam por aviso
//! (`IMFSourceReaderCallback`), com prazo. Há driver que abre o arquivo e não entrega nenhum
//! quadro (uma Intel, do terceiro player em diante), sem erro: o `ReadSample` comum ficaria preso.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::*;
use windows::core::{HRESULT, Ref, implement};

/// Quanto esperar por um quadro da placa antes de voltar ao processador.
pub(super) const LIMIT: Duration = Duration::from_secs(2);

/// Por quanto tempo o `auto` não tenta a placa depois de ela não responder: cada vídeo novo
/// esperaria o prazo inteiro.
const REST: Duration = Duration::from_secs(60);

static STALLED: Mutex<Option<Instant>> = Mutex::new(None);

/// A placa não entregou o quadro no prazo.
pub(super) fn note_stall() {
    if let Ok(mut s) = STALLED.lock() {
        *s = Some(Instant::now());
    }
}

/// A placa deixou de responder há pouco.
pub(super) fn resting() -> bool {
    STALLED.lock().is_ok_and(|s| s.is_some_and(|at| at.elapsed() < REST))
}

/// O que o leitor entregou.
pub(super) struct Delivered {
    pub status: HRESULT,
    pub flags: u32,
    pub timestamp: i64,
    pub sample: Option<IMFSample>,
}

// SAFETY: os objetos do Media Foundation são livres de thread; o `Delivered` só passa da thread do
// aviso para a da decodificação, sem uso ao mesmo tempo.
unsafe impl Send for Delivered {}

#[implement(IMFSourceReaderCallback)]
struct OnSample {
    out: Mutex<Sender<Delivered>>,
}

impl IMFSourceReaderCallback_Impl for OnSample_Impl {
    fn OnReadSample(&self, status: HRESULT, _stream: u32, flags: u32, timestamp: i64, sample: Ref<IMFSample>) -> windows::core::Result<()> {
        if let Ok(out) = self.out.lock() {
            let _ = out.send(Delivered { status, flags, timestamp, sample: sample.cloned() });
        }
        Ok(())
    }

    fn OnFlush(&self, _stream: u32) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnEvent(&self, _stream: u32, _event: Ref<IMFMediaEvent>) -> windows::core::Result<()> {
        Ok(())
    }
}

/// O aviso para dar ao leitor e a ponta em que os quadros chegam.
pub(super) fn callback() -> (IMFSourceReaderCallback, Receiver<Delivered>) {
    let (out, samples) = channel();
    (OnSample { out: Mutex::new(out) }.into(), samples)
}

#[cfg(test)]
thread_local! {
    /// Testes: quantos quadros a placa ainda entrega antes de parar de responder.
    pub(super) static ANSWERS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// O próximo quadro pedido, ou `None` no fim do prazo.
pub(super) fn wait(samples: &Receiver<Delivered>) -> Option<Delivered> {
    #[cfg(test)]
    if let Some(left) = ANSWERS.get() {
        if left == 0 {
            return None;
        }
        ANSWERS.set(Some(left - 1));
    }
    samples.recv_timeout(LIMIT).ok()
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    fn video() -> MfVideo {
        let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sample.mp4");
        let mut v = MfVideo::new(PathBuf::from(sample), None, Default::default());
        v.set_decode(VideoDecode::Gpu);
        v
    }

    fn times(v: &mut MfVideo) -> Vec<f64> {
        std::iter::from_fn(|| v.next_frame().map(|f| f.time)).collect()
    }

    /// A placa que abre e não entrega (ou para no meio): os quadros seguem pelo processador, sem
    /// repetir nem pular, e com o mesmo tempo dos da placa.
    #[test]
    fn a_silent_gpu_hands_the_video_to_the_cpu() {
        let mut whole = video();
        let expected = times(&mut whole);
        assert!(expected.len() > 10, "{expected:?}");
        if whole.gpu.is_none() {
            eprintln!("[aylis-skip] sem placa com decodificação: teste pulado");
            return;
        }
        for answers in [0, 5] {
            ANSWERS.set(Some(answers));
            let mut v = video();
            let seen = times(&mut v);
            ANSWERS.set(None);
            assert!(v.gpu.is_none() && v.error.is_none(), "{answers}: {:?}", v.error);
            assert_eq!(seen.len(), expected.len(), "{answers}: {seen:?}");
            assert!(seen.iter().zip(&expected).all(|(a, b)| (a - b).abs() < 1e-3), "{answers}: {seen:?}");
            assert!(resting(), "o `auto` descansa a placa");
        }
        // Com uma busca pendente, continua de onde ela pediu.
        let mut v = video();
        let _ = v.next_frame();
        v.seek(expected[8]);
        ANSWERS.set(Some(0));
        let next = v.next_frame().map(|f| f.time);
        ANSWERS.set(None);
        assert!(next.is_some_and(|t| (t - expected[8]).abs() < 1e-3), "{next:?}, e não {}", expected[8]);
    }
}
