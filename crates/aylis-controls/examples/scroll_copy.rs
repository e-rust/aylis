//! Quanto custa um passo da rolagem de um `ScrollBox` (uma página de 120 linhas, como a
//! Landing no celular) pintado de três jeitos: inteiro; por parte com a cópia dos pixels já
//! pintados (o de agora); e por parte sem a cópia (a origem e o destino repintados, que era o
//! que sobrava com escala quebrada, como 2,625, antes de os filhos andarem em pixels inteiros
//! do aparelho). Sem janela, no Skia na CPU e, no Windows, no Direct2D (este lê a imagem de
//! volta da placa a cada quadro, então o tempo inclui a ida e a volta: compare as colunas entre
//! si, não com o Skia).
//!
//! ```text
//! cargo run --release -p aylis-controls --example scroll_copy [passos] [escalas]
//! cargo run --release -p aylis-controls --example scroll_copy 60 1,1.5,2.625
//! ```
//!
//! Imprime uma tabela e uma linha `AYLIS_SCROLL_COPY chave=valor...` por renderizador e escala
//! (para guardar em `medicoes/` e comparar). As colunas "com cópia" e "sem cópia" são o depois e
//! o antes; "copiou" diz em quantos passos a cópia valeu (antes da correção, com 2,625, nenhum).

use std::time::Instant;

use aylis_core::*;

/// O form em pontos (um celular deitado, com folga): a imagem é este tamanho vezes a escala.
const FORM: (f32, f32) = (420.0, 860.0);

/// Uma página rolável num ponto que não cai em pixel com 2,625 (13 × 2,625 = 34,125).
fn build(scale: f32, text: Box<dyn TextService>) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(text);
    let form = ui.create("Form", None).unwrap();
    ui.set_prop(form, "width", f64::from(FORM.0)).unwrap();
    ui.set_prop(form, "height", f64::from(FORM.1)).unwrap();
    ui.show(form).unwrap();
    ui.set_form_scale(form, scale);
    let scroll = ui.create("ScrollBox", Some(form)).unwrap();
    for (prop, value) in [("align", PropValue::from("none")), ("left", 13.0.into()), ("top", 13.0.into()), ("width", 394.0.into()), ("height", 834.0.into())] {
        ui.set_prop(scroll, prop, value).unwrap();
    }
    for i in 0..120 {
        let class = ["Panel", "Button", "Label", "CheckBox"][i % 4];
        let child = ui.create(class, Some(scroll)).unwrap();
        for (prop, value) in [("align", PropValue::from("top")), ("height", 44.0.into()), ("text", format!("Linha {i} da página").into()), ("margins", "8,6,8,6".into())] {
            let _ = ui.set_prop(child, prop, value);
        }
    }
    ui.set_time(1000.0);
    ui.layout();
    (ui, form)
}

/// Um passo da roda: 37 pontos para baixo (perto do fim, volta para cima).
fn step(ui: &mut Ui, form: ComponentId, i: usize) {
    let delta = if (i / 40) % 2 == 0 { -37.0 } else { 37.0 };
    ui.wheel(form, WheelEvent { position: PointF::new(200.0, 400.0), delta: PointF::new(0.0, delta), ..Default::default() });
}

#[derive(Default)]
struct Run {
    full: Vec<f64>,
    copy: Vec<f64>,
    redraw: Vec<f64>,
    copied: usize,
    /// Só as cópias da rolagem, sem pintar as áreas (Skia): onde vai o tempo da cópia.
    moves_only: Vec<f64>,
    /// A fração da imagem pintada por passo, com a cópia e sem.
    area_copy: Vec<f64>,
    area_redraw: Vec<f64>,
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s.get(s.len() / 2).copied().unwrap_or(0.0)
}

fn fraction(areas: &[RectF], (w, h): (f32, f32)) -> f64 {
    (areas.iter().map(|a| f64::from(a.width * a.height)).sum::<f64>() / f64::from(w * h)).min(1.0)
}

