//! O gráfico com milhões de pontos (26/11): uma série de linha como a de um sensor ou de um
//! osciloscópio, num `Chart` de 1200 × 400, pintada no Skia da CPU sem janela. O custo de um
//! quadro tem de seguir a largura do gráfico (os pixels), não o tamanho da série, como no
//! DBGrid.
//!
//! Grava `medicoes/grafico_milhoes.json`:
//!
//! ```text
//! cargo test -p aylis-controls-charts --release --test huge_series -- --ignored --nocapture
//! ```
//!
//! `AYLIS_CHART_POINTS=10000,1000000` escolhe os tamanhos. Sem `--ignored`, a versão curta
//! confere que a linha reduzida desenha os mesmos extremos e que o número de operações não
//! cresce com a série.

use std::time::Instant;

use aylis_controls_charts::{Chart, ChartKind, Series};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;
use serde_json::json;

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 400.0;

/// Um sinal com ruído e picos raros (o pior caso da redução: o pico tem de aparecer).
fn signal(n: usize) -> Vec<f64> {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    (0..n)
        .map(|i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let noise = (seed % 1000) as f64 / 1000.0 - 0.5;
            // O pico tem sempre o mesmo valor: o eixo e o topo desenhado são os mesmos em
            // qualquer tamanho.
            if i % 97_003 == 50_000 {
                return 50.0;
            }
            (i as f64 / n as f64 * 12.0).sin() * 10.0 + noise
        })
        .collect()
}

fn chart(values: Vec<f64>, point: &str) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let c = ui.add_root(Chart::new(ChartKind::Line));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let mut series = Series::new("sensor", values);
    series.point = match point {
        "none" => aylis_controls_charts::PointStyle::None,
        _ => aylis_controls_charts::PointStyle::Circle,
    };
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![series]);
    ui.layout();
    (ui, c)
}

fn record(ui: &mut Ui, c: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(c, &mut canvas);
    canvas.ops
}

/// A maior e a menor coordenada Y desenhadas pelas linhas (o caminho da série).
fn path_extremes(ops: &[Op]) -> (usize, f32, f32) {
    let mut count = 0;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for op in ops {
        if let Op::StrokePath { contours, .. } = op {
            for p in contours.iter().flat_map(|(c, _)| c) {
                count += 1;
                lo = lo.min(p.y);
                hi = hi.max(p.y);
            }
        }
    }
    (count, lo, hi)
}

/// A redução por pixel mantém os extremos (o pico aparece) e o desenho não cresce com a série.
#[test]
fn a_huge_line_keeps_the_extremes_with_few_operations() {
    let (mut small, c1) = chart(signal(200_000), "circle");
    let (mut big, c2) = chart(signal(2_000_000), "circle");
    let a = record(&mut small, c1);
    let b = record(&mut big, c2);
    let (pa, lo_a, hi_a) = path_extremes(&a);
    let (pb, lo_b, hi_b) = path_extremes(&b);
    // No máximo 4 pontos por coluna de pixel (o primeiro, o menor, o maior e o último).
    assert!(pa <= 4 * WIDTH as usize + 8 && pb <= 4 * WIDTH as usize + 8, "pontos no caminho: {pa} e {pb}");
    assert!(b.len() <= a.len() * 2, "operações: {} com 200 mil, {} com 2 milhões", a.len(), b.len());
    // O pico (50) chega ao mesmo topo nos dois.
    assert!(hi_a > lo_a && hi_b > lo_b);
    assert!((lo_a - lo_b).abs() < 2.0, "o topo desenhado: {lo_a} e {lo_b}");
}

fn ms(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1e5).round() / 100.0
}

