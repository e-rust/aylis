//! O relógio dos instantes de mídia: o dos quadros da tela ([`CapturedFrame`](crate::CapturedFrame))
//! e o dos pedaços de som ([`Tap::drain_timed`](crate::Tap::drain_timed)), para quem grava
//! juntar os dois.

/// Agora, em nanossegundos de um relógio que só anda para a frente. No Linux, o
/// `CLOCK_MONOTONIC` (o mesmo do PipeWire e do GStreamer); no Windows, o
/// `QueryPerformanceCounter` (o mesmo da captura da tela); no macOS e no iOS, o relógio da máquina
/// (o `CLOCK_UPTIME_RAW`, o do ScreenCaptureKit); nos outros sistemas, contado da
/// primeira chamada; no navegador, 0 (lá não há captura).
pub fn monotonic_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: só escreve no `timespec` dado.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
        ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
    }
    // O `QueryPerformanceCounter`: o mesmo dos quadros do Windows.Graphics.Capture
    // (`SystemRelativeTime`) e das posições do WASAPI.
    #[cfg(windows)]
    {
        use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
        static FREQUENCY: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
        let frequency = *FREQUENCY.get_or_init(|| {
            let mut f = 0i64;
            // SAFETY: só escreve no inteiro local.
            let _ = unsafe { QueryPerformanceFrequency(&mut f) };
            f.max(1)
        });
        let mut counter = 0i64;
        // SAFETY: só escreve no inteiro local.
        let _ = unsafe { QueryPerformanceCounter(&mut counter) };
        (counter as i128 * 1_000_000_000 / frequency as i128) as u64
    }
    // O relógio da máquina (o `mach_absolute_time` em nanossegundos): o mesmo dos quadros do
    // ScreenCaptureKit e do CoreAudio.
    #[cfg(target_vendor = "apple")]
    {
        unsafe extern "C" {
            fn clock_gettime_nsec_np(clock: u32) -> u64;
        }
        // `CLOCK_UPTIME_RAW` = 8.
        // SAFETY: só lê o relógio.
        unsafe { clock_gettime_nsec_np(8) }
    }
    #[cfg(not(any(target_os = "linux", windows, target_vendor = "apple", target_arch = "wasm32")))]
    {
        static BASE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        BASE.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
    }
    #[cfg(target_arch = "wasm32")]
    0
}
