//! O editor de código com um fonte enorme: o `mod.rs` gerado do ERP repetido até o número
//! de linhas pedido. Mede o primeiro quadro, a roda, o arrasto no minimapa e a digitação
//! (Skia na CPU, sem janela): rolar e navegar não podem depender do tamanho do arquivo.
//!
//! ```text
//! cargo run --release -p aylis-controls --example large_text [linhas] [alterações]
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use aylis_core::*;

const W: u32 = 1600;
const H: u32 = 900;

fn main() {
    // `linha [MB]`: um `Memo` com uma linha enorme só (veja `long_line`).
    if std::env::args().nth(1).as_deref() == Some("linha") {
        long_line(std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(20));
        return;
    }
    let base = std::fs::read_to_string("examples/ERP/rust/generated/mod.rs").unwrap();
    let lines: Vec<&str> = base.lines().collect();
    let wanted: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(lines.len());
    let text = (0..wanted).map(|i| lines[i % lines.len()]).collect::<Vec<_>>().join("
");
    let started = Instant::now();
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", W as f64).unwrap();
    ui.set_prop(form, "height", H as f64).unwrap();
    ui.show(form).unwrap();
    let memo = ui.create("CodeEditor", Some(form)).unwrap();
    ui.set_prop(memo, "align", "client").unwrap();
    ui.set_prop(memo, "syntax", "rust").unwrap();
    ui.set_prop(memo, "text", text).unwrap();
    ui.layout();
    println!("{wanted} linhas: carregar {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
    let mut pixels = vec![0u32; (W * H) as usize];
    let mut frame = |ui: &mut Ui| {
        let t = Instant::now();
        let damage = ui.take_frame(form).snapped(1.0);
        match damage {
            FrameDamage::Parts { moves, areas } => {
                renderer.render_parts_to_pixels(&mut pixels, W, H, 1.0, Color::WHITE, &moves, &areas, |c, a| ui.paint_regions(form, c, a));
            }
            FrameDamage::Whole => {
                renderer.render_area_to_pixels(&mut pixels, W, H, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
            }
        }
        t.elapsed().as_secs_f64() * 1000.0
    };
    // O realce completo (vem aos poucos).
    let mut first = 0.0;
    for i in 0..200 {
        ui.set_time(i as f64);
        let ms = frame(&mut ui);
        if i == 0 {
            first = ms;
        }
    }
    println!("primeiro quadro {first:.1} ms");
    let r = ui.absolute_rect(memo).unwrap();
    let at = PointF::new(r.x + 300.0, r.y + 300.0);
    let (mut wheel, mut paint) = (0.0, 0.0);
    for i in 0..40 {
        let t = Instant::now();
        ui.wheel(form, WheelEvent { position: at, delta: PointF::new(0.0, if i < 30 { -40.0 } else { 40.0 }), ..Default::default() });
        wheel += t.elapsed().as_secs_f64() * 1000.0;
        paint += frame(&mut ui);
    }
    println!("roda: evento {:.2} ms, quadro {:.2} ms", wheel / 40.0, paint / 40.0);
    // Clique e arrasto no minimapa, de cima até embaixo.
    let mx = r.right() - 60.0;
    let (mut ev, mut pt) = (0.0, 0.0);
    ui.pointer_down(form, PointerEvent { position: PointF::new(mx, r.y + 5.0), ..Default::default() });
    let steps = 40;
    for i in 0..=steps {
        let y = r.y + 5.0 + (r.height - 10.0) * i as f32 / steps as f32;
        let t = Instant::now();
        ui.pointer_move(form, PointerEvent { position: PointF::new(mx, y), ..Default::default() });
        ev += t.elapsed().as_secs_f64() * 1000.0;
        pt += frame(&mut ui);
    }
    ui.pointer_up(form, PointerEvent { position: PointF::new(mx, r.bottom() - 5.0), ..Default::default() });
    let top = ui.get_prop(memo, "caret_line").ok();
    println!("minimapa: evento {:.2} ms, quadro {:.2} ms, linha do cursor {top:?}", ev / (steps + 1) as f64, pt / (steps + 1) as f64);
    // Digitar no meio do texto (o cursor na linha do meio).
    ui.pointer_down(form, PointerEvent { position: PointF::new(r.x + 400.0, r.y + 200.0), ..Default::default() });
    ui.pointer_up(form, PointerEvent { position: PointF::new(r.x + 400.0, r.y + 200.0), ..Default::default() });
    ui.set_prop(memo, "caret_line", (wanted / 2).max(1) as f64).unwrap();
    for _ in 0..200 {
        frame(&mut ui);
    }
    let (mut ev, mut pt) = (0.0, 0.0);
    for _ in 0..20 {
        let t = Instant::now();
        ui.text_input(form, "a");
        ev += t.elapsed().as_secs_f64() * 1000.0;
        pt += frame(&mut ui);
    }
    println!("digitar: evento {:.2} ms, quadro {:.2} ms", ev / 20.0, pt / 20.0);
    // `edits` alterações separadas (100; o segundo argumento muda: o desfazer antigo copiava o
    // texto inteiro em cada uma). O tempo anda 2 s entre elas: cada uma vira um passo do
    // desfazer; "b" e Enter alternados; a memória viva antes e depois.
    let edits: usize = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(100);
    let (mut ev, mut pt) = (0.0, 0.0);
    let mut before = 0;
    // As duas primeiras não contam: as listas de uma posição por linha (a tabela das linhas,
    // as linhas visuais, o realce) crescem pelo dobro na primeira linha a mais, e essa folga
    // não é do desfazer.
    for i in 0..edits + 2 {
        if i == 2 {
            before = ALLOCATED.load(Ordering::Relaxed);
            (ev, pt) = (0.0, 0.0);
        }
        ui.set_time(1000.0 + i as f64 * 2.0);
        let t = Instant::now();
        if i % 2 == 0 {
            ui.text_input(form, "b");
        } else {
            ui.key_down(form, KeyEvent { key: Key::Enter, ..Default::default() });
        }
        ev += t.elapsed().as_secs_f64() * 1000.0;
        pt += frame(&mut ui);
    }
    let grew = ALLOCATED.load(Ordering::Relaxed).saturating_sub(before);
    println!("{edits} alterações: evento {:.2} ms, quadro {:.2} ms; memória a mais {:.1} KB", ev / edits as f64, pt / edits as f64, grew as f64 / 1e3);
    // Desfazer as medidas.
    let t = Instant::now();
    for _ in 0..edits {
        ui.key_down(form, KeyEvent { key: Key::Char('z'), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
    }
    println!("desfazer: {:.2} ms por passo", t.elapsed().as_secs_f64() * 1000.0 / edits as f64);
}

/// Uma linha enorme de `mb` megabytes num `Memo` (08/12): o primeiro quadro sem foco (o
/// `trimming` corta a linha pelos blocos), a seleção que cresce pela linha (o x das pontas
/// pelos blocos) e a primeira leitura do corretor (só os pedaços à vista na hora; o resto,
/// um tanto por quadro). O antes: este arquivo copiado para uma árvore no commit `491985ba`.
///
/// ```text
/// cargo run --release -p aylis-controls --example large_text linha [MB]
/// ```
fn long_line(mb: usize) {
    let line = "palavra zzerro ".repeat(mb * 1_000_000 / 15);
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    ui.services_mut().text_assist = Some(Box::new(textassist::WordList::new(["palavra"])));
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", W as f64).unwrap();
    ui.set_prop(form, "height", H as f64).unwrap();
    ui.show(form).unwrap();
    let memo = ui.create("Memo", Some(form)).unwrap();
    ui.set_prop(memo, "align", "client").unwrap();
    ui.set_prop(memo, "text", line).unwrap();
    ui.layout();
    let mut pixels = vec![0u32; (W * H) as usize];
    let mut frame = |ui: &mut Ui| {
        let t = Instant::now();
        let damage = ui.take_frame(form).snapped(1.0);
        match damage {
            FrameDamage::Parts { moves, areas } => {
                renderer.render_parts_to_pixels(&mut pixels, W, H, 1.0, Color::WHITE, &moves, &areas, |c, a| ui.paint_regions(form, c, a));
            }
            FrameDamage::Whole => {
                renderer.render_area_to_pixels(&mut pixels, W, H, 1.0, Color::WHITE, None, |c| ui.paint_region(form, c, None));
            }
        }
        t.elapsed().as_secs_f64() * 1000.0
    };
    println!("linha de {mb} MB");
    // Sem foco, com o `trimming` (o padrão).
    println!("sem foco (trimming): primeiro quadro {:.1} ms", frame(&mut ui));
    // O corretor: a primeira leitura e o resto pelos quadros.
    let t = Instant::now();
    ui.set_prop(memo, "spellcheck", true).unwrap();
    let first = t.elapsed().as_secs_f64() * 1000.0;
    let (mut frames, mut total) = (0, 0.0);
    let t = Instant::now();
    for i in 0..100_000 {
        ui.set_time(10.0 + i as f64 / 60.0);
        // Como a plataforma: o `tick` antes de cada quadro (o corretor lê um tanto nele).
        ui.tick();
        total += frame(&mut ui);
        frames += 1;
        if !ui.is_animating() {
            break;
        }
    }
    println!(
        "corretor: primeira leitura {first:.1} ms; o resto em {frames} quadros ({:.2} ms por quadro, {:.0} ms ao todo)",
        total / frames as f64,
        t.elapsed().as_secs_f64() * 1000.0
    );
    // A seleção do começo até o fim da linha, crescendo para a esquerda (Shift+←).
    ui.set_focus(memo);
    ui.set_prop(memo, "sel_start", 0.0).unwrap();
    ui.set_prop(memo, "sel_length", (mb * 1_000_000 / 15 * 15) as f64).unwrap();
    frame(&mut ui);
    let (mut ev, mut pt) = (0.0, 0.0);
    for _ in 0..20 {
        let t = Instant::now();
        ui.key_down(form, KeyEvent { key: Key::Left, modifiers: Modifiers { shift: true, ..Default::default() }, ..Default::default() });
        ev += t.elapsed().as_secs_f64() * 1000.0;
        pt += frame(&mut ui);
    }
    println!("seleção na linha: evento {:.2} ms, quadro {:.2} ms", ev / 20.0, pt / 20.0);
}

/// Conta os bytes alocados agora (a memória do desfazer sai da diferença).
struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: repassa ao alocador do sistema, só contando os bytes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: o mesmo contrato do `alloc` de quem chamou.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        ALLOCATED.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: o mesmo contrato do `dealloc` de quem chamou.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.fetch_add(new_size, Ordering::Relaxed);
        ALLOCATED.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: o mesmo contrato do `realloc` de quem chamou.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;