#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn huge_series_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000, 10_000_000]);
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let mut rows = Vec::new();
    for &n in &sizes {
        for point in ["circle", "none"] {
            let values = signal(n);
            let started = Instant::now();
            let (mut ui, c) = chart(values, point);
            let set_ms = ms(started);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            // O primeiro quadro e a mediana de mais 5.
            let mut frames = Vec::new();
            for _ in 0..6 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
            }
            let first = frames[0];
            let mut rest = frames[1..].to_vec();
            rest.sort_by(f64::total_cmp);
            let ops = record(&mut ui, c).len();
            println!("{n} pontos ({point}): set_data {set_ms} ms, 1º quadro {first} ms, quadro {} ms, {ops} operações", rest[rest.len() / 2]);
            rows.push(json!({ "pontos": n, "marcador": point, "set_data_ms": set_ms, "primeiro_quadro_ms": first, "quadro_ms": rest[rest.len() / 2], "operacoes": ops }));
        }
    }
    let report = json!({
        "descricao": "O Chart de linha com uma série enorme (26/11): 1200 x 400, Skia na CPU sem janela, release, na máquina do autor. Um sinal com ruído e picos raros; 'circle' é o marcador padrão e 'none' só a linha. 'quadro_ms' é a mediana de 5 quadros depois do primeiro; 'operacoes', o que o gráfico manda ao Canvas. crates/aylis-controls-charts/tests/huge_series.rs.",
        "depois": rows,
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    // Preserva o "antes" de uma rodada anterior (gravado à mão antes da mudança).
    let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    merged["descricao"] = report["descricao"].clone();
    merged[label] = report["depois"].clone();
    std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
}

/// Uma data por minuto a partir de 01/01/2026, como os rótulos de um log de sensor.
fn minute_labels(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let day = i / 1440;
            let (h, m) = ((i % 1440) / 60, i % 60);
            // Meses de 28 dias (só para variar a data), sempre em ordem.
            format!("{}-{:02}-{:02} {h:02}:{m:02}", 2026 + day / 336, 1 + (day / 28) % 12, 1 + day % 28)
        })
        .collect()
}

/// O gráfico de linha no eixo de datas (`time_axis`) ou a dispersão, com `n` pontos.
fn other_chart(case: &str, n: usize) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let kind = if case == "dispersao" { ChartKind::Scatter } else { ChartKind::Line };
    let c = ui.add_root(Chart::new(kind));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let values = signal(n);
    if case == "dispersao" {
        let points: Vec<(f64, f64)> = values.iter().enumerate().map(|(i, &y)| (((i as u64).wrapping_mul(2_654_435_761) % 100_000) as f64, y)).collect();
        ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![Series::points("pontos", &points)]);
    } else {
        ui.set_prop(c, "time_axis", true).unwrap();
        let mut series = Series::new("sensor", values);
        series.point = aylis_controls_charts::PointStyle::None;
        ui.get_mut::<Chart>(c).unwrap().set_data(minute_labels(n), vec![series]);
    }
    ui.layout();
    (ui, c)
}

/// A linha no eixo de datas e a dispersão (29/11). Grava em `medicoes/grafico_milhoes.json`,
/// com o rótulo de `AYLIS_CHART_LABEL` (padrão `depois`) antes do nome do caso.
#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn dated_and_scatter_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000]);
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    for case in ["datas", "dispersao"] {
        let mut rows = Vec::new();
        for &n in &sizes {
            let started = Instant::now();
            let (mut ui, c) = other_chart(case, n);
            let set_ms = ms(started);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            let mut frames = Vec::new();
            for _ in 0..4 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
            }
            let first = frames[0];
            let mut rest = frames[1..].to_vec();
            rest.sort_by(f64::total_cmp);
            let ops = record(&mut ui, c).len();
            // `AYLIS_CHART_PNG=pasta`: a imagem do último quadro de cada caso (para olhar).
            if let Some(dir) = std::env::var_os("AYLIS_CHART_PNG") {
                let rgba: Vec<u8> = pixels.iter().flat_map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a.max(255)] }).collect();
                let png = aylis_skia::encode_png(&rgba, w, h).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(format!("{case}-{n}.png")), png).unwrap();
            }
            println!("{case}, {n} pontos: set_data {set_ms} ms, 1º quadro {first} ms, quadro {} ms, {ops} operações", rest[rest.len() / 2]);
            rows.push(json!({ "pontos": n, "set_data_ms": set_ms, "primeiro_quadro_ms": first, "quadro_ms": rest[rest.len() / 2], "operacoes": ops }));
        }
        let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
        merged[format!("{case}_{label}")] = json!(rows);
        std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
    }
}

