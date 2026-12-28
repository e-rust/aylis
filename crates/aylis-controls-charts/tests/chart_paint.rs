//! A pintura do `Chart` em dois defeitos: o `border_color` que apagava a grade e a coluna
//! empilhada com cada pedaço arredondado.

use aylis_controls_charts::{Chart, ChartKind};
use aylis_core::pages::{Op, RecordingCanvas};
use aylis_core::*;

fn chart(kind: ChartKind) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let c = ui.add_root(Chart::default());
    ui.control_mut(c).unwrap().set_rect(0.0, 0.0, 600.0, 400.0);
    ui.set_prop(c, "kind", PropValue::enum_value(kind)).unwrap();
    ui.set_prop(c, "labels", ["Jan", "Fev", "Mar"]).unwrap();
    ui.set_prop(c, "series", r#"[{"name": "A", "values": [3, 5, 2]}, {"name": "B", "values": [4, 1, 6]}]"#).unwrap();
    ui.set_prop(c, "animate", false).unwrap();
    ui.layout();
    (ui, c)
}

fn paint(ui: &mut Ui, c: ComponentId) -> Vec<Op> {
    let mut canvas = RecordingCanvas::new(None);
    ui.paint(c, &mut canvas);
    canvas.ops
}

/// As linhas horizontais visíveis (a grade do eixo Y).
fn grid_lines(ops: &[Op]) -> usize {
    ops.iter().filter(|op| matches!(op, Op::Line { from, to, color, .. } if from.y == to.y && color.a > 0)).count()
}

/// Item 67: `border_color: transparent` tirava a moldura e também a grade (o `ColorOverride`
/// recolore o token `border` do tema do controle, e o `Chart` pintava a grade com ele).
#[test]
fn a_transparent_border_keeps_the_grid() {
    let (mut ui, c) = chart(ChartKind::Line);
    let before = paint(&mut ui, c);
    let lines = grid_lines(&before);
    assert!(lines > 0, "o gráfico tem grade");
    ui.set_prop(c, "border_color", Color::TRANSPARENT).unwrap();
    let after = paint(&mut ui, c);
    assert_eq!(grid_lines(&after), lines, "a grade fica");
    // A moldura sim: nenhum contorno visível do tamanho do controle.
    let frame = after.iter().any(|op| matches!(op, Op::StrokeRect { rect, color, .. } if rect.width >= 590.0 && color.a > 0));
    assert!(!frame, "a moldura some");
    // Uma cor de borda muda a moldura e não a grade.
    let red = Color::rgb(255, 0, 0);
    ui.set_prop(c, "border_color", red).unwrap();
    let ops = paint(&mut ui, c);
    assert!(ops.iter().any(|op| matches!(op, Op::StrokeRect { color, .. } if *color == red)), "a moldura na cor pedida");
    assert!(!ops.iter().any(|op| matches!(op, Op::Line { color, .. } if color.r == 255 && color.g == 0 && color.b == 0)), "a grade na cor do tema");
}

/// Item 68: a coluna empilhada arredondava os quatro cantos de cada pedaço, e o fundo aparecia
/// entre as cores. A barra deitada empilhada já pintava sem raio.
#[test]
fn stacked_columns_have_no_gaps_between_the_pieces() {
    let (mut ui, c) = chart(ChartKind::StackedBar);
    let ops = paint(&mut ui, c);
    let pieces: Vec<(RectF, f32)> = ops
        .iter()
        .filter_map(|op| match op {
            Op::FillRect { rect, radius, .. } if rect.width < 200.0 && rect.width > 12.0 && rect.height > 12.0 => Some((*rect, *radius)),
            _ => None,
        })
        .collect();
    assert!(pieces.len() >= 6, "dois pedaços por coluna: {pieces:?}");
    assert!(pieces.iter().all(|(_, r)| *r == 0.0), "sem raio nos pedaços: {pieces:?}");
}

/// Os traços das séries (as linhas do gráfico), cada um com quantos pontos tem.
fn strokes(ops: &[Op], color: Color) -> Vec<usize> {
    ops.iter()
        .filter_map(|op| match op {
            Op::StrokePath { contours, color: c, .. } if *c == color => Some(contours.iter().map(|(p, _)| p.len()).sum()),
            _ => None,
        })
        .collect()
}

