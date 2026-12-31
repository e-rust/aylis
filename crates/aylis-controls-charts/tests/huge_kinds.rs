//! As barras, as barras deitadas, o mapa de calor, o sparkline e a pizza com muito mais valores do
//! que pixels: o desenho é reduzido por pixel, como o da linha (`huge_series.rs`).
//!
//! A medição grava `medicoes/grafico_milhoes.json` (`tipos_<rótulo>`; `AYLIS_CHART_LABEL`,
//! padrão `depois`):
//!
//! ```text
//! cargo test -p aylis-controls-charts --release --test huge_kinds -- --ignored --nocapture
//! ```

use std::time::Instant;

use aylis_controls_charts::{Chart, ChartKind, Series};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use serde_json::json;

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 400.0;
const KINDS: [(&str, ChartKind); 6] = [
    ("bar", ChartKind::Bar),
    ("mixed", ChartKind::Mixed),
    ("horizontal_bar", ChartKind::HorizontalBar),
    ("heatmap", ChartKind::Heatmap),
    ("sparkline", ChartKind::Sparkline),
    ("pie", ChartKind::Pie),
];

/// Uma onda com picos raros, positiva (a pizza não tem fatia negativa).
fn signal(n: usize, phase: f64) -> Vec<f64> {
    (0..n).map(|i| if i % 97_003 == 5_000 { 50.0 } else { (i as f64 / n as f64 * 12.0 + phase).sin() * 10.0 + 12.0 + (i * 7919 % 100) as f64 / 100.0 }).collect()
}

fn chart(kind: ChartKind, n: usize) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let c = ui.add_root(Chart::new(kind));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let mut series = vec![Series::new("a", signal(n, 0.0)), Series::new("b", signal(n, 1.0))];
    if kind == ChartKind::Mixed {
        series[0].kind = Some(aylis_controls_charts::SeriesKind::Bar);
        series[1].point = aylis_controls_charts::PointStyle::None;
    }
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), series);
    ui.layout();
    (ui, c)
}

fn ops(ui: &mut Ui, c: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(c, &mut canvas);
    canvas.ops
}

fn ms(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1e5).round() / 100.0
}

#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn huge_kinds_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000]);
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let mut rows = Vec::new();
    for (name, kind) in KINDS {
        for &n in &sizes {
            let (mut ui, c) = chart(kind, n);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            let mut frames = Vec::new();
            for _ in 0..4 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
                // Um quadro de vários segundos já diz o que há para dizer.
                if frames[0] > 5_000.0 {
                    break;
                }
            }
            if let Ok(dir) = std::env::var("AYLIS_CHART_PIXELS") {
                std::fs::write(format!("{dir}/{name}-{n}-{label}.raw"), pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
            }
            let first = frames[0];
            frames.sort_by(f64::total_cmp);
            let frame = frames[(frames.len() - 1) / 2];
            let count = ops(&mut ui, c).len();
            println!("{name} com {n} valores: 1º quadro {first} ms, quadro {frame} ms, {count} operações");
            rows.push(json!({ "tipo": name, "valores": n, "primeiro_quadro_ms": first, "quadro_ms": frame, "operacoes": count }));
        }
    }
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    let mut report = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
    report[format!("tipos_{label}")] = json!(rows);
    std::fs::write(out, serde_json::to_string_pretty(&report).unwrap() + "\n").unwrap();
}

/// O quadro de 200 mil valores e o de 2 milhões mandam quase o mesmo ao Canvas, e o segundo quadro
/// não escolhe de novo.
#[test]
fn the_drawing_follows_the_pixels_and_not_the_values() {
    for (name, kind) in KINDS.into_iter().chain([("donut", ChartKind::Donut), ("polar_area", ChartKind::PolarArea)]) {
        let count = |n: usize| {
            let (mut ui, c) = chart(kind, n);
            let points: usize = ops(&mut ui, c)
                .iter()
                .map(|op| match op {
                    Op::StrokePath { contours, .. } | Op::FillPath { contours, .. } => contours.iter().map(|(p, _)| p.len()).sum(),
                    _ => 1,
                })
                .sum();
            points
        };
        let (a, b) = (count(200_000), count(2_000_000));
        assert!(b <= a + a / 4 + 200, "{name}: {a} com 200 mil valores, {b} com 2 milhões");
        assert!(b > 50, "{name}: algo foi desenhado ({b})");
    }
}

/// O topo mais alto das barras (os retângulos estreitos dentro do gráfico).
fn tallest(ops: &[Op]) -> f32 {
    ops.iter().filter_map(|op| if let Op::FillRect { rect, .. } = op { (rect.width < 10.0).then_some(rect.height) } else { None }).fold(0.0, f32::max)
}

/// O pico (um valor em 97 mil) continua na barra, no calor e na linha deitada.
#[test]
fn the_peak_survives_the_reduction() {
    let (mut ui, c) = chart(ChartKind::Bar, 200_000);
    let bars = ops(&mut ui, c);
    let plot = ui.get::<Chart>(c).unwrap().plot_rect();
    assert!(tallest(&bars) > plot.height * 0.8, "{} de {}", tallest(&bars), plot.height);
    let hot = |kind: ChartKind| {
        let (mut ui, c) = chart(kind, 200_000);
        ops(&mut ui, c);
        let chart = ui.get::<Chart>(c).unwrap();
        // A célula onde o pico cai responde com o índice dele.
        (0..WIDTH as usize * 2).filter_map(|x| chart.item_at(PointF::new(x as f32 / 2.0, 100.0))).any(|(_, i)| i % 97_003 == 5_000)
    };
    assert!(hot(ChartKind::Heatmap));
    let (mut ui, c) = chart(ChartKind::HorizontalBar, 200_000);
    ops(&mut ui, c);
    let chart = ui.get::<Chart>(c).unwrap();
    assert!((0..HEIGHT as usize * 8).filter_map(|y| chart.item_at(PointF::new(600.0, y as f32 / 8.0))).any(|(_, i)| i % 97_003 == 5_000));
}

/// Aproximar bastante mostra cada barra, na largura do lugar dela.
#[test]
fn zooming_in_shows_each_bar() {
    let (mut ui, c) = chart(ChartKind::Bar, 100_000);
    ui.set_prop(c, "zoom", true).unwrap();
    ops(&mut ui, c);
    for _ in 0..60 {
        ui.wheel(c, WheelEvent { delta: PointF::new(0.0, 100.0), position: PointF::new(600.0, 200.0), ..Default::default() });
    }
    let bars = ops(&mut ui, c);
    let count = bars.iter().filter(|op| matches!(op, Op::FillRect { rect, .. } if rect.width > 20.0 && rect.width < 80.0)).count();
    assert!((16..=40).contains(&count), "umas 10 posições com duas barras: {count}");
}

/// A mudança dos dados e o item escondido refazem a escolha.
#[test]
fn hiding_and_new_values_choose_again() {
    let (mut ui, c) = chart(ChartKind::HorizontalBar, 50_000);
    let before = format!("{:?}", ops(&mut ui, c));
    assert_eq!(before, format!("{:?}", ops(&mut ui, c)), "o quadro guardado é igual");
    ui.get_mut::<Chart>(c).unwrap().set_series_visible(1, false);
    let hidden = format!("{:?}", ops(&mut ui, c));
    assert_ne!(before, hidden);
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![Series::new("a", signal(50_000, 2.0))]);
    assert_ne!(hidden, format!("{:?}", ops(&mut ui, c)));
}