/// No eixo de datas (29/11): a linha enorme com as datas em ordem também é reduzida por pixel
/// (as operações não crescem com a série, o pico aparece), e com uma data fora de ordem ela
/// não é reduzida (desenhada ponto por ponto, como antes).
#[test]
fn a_huge_dated_line_is_reduced_when_the_dates_are_in_order() {
    let (mut ui, c) = other_chart("datas", 300_000);
    let (points, lo, hi) = path_extremes(&record(&mut ui, c));
    assert!(points <= 4 * WIDTH as usize + 8, "pontos no caminho: {points}");
    assert!(hi > lo);
    // Uma data fora de ordem: sem redução.
    let mut labels = minute_labels(20_000);
    labels.swap(10, 11);
    let mut series = Series::new("sensor", signal(20_000));
    series.point = aylis_controls_charts::PointStyle::None;
    ui.get_mut::<Chart>(c).unwrap().set_data(labels, vec![series]);
    let (points, _, _) = path_extremes(&record(&mut ui, c));
    assert!(points >= 20_000, "pontos no caminho: {points}");
}

/// A dispersão enorme (29/11): um marcador por célula de 2 px ocupada (bem menos que os
/// pontos, mas ainda a nuvem inteira).
#[test]
fn a_huge_scatter_draws_one_marker_per_cell() {
    let (mut ui, c) = other_chart("dispersao", 300_000);
    let ops = record(&mut ui, c);
    let markers = ops.iter().filter(|op| matches!(op, Op::FillEllipse { .. })).count();
    assert!(markers < 120_000, "marcadores: {markers}");
    assert!(markers > 1000, "marcadores: {markers}");
}

/// Os empilhados e a linha no eixo de números do misto com dispersão (07/12), com `n` pontos
/// por série: `empilhada_area` e `empilhada_barras` (três séries do sinal), `misto_numerico`
/// (a linha com o `x` de cada ponto, em ordem, e uma dispersão de 200 pontos por cima) e
/// `misto_laco` (08/12: a linha em laço, uma curva de Lissajous com o `x` indo e voltando, e a
/// mesma dispersão).
fn third_chart(case: &str, n: usize) -> (Ui, ComponentId) {
    use aylis_controls_charts::{PointStyle, SeriesKind};
    let mut ui = Ui::new();
    let kind = match case {
        "empilhada_area" => ChartKind::StackedArea,
        "empilhada_barras" => ChartKind::StackedBar,
        _ => ChartKind::Mixed,
    };
    let c = ui.add_root(Chart::new(kind));
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, WIDTH, HEIGHT);
    ui.set_prop(c, "animate", false).unwrap();
    ui.set_prop(c, "legend", false).unwrap();
    let values = signal(n);
    let series = if case == "misto_numerico" {
        let line: Vec<(f64, f64)> = values.iter().enumerate().map(|(i, &y)| (i as f64 * 0.5, y)).collect();
        let mut line = Series::points("sensor", &line).with_kind(SeriesKind::Line);
        line.point = PointStyle::None;
        let dots: Vec<(f64, f64)> = (0..200).map(|k| (k as f64 * n as f64 / 400.0, (k % 17) as f64)).collect();
        vec![line, Series::points("amostras", &dots).with_kind(SeriesKind::Scatter)]
    } else if case == "misto_laco" {
        let mut line = Series::points("laco", &lissajous(n)).with_kind(SeriesKind::Line);
        line.point = PointStyle::None;
        let dots: Vec<(f64, f64)> = (0..200).map(|k| ((k as f64 / 100.0 - 1.0) * 1000.0, (k % 17) as f64 - 8.0)).collect();
        vec![line, Series::points("amostras", &dots).with_kind(SeriesKind::Scatter)]
    } else {
        (0..3)
            .map(|k| {
                let mut s = Series::new(format!("s{k}"), values.iter().map(|v| v.abs() + k as f64).collect());
                s.point = PointStyle::None;
                s
            })
            .collect()
    };
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), series);
    ui.layout();
    (ui, c)
}

/// Os pontos dos caminhos (`StrokePath` e `FillPath`) e os retângulos desenhados.
fn shape_count(ops: &[Op]) -> (usize, usize) {
    let mut points = 0;
    let mut rects = 0;
    for op in ops {
        match op {
            Op::StrokePath { contours, .. } | Op::FillPath { contours, .. } => points += contours.iter().map(|(c, _)| c.len()).sum::<usize>(),
            Op::FillRect { .. } => rects += 1,
            _ => {}
        }
    }
    (points, rects)
}

