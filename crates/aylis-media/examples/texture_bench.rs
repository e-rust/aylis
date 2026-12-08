//! Mede o quadro de vídeo pelos dois caminhos do Media Foundation (o relatório do
//! Tabernáculo, W15), no tamanho do vídeo:
//!
//! - **pixels:** decodifica na placa, converte para RGB32 e copia o quadro para a CPU (e o
//!   renderizador o manda de volta para a placa);
//! - **textura:** decodifica na placa e o conversor de vídeo do Direct3D 11 escreve o quadro
//!   numa textura compartilhada, que o Direct2D compõe direto.
//!
//! ```text
//! cargo run --release -p aylis-media --example make_mp4 -- 4k.mp4 3840 2160 60 6
//! cargo run --release -p aylis-media --example texture_bench -- 4k.mp4
//! ```

#[cfg(windows)]
fn main() {
    use aylis_core::GpuDevice;
    use aylis_media::{MediaSource, mf, open_video};

    let file = std::env::args().nth(1).expect("informe um vídeo (veja o make_mp4)");
    let source = MediaSource::File(file.into());
    let Some(adapter_luid) = mf::video_adapter() else {
        eprintln!("sem placa com decodificação");
        return;
    };
    for texture in [false, true, false, true] {
        let mut decoder = open_video(&source).expect("abrir o vídeo");
        // Os dois na placa (o `auto` levaria um vídeo pequeno para a CPU): a diferença é só a
        // ida e volta dos pixels.
        decoder.set_decode(aylis_media::VideoDecode::Gpu);
        if texture {
            decoder.set_gpu_device(Some(GpuDevice::Direct3D11 { adapter_luid }));
        }
        // O primeiro quadro abre o decodificador (fora da medição).
        let first = decoder.next_frame().expect("primeiro quadro");
        let size = first.size().unwrap_or_default();
        drop(first);
        let mut times = Vec::new();
        counting::BIG_ALLOCS.store(0, std::sync::atomic::Ordering::Relaxed);
        let started = std::time::Instant::now();
        let mut last = None;
        loop {
            let t = std::time::Instant::now();
            let Some(frame) = decoder.next_frame() else { break };
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(frame.gpu.is_some(), texture);
            last = Some(frame);
        }
        // A placa termina o que ficou na fila dela (a cópia do último quadro espera tudo):
        // o total conta o trabalho da GPU, não só o envio.
        let _ = last.and_then(|f| f.to_image());
        let total = started.elapsed().as_secs_f64();
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize];
        let avg = times.iter().sum::<f64>() / times.len() as f64;
        let big = counting::BIG_ALLOCS.swap(0, std::sync::atomic::Ordering::Relaxed);
        println!(
            "{:8} {}x{}  quadros={}  media_ms={avg:.2}  p50_ms={:.2}  p95_ms={:.2}  quadros_por_s={:.0}  alocacoes_grandes_por_quadro={:.2}",
            if texture { "textura" } else { "pixels" },
            size.width,
            size.height,
            times.len(),
            at(0.5),
            at(0.95),
            times.len() as f64 / total,
            big as f64 / times.len().max(1) as f64
        );
    }
}

/// As alocações de 1 MB ou mais (os buffers de quadro em pixels; com o `PixelPool` do
/// decodificador, só as primeiras).
#[cfg(windows)]
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering};

    pub static BIG_ALLOCS: AtomicU64 = AtomicU64::new(0);

    struct Counting;

    #[global_allocator]
    static COUNTING: Counting = Counting;

    fn count(size: usize) {
        if size >= 1 << 20 {
            BIG_ALLOCS.fetch_add(1, Ordering::Relaxed);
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

#[cfg(not(windows))]
fn main() {
    eprintln!("só no Windows (Media Foundation)");
}
