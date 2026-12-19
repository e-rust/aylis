//! O relógio fino e o `park_until`. Num alvo próprio, que roda sozinho na bateria: ele mede o
//! atraso de verdade (menos de 1 ms), e a biblioteca do núcleo fica sem relógio (e no cache).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use aylis_core::timing::{TimerPrecision, fine_clock, park_until, set_resolution_hook};

static CALLS: AtomicUsize = AtomicUsize::new(0);

fn hook(on: bool) {
    CALLS.fetch_add(if on { 1 } else { 100 }, Ordering::SeqCst);
}

#[test]
fn requests_are_counted_and_exact_is_exact() {
    set_resolution_hook(hook);
    fine_clock(true);
    fine_clock(true);
    fine_clock(false);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "só o primeiro pedido liga");
    fine_clock(false);
    assert_eq!(CALLS.load(Ordering::SeqCst), 101, "o último devolve");
    // Dentro do `SPIN` (o trecho de dormir depende do relógio fino, que aqui é de mentira).
    let deadline = Instant::now() + Duration::from_millis(1);
    assert!(park_until(deadline, TimerPrecision::Exact, &AtomicBool::new(false)));
    let late = Instant::now() - deadline;
    assert!(late < Duration::from_millis(1), "atrasou {late:?}");
}
