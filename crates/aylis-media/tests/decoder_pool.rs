//! O decodificador do Media Foundation reaproveita os buffers dos quadros em pixels (o
//! `PixelPool` de cada decodificador): com a tela segurando só o último quadro, ele aloca os
//! primeiros e depois para. Antes, um buffer novo por quadro (8 MB a cada quadro de um 4K).
//!
//! Num arquivo próprio porque conta as alocações do processo inteiro (o alocador do teste).

#[cfg(windows)]
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    /// Quantas alocações de `MIN` bytes ou mais.
    pub static BIG: AtomicU64 = AtomicU64::new(0);
    pub static MIN: AtomicUsize = AtomicUsize::new(usize::MAX);

    struct Counting;

    #[global_allocator]
    static COUNTING: Counting = Counting;

    fn count(size: usize) {
        if size >= MIN.load(Ordering::Relaxed) {
            BIG.fetch_add(1, Ordering::Relaxed);
        }
    }

    // SAFETY: repassa ao alocador do sistema, só contando as alocações grandes.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            count(layout.size());
            // SAFETY: o mesmo contrato do `alloc` de quem chamou.
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            count(layout.size());
            // SAFETY: o mesmo contrato do `alloc_zeroed` de quem chamou.
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: o mesmo contrato do `dealloc` de quem chamou.
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            count(new_size);
            // SAFETY: o mesmo contrato do `realloc` de quem chamou.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }
}

#[cfg(windows)]
#[test]
fn the_media_foundation_decoder_reuses_the_frame_buffers() {
    use std::sync::atomic::Ordering;

    use aylis_core::ImageSource;
    use aylis_media::{MediaSource, VideoDecode, mf, open_video};

    let path = std::env::temp_dir().join(format!("aylis_decoder_pool_{}.mp4", std::process::id()));
    let (w, h) = (640u32, 360u32);
    let frames = (0..40u32).map(|i| [(i * 6) as u8, 80, 200, 255].repeat((w * h) as usize));
    mf::write_mp4(&path, w, h, 20, frames).unwrap();

    let mut decoder = open_video(&MediaSource::File(path.clone())).unwrap();
    decoder.set_decode(VideoDecode::Cpu);
    let frame_bytes = (w * h * 4) as usize;
    counting::MIN.store(frame_bytes, Ordering::Relaxed);
    counting::BIG.store(0, Ordering::Relaxed);
    // Como a tela: segura o último quadro e solta o anterior ao receber o novo.
    let mut shown = None;
    let mut count = 0;
    while let Some(frame) = decoder.next_frame() {
        let ImageSource::Bgra { pixels, .. } = frame.image.source() else { panic!("esperado BGRA (os pixels na CPU)") };
        assert_eq!(pixels.len(), frame_bytes);
        shown = Some(frame);
        count += 1;
    }
    counting::MIN.store(usize::MAX, Ordering::Relaxed);
    let big = counting::BIG.load(Ordering::Relaxed);
    drop((shown, decoder));
    let _ = std::fs::remove_file(path);
    assert!(count >= 30, "quadros decodificados: {count}");
    // Os buffers do pool (até 4) e o que o próprio Media Foundation aloca ao abrir; sem o pool,
    // um por quadro (40).
    assert!(big <= 8, "alocações do tamanho de um quadro em {count} quadros: {big}");
}