/// A área empilhada enorme (07/12): reduzida por pixel (o topo e a base de cada série), o
/// desenho não cresce com a série e o pico chega ao mesmo topo.
#[test]
fn a_huge_stacked_area_is_reduced_per_pixel() {
    let (mut small, c1) = third_chart("empilhada_area", 100_000);
    let (mut big, c2) = third_chart("empilhada_area", 1_000_000);
    let a = record(&mut small, c1);
    let b = record(&mut big, c2);
    let (pa, _) = shape_count(&a);
    let (pb, _) = shape_count(&b);
    // Por série: no máximo 8 pontos por coluna de pixel (4 do topo e 4 da base), na linha e na
    // área (que volta pela base).
    let limit = 3 * 3 * (8 * WIDTH as usize + 16);
    assert!(pa <= limit && pb <= limit, "pontos nos caminhos: {pa} e {pb}");
    assert!(b.len() <= a.len() * 2, "operações: {} com 100 mil, {} com 1 milhão", a.len(), b.len());
    let (_, lo_a, _) = path_extremes(&a);
    let (_, lo_b, _) = path_extremes(&b);
    assert!((lo_a - lo_b).abs() < 2.0, "o topo desenhado: {lo_a} e {lo_b}");
}

/// As barras empilhadas enormes também: o número de barras segue a largura, não a série.
#[test]
fn huge_stacked_bars_are_reduced_per_pixel() {
    let (mut ui, c) = third_chart("empilhada_barras", 300_000);
    let (_, rects) = shape_count(&record(&mut ui, c));
    assert!(rects <= 3 * 8 * WIDTH as usize + 64, "barras: {rects}");
    assert!(rects > 100, "barras: {rects}");
}

/// A soma guardada das empilhadas é refeita ao esconder uma série (a de cima desce), com o eixo
/// fixo para comparar os pixels.
#[test]
fn hiding_a_stacked_series_restacks_the_reduced_ones() {
    let (mut ui, c) = third_chart("empilhada_area", 300_000);
    ui.set_prop(c, "auto_scale", false).unwrap();
    ui.set_prop(c, "y_max", 300.0).unwrap();
    let (_, before, _) = path_extremes(&record(&mut ui, c));
    ui.get_mut::<Chart>(c).unwrap().set_series_visible(1, false);
    let (_, after, _) = path_extremes(&record(&mut ui, c));
    assert!(after > before + 10.0, "o topo desenhado (y na tela): {before} antes, {after} depois de esconder");
    ui.get_mut::<Chart>(c).unwrap().set_series_visible(1, true);
    let (_, again, _) = path_extremes(&record(&mut ui, c));
    assert!((again - before).abs() < 0.5, "mostrar de novo volta ao topo de antes: {before} e {again}");
}

/// No misto com dispersão (o eixo X de números), a linha enorme com o `x` em ordem é reduzida
/// por pixel; com um `x` fora de ordem (08/12), ela é reduzida pelos trechos seguidos na mesma
/// coluna, na ordem dos dados (o pico continua lá).
#[test]
fn a_huge_line_on_a_number_axis_is_reduced_when_x_is_in_order() {
    let (mut ui, c) = third_chart("misto_numerico", 300_000);
    let (points, lo, hi) = path_extremes(&record(&mut ui, c));
    assert!(points <= 4 * WIDTH as usize + 8, "pontos no caminho: {points}");
    assert!(hi > lo);
    // Um `x` fora de ordem: reduzida em ordem dos dados (um trecho a mais em volta da troca).
    let mut values = signal(20_000);
    values[7_000] = 50.0;
    let mut line: Vec<(f64, f64)> = values.iter().enumerate().map(|(i, &y)| (i as f64, y)).collect();
    line.swap(10, 11);
    let dots = Series::points("amostras", &[(5.0, 1.0), (19_000.0, 2.0)]).with_kind(aylis_controls_charts::SeriesKind::Scatter);
    let mut line = Series::points("sensor", &line);
    line.point = aylis_controls_charts::PointStyle::None;
    ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![line, dots]);
    let (points, top, _) = path_extremes(&record(&mut ui, c));
    assert!(points <= 4 * WIDTH as usize + 16, "pontos no caminho: {points}");
    // O pico (50) é o topo do desenho, perto do alto do gráfico (sem ele, o sinal de ±10 ficaria
    // pelo meio, perto de y = 240).
    assert!(top < 120.0, "o topo desenhado: {top}");
}

