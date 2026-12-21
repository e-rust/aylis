//! A forma da janela (`window_shape`) em retângulos de pixels, linha por linha: a região de
//! entrada do X11 (XFixes) e do Wayland (`wl_surface.set_input_region`), para o clique passar
//! pelos furos e por fora da forma. O desenho suave da borda é do Aylis; a região é serrilhada.

/// Os retângulos `(x, y, largura, altura)` em pixels da janela (`width` × `height`) cobertos pela
/// forma, com as medidas dela em unidades do form vezes `scale`. Linhas seguidas com os mesmos
/// trechos viram um retângulo só (um quadro com um furo dá 4).
#[cfg_attr(not(all(target_os = "linux", not(target_os = "android"))), allow(dead_code))]
pub(crate) fn shape_rects(shape: &aylis_core::ClipShape, (width, height): (u32, u32), scale: f32) -> Vec<(i32, i32, u32, u32)> {
    let scale = scale.max(f32::EPSILON);
    let rect = aylis_core::RectF::new(0.0, 0.0, width as f32 / scale, height as f32 / scale);
    let path = shape.outline(rect).map_points(|p| aylis_core::PointF::new(p.x * scale, p.y * scale));
    let figures: Vec<Vec<aylis_core::PointF>> = path.flatten(24).into_iter().map(|(p, _)| p).filter(|p| p.len() >= 3).collect();
    let mut out: Vec<(i32, i32, u32, u32)> = Vec::new();
    // Os trechos da linha anterior e onde começaram (para juntar as linhas iguais).
    let mut open: Vec<((i32, i32), i32)> = Vec::new();
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for y in 0..=height as i32 {
        let spans = if y < height as i32 { row_spans(&figures, y as f32 + 0.5, path.even_odd, width as i32, &mut crossings) } else { Vec::new() };
        let mut next = Vec::with_capacity(spans.len());
        for (span, start) in open.drain(..) {
            if spans.contains(&span) {
                next.push((span, start));
            } else {
                out.push((span.0, start, (span.1 - span.0) as u32, (y - start) as u32));
            }
        }
        for span in spans {
            if !next.iter().any(|(s, _)| *s == span) {
                next.push((span, y));
            }
        }
        open = next;
    }
    out.sort_by_key(|r| (r.1, r.0));
    out
}

/// Os trechos `[x0, x1)` da linha `y` dentro das figuras (a regra do preenchimento: par-ímpar ou
/// não zero), cortados na largura.
fn row_spans(figures: &[Vec<aylis_core::PointF>], y: f32, even_odd: bool, width: i32, crossings: &mut Vec<(f32, i32)>) -> Vec<(i32, i32)> {
    crossings.clear();
    for points in figures {
        let n = points.len();
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            if (a.y <= y) != (b.y <= y) {
                let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
                crossings.push((x, if b.y > a.y { 1 } else { -1 }));
            }
        }
    }
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spans = Vec::new();
    let mut winding = 0;
    let mut from = 0.0f32;
    for &(x, dir) in crossings.iter() {
        let inside = if even_odd { winding % 2 != 0 } else { winding != 0 };
        winding += if even_odd { 1 } else { dir };
        let now = if even_odd { winding % 2 != 0 } else { winding != 0 };
        if !inside && now {
            from = x;
        } else if inside && !now {
            let (x0, x1) = ((from.round() as i32).clamp(0, width), (x.round() as i32).clamp(0, width));
            if x1 > x0 {
                spans.push((x0, x1));
            }
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::shape_rects;

    /// Pedido de um app que grava a tela: a moldura em volta da área gravada, com o furo no meio
    /// por onde o clique passa.
    #[test]
    fn a_frame_with_a_hole_becomes_four_rectangles() {
        let mut path = aylis_core::Path::new();
        path.rect(aylis_core::RectF::new(0.0, 0.0, 100.0, 80.0), 0.0);
        path.rect(aylis_core::RectF::new(10.0, 10.0, 80.0, 60.0), 0.0);
        path.even_odd = true;
        let shape = aylis_core::ClipShape::Path(std::sync::Arc::new(path));
        let rects = shape_rects(&shape, (100, 80), 1.0);
        assert_eq!(rects, vec![(0, 0, 100, 10), (0, 10, 10, 60), (90, 10, 10, 60), (0, 70, 100, 10)]);
        // Na escala 2, o dobro.
        let rects = shape_rects(&shape, (200, 160), 2.0);
        assert_eq!(rects[0], (0, 0, 200, 20));
        assert_eq!(rects.len(), 4);
    }

    #[test]
    fn an_ellipse_covers_about_its_area() {
        let rects = shape_rects(&aylis_core::ClipShape::Ellipse, (200, 100), 1.0);
        let area: u64 = rects.iter().map(|r| u64::from(r.2) * u64::from(r.3)).sum();
        let ideal = std::f64::consts::PI * 100.0 * 50.0;
        assert!((area as f64 - ideal).abs() / ideal < 0.02, "{area} × {ideal}");
        assert!(rects.iter().all(|r| r.0 >= 0 && r.0 + r.2 as i32 <= 200 && r.1 >= 0 && r.1 + r.3 as i32 <= 100));
    }
}