/// O mesmo passo pintado dos três jeitos (cada um por cima da imagem certa do passo anterior).
fn skia(steps: usize, scale: f32) -> Run {
    let renderer = aylis_skia::SkiaRenderer::new();
    let (mut ui, form) = build(scale, Box::new(renderer.text_service()));
    let (w, h) = ((FORM.0 * scale).round() as u32, (FORM.1 * scale).round() as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let _ = ui.take_frame(form);
    renderer.render_area_to_pixels(&mut pixels, w, h, scale, Color::WHITE, None, |c| ui.paint_region(form, c, None));
    let mut run = Run::default();
    for i in 0..steps {
        step(&mut ui, form, i);
        let damage = ui.take_frame(form).snapped(scale);
        // Nada mudou (a rolagem no fim): não há quadro.
        if damage.is_empty() {
            continue;
        }
        let FrameDamage::Parts { moves, areas } = damage.clone() else { continue };
        run.copied += usize::from(!moves.is_empty());
        run.area_copy.push(fraction(&areas, FORM));
        // Com a cópia.
        let mut copy = pixels.clone();
        let started = Instant::now();
        renderer.render_parts_to_pixels(&mut copy, w, h, scale, Color::WHITE, &moves, &areas, |c, a| ui.paint_regions(form, c, a));
        run.copy.push(started.elapsed().as_secs_f64() * 1000.0);
        // Só as cópias (o `AYLIS_SCROLL_COPY=image` mede o caminho antigo, pela imagem do Skia).
        let mut only = pixels.clone();
        let started = Instant::now();
        renderer.render_parts_to_pixels(&mut only, w, h, scale, Color::WHITE, &moves, &[], |_, _| {});
        run.moves_only.push(started.elapsed().as_secs_f64() * 1000.0);
        // Sem a cópia: a origem e o destino de cada uma viram área.
        let FrameDamage::Parts { moves: none, areas: redraw_areas } = damage.without_moves() else { continue };
        run.area_redraw.push(fraction(&redraw_areas, FORM));
        let mut redraw = pixels.clone();
        let started = Instant::now();
        renderer.render_parts_to_pixels(&mut redraw, w, h, scale, Color::WHITE, &none, &redraw_areas, |c, a| ui.paint_regions(form, c, a));
        run.redraw.push(started.elapsed().as_secs_f64() * 1000.0);
        // Inteiro (e a imagem certa para o próximo passo).
        let started = Instant::now();
        renderer.render_area_to_pixels(&mut pixels, w, h, scale, Color::WHITE, None, |c| ui.paint_region(form, c, None));
        run.full.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    run
}

#[cfg(windows)]
fn d2d(steps: usize, scale: f32) -> Option<Run> {
    let renderer = aylis_d2d::D2dRenderer::new().ok()?;
    let (mut ui, form) = build(scale, Box::new(renderer.text_service()));
    let (w, h) = ((FORM.0 * scale).round() as u32, (FORM.1 * scale).round() as u32);
    let _ = ui.take_frame(form);
    let mut previous = renderer.render_area_rgba(w, h, scale, Color::WHITE, None, |c| ui.paint_region(form, c, None))?;
    let mut run = Run::default();
    for i in 0..steps {
        step(&mut ui, form, i);
        let damage = ui.take_frame(form).snapped(scale);
        // Nada mudou (a rolagem no fim): não há quadro.
        if damage.is_empty() {
            continue;
        }
        let FrameDamage::Parts { moves, areas } = damage.clone() else { continue };
        run.copied += usize::from(!moves.is_empty());
        run.area_copy.push(fraction(&areas, FORM));
        let started = Instant::now();
        let _ = renderer.render_parts_rgba(w, h, scale, Color::WHITE, &previous, &moves, &areas, |c, a| ui.paint_regions(form, c, a));
        run.copy.push(started.elapsed().as_secs_f64() * 1000.0);
        let FrameDamage::Parts { moves: none, areas: redraw_areas } = damage.without_moves() else { continue };
        run.area_redraw.push(fraction(&redraw_areas, FORM));
        let started = Instant::now();
        let _ = renderer.render_parts_rgba(w, h, scale, Color::WHITE, &previous, &none, &redraw_areas, |c, a| ui.paint_regions(form, c, a));
        run.redraw.push(started.elapsed().as_secs_f64() * 1000.0);
        let started = Instant::now();
        previous = renderer.render_area_rgba(w, h, scale, Color::WHITE, None, |c| ui.paint_region(form, c, None))?;
        run.full.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    Some(run)
}

fn report(name: &str, scale: f32, steps: usize, run: &Run) {
    let pct = |v: &[f64]| median(v) * 100.0;
    println!(
        "{name:<9} {scale:>6.3} {:>10.2} {:>10.2} {:>10.2} {:>8.1}% {:>8.1}% {:>4}/{steps}",
        median(&run.full),
        median(&run.copy),
        median(&run.redraw),
        pct(&run.area_copy),
        pct(&run.area_redraw),
        run.copied
    );
    println!(
        "AYLIS_SCROLL_COPY renderer={name} scale={scale} steps={steps} full_ms={:.3} copy_ms={:.3} redraw_ms={:.3} copy_area={:.4} redraw_area={:.4} copied={} moves_only_ms={:.3}",
        median(&run.full),
        median(&run.copy),
        median(&run.redraw),
        median(&run.area_copy),
        median(&run.area_redraw),
        run.copied,
        median(&run.moves_only)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let steps: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(60);
    let scales: Vec<f32> = args.get(1).map_or_else(|| vec![1.0, 1.5, 2.625], |a| a.split(',').filter_map(|s| s.trim().parse().ok()).filter(|s: &f32| *s > 0.0).collect());
    println!("Rolagem de um ScrollBox, {steps} passos de 37 pontos (medianas, ms por quadro)");
    println!("{:<9} {:>6} {:>10} {:>10} {:>10} {:>9} {:>9} {:>9}", "pintor", "escala", "inteiro", "com cópia", "sem cópia", "área c/", "área s/", "copiou");
    for &scale in &scales {
        report("Skia", scale, steps, &skia(steps, scale));
        #[cfg(windows)]
        match d2d(steps, scale) {
            Some(run) => report("Direct2D", scale, steps, &run),
            None => println!("Direct2D {scale:>6.3}: sem Direct2D nesta máquina"),
        }
    }
}