/// Uma curva de Lissajous (3:4) com `n` pontos: o X vai e volta 3 vezes, os laços se cruzam.
fn lissajous(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64 * std::f64::consts::TAU;
            ((3.0 * t).sin() * 1000.0, (4.0 * t + 0.5).sin() * 10.0)
        })
        .collect()
}

/// A linha em laço de 1 milhão de pontos no misto (08/12): reduzida pelos trechos seguidos, o
/// caminho segue o percurso na tela (o X atravessa a largura 6 vezes, no máximo 4 pontos por
/// troca de coluna), não a série. A imagem igual à do ponto por ponto é conferida no teste de
/// unidade `a_huge_loop_is_reduced_in_data_order_with_the_same_image` (`chart/cartesian.rs`).
#[test]
fn a_huge_loop_on_a_number_axis_is_reduced_in_data_order() {
    let (mut ui, c) = third_chart("misto_laco", 1_000_000);
    let (points, lo, hi) = path_extremes(&record(&mut ui, c));
    let limit = 4 * (6 * WIDTH as usize + 2);
    assert!(points <= limit, "pontos no caminho: {points} (limite {limit})");
    assert!(points > 1000 && hi - lo > HEIGHT / 2.0, "a curva inteira foi desenhada: {points} pontos, de {lo} a {hi}");
}

/// A medição dos empilhados e do misto (07/12). Grava em `medicoes/grafico_milhoes.json`, com o
/// rótulo de `AYLIS_CHART_LABEL` (padrão `depois`) depois do nome do caso
/// (`empilhada_area_depois`...). O "antes" é este mesmo arquivo de teste rodando no código de
/// antes da redução (veja o relatório da mudança), com `AYLIS_CHART_LABEL=antes`. O `misto_laco`
/// (08/12) mede o antes no mesmo binário: `AYLIS_CHART_LOOP_POINTS=1` desenha a linha em laço
/// ponto por ponto, como antes da redução pelos trechos seguidos.
#[test]
#[ignore = "medição: rode em release (veja o cabeçalho)"]
fn stacked_and_mixed_cost() {
    let sizes: Vec<usize> = std::env::var("AYLIS_CHART_POINTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 100_000, 1_000_000]);
    let renderer = aylis_skia::SkiaRenderer::new();
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut pixels = vec![0u32; (w * h) as usize];
    let label = std::env::var("AYLIS_CHART_LABEL").unwrap_or_else(|_| "depois".into());
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../medicoes/grafico_milhoes.json");
    let cases: Vec<String> = std::env::var("AYLIS_CHART_CASES")
        .ok()
        .map(|v| v.split(',').map(|s| s.trim().to_string()).collect())
        .unwrap_or_else(|| ["empilhada_area", "empilhada_barras", "misto_numerico", "misto_laco"].map(String::from).to_vec());
    for case in &cases {
        let mut rows = Vec::new();
        for &n in &sizes {
            let started = Instant::now();
            let (mut ui, c) = third_chart(case, n);
            let set_ms = ms(started);
            ui.services_mut().text = Some(Box::new(renderer.text_service()));
            let mut frames = Vec::new();
            for _ in 0..4 {
                let started = Instant::now();
                renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None));
                frames.push(ms(started));
            }
            let first = frames[0];
            let mut rest = frames[1..].to_vec();
            rest.sort_by(f64::total_cmp);
            let ops = record(&mut ui, c).len();
            if let Some(dir) = std::env::var_os("AYLIS_CHART_PNG") {
                let rgba: Vec<u8> = pixels.iter().flat_map(|p| { let [b, g, r, a] = p.to_le_bytes(); [r, g, b, a.max(255)] }).collect();
                let png = aylis_skia::encode_png(&rgba, w, h).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(format!("{case}-{label}-{n}.png")), png).unwrap();
            }
            println!("{case}, {n} pontos por série: set_data {set_ms} ms, 1º quadro {first} ms, quadro {} ms, {ops} operações", rest[rest.len() / 2]);
            rows.push(json!({ "pontos": n, "set_data_ms": set_ms, "primeiro_quadro_ms": first, "quadro_ms": rest[rest.len() / 2], "operacoes": ops }));
        }
        let mut merged = std::fs::read_to_string(out).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(json!({}));
        merged[format!("{case}_{label}")] = json!(rows);
        std::fs::write(out, serde_json::to_string_pretty(&merged).unwrap() + "\n").unwrap();
    }
}