fn line_of(kind: ChartKind, values: &str) -> (Ui, ComponentId) {
    let (mut ui, c) = chart(kind);
    ui.set_prop(c, "labels", ["Jan", "Fev", "Mar", "Abr", "Mai", "Jun"]).unwrap();
    ui.set_prop(c, "series", format!(r##"[{{"name": "A", "values": {values}, "color": "#FF0000", "point": "none"}}]"##)).unwrap();
    ui.layout();
    (ui, c)
}

/// O valor que falta (`null`) parte a linha e a área, e não vira zero.
#[test]
fn a_missing_value_breaks_the_line_and_the_area() {
    let red = Color::rgb(255, 0, 0);
    let (mut ui, c) = line_of(ChartKind::Line, "[30, 50, null, 40, 60, 45]");
    assert_eq!(strokes(&paint(&mut ui, c), red), [2, 3], "dois trechos: Jan e Fev; Abr, Mai e Jun");
    ui.set_prop(c, "span_gaps", true).unwrap();
    assert_eq!(strokes(&paint(&mut ui, c), red), [5], "o span_gaps liga por cima do que falta");
    // A propriedade guarda o `null` (e não um zero).
    let PropValue::String(series) = ui.get_prop(c, "series").unwrap() else { panic!() };
    let read: serde_json::Value = serde_json::from_str(&series).unwrap();
    assert!(read[0]["values"][2].is_null() && read[0]["values"][3] == 40.0, "{series}");

    let (mut ui, c) = line_of(ChartKind::Area, "[30, 50, null, 40, 60, 45]");
    let areas = |ops: &[Op]| ops.iter().filter(|op| matches!(op, Op::FillPath { color, .. } if (color.r, color.g, color.b) == (255, 0, 0))).count();
    assert_eq!(areas(&paint(&mut ui, c)), 2);
    ui.set_prop(c, "span_gaps", true).unwrap();
    assert_eq!(areas(&paint(&mut ui, c)), 1);
}

/// O ponto sozinho entre dois vazios aparece, mesmo sem marcadores; o vazio nas pontas não parte.
#[test]
fn a_lone_value_between_two_gaps_is_a_dot() {
    let red = Color::rgb(255, 0, 0);
    let (mut ui, c) = line_of(ChartKind::Line, "[null, 50, null, 40, 60, null]");
    let ops = paint(&mut ui, c);
    assert_eq!(strokes(&ops, red), [2]);
    // (o outro círculo vermelho é o da legenda, se houver.)
    let dots = |ops: &[Op]| ops.iter().filter(|op| matches!(op, Op::FillEllipse { color, .. } if *color == red)).count();
    ui.set_prop(c, "span_gaps", true).unwrap();
    assert_eq!(dots(&ops), dots(&paint(&mut ui, c)) + 1);
}

/// Todos os tipos aguentam valores faltando (e a série sem nenhum), sem coordenada inválida.
#[test]
fn every_kind_paints_with_missing_values() {
    for kind in ChartKind::NAMES {
        for values in ["[null, 5, null, 2, 7, null]", "[null, null, null, null, null, null]", "[null]"] {
            let (mut ui, c) = line_of(ChartKind::Line, values);
            ui.set_prop(c, "kind", *kind).unwrap();
            ui.layout();
            for op in paint(&mut ui, c) {
                assert!(!format!("{op:?}").contains("NaN"), "{kind} com {values}: {op:?}");
            }
        }
    }
}

/// O Chart.js: `null` no lugar do ponto ou no `y`.
#[test]
fn the_chart_js_null_is_a_missing_value() {
    let (mut ui, c) = chart(ChartKind::Line);
    ui.set_prop(c, "json", r#"{"labels": ["a", "b", "c"], "datasets": [{"data": [1, null, 3]}, {"data": [{"x": 1, "y": 2}, {"x": 2, "y": null}, {"x": 3, "y": 4}]}]}"#).unwrap();
    let chart = ui.get::<Chart>(c).unwrap();
    let read = |s: usize| (0..3).map(|i| chart.data()[s].value(i)).collect::<Vec<_>>();
    assert_eq!(read(0), [Some(1.0), None, Some(3.0)]);
    assert_eq!((read(1), chart.data()[1].x.clone()), (vec![Some(2.0), None, Some(4.0)], vec![1.0, 2.0, 3.0]));
}

/// Muitos pontos (a linha reduzida por pixel): o trecho que falta continua aparecendo.
#[test]
fn a_reduced_line_keeps_the_gap() {
    let red = Color::rgb(255, 0, 0);
    let values: Vec<String> = (0..50_000).map(|i| if (20_000..30_000).contains(&i) { "null".into() } else { (i % 100).to_string() }).collect();
    let (mut ui, c) = line_of(ChartKind::Line, &format!("[{}]", values.join(",")));
    assert_eq!(strokes(&paint(&mut ui, c), red).len(), 2);
    ui.set_prop(c, "span_gaps", true).unwrap();
    assert_eq!(strokes(&paint(&mut ui, c), red).len(), 1);
}
