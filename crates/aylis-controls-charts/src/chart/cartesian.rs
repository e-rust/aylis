//! Os gráficos com eixos: linha, barra, área, dispersão, bolhas, os empilhados, barras
//! deitadas e o misto.
//!
//! - Eixo Y: à esquerda e, se alguma série pedir, à direita; linear ou logarítmico,
//!   automático ou de `y_min` a `y_max`, invertido com `reverse`.
//! - Eixo X: os rótulos (categorias), datas (`time_axis`, posições pelo tempo) ou números
//!   (dispersão e bolhas); o zoom mostra uma parte dele.
//! - Séries: linha reta, em degraus ou suavizada (monotônica: não passa dos pontos),
//!   tracejada, com pontos de vários desenhos e área até o zero, o fundo, o topo ou outra
//!   série.

use aylis_core::{Brush, Canvas, Color, PaintCtx, Path, PointF, RectF, Stroke, TextAlign};

use super::{Chart, ChartKind, Hit, PointStyle, Series, SeriesFill, SeriesKind, Shape, nice_scale, short, small_text};

/// Como uma série é desenhada neste gráfico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draw {
    Line,
    Bar,
    Area,
    Scatter,
    Bubble,
}

fn draw_of(kind: ChartKind, s: &Series) -> Draw {
    match kind {
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::HorizontalBar => Draw::Bar,
        ChartKind::Area | ChartKind::StackedArea => Draw::Area,
        ChartKind::Scatter => Draw::Scatter,
        ChartKind::Bubble => Draw::Bubble,
        ChartKind::Mixed => match s.kind {
            Some(SeriesKind::Bar) => Draw::Bar,
            Some(SeriesKind::Area) => Draw::Area,
            Some(SeriesKind::Scatter) => Draw::Scatter,
            _ => Draw::Line,
        },
        _ => Draw::Line,
    }
}

fn stacked(kind: ChartKind) -> bool {
    matches!(kind, ChartKind::StackedBar | ChartKind::StackedLine | ChartKind::StackedArea)
}

/// Um eixo de valores.
#[derive(Clone, Copy, Debug)]
struct Axis {
    min: f64,
    max: f64,
    step: f64,
    log: bool,
    reverse: bool,
}

impl Axis {
    /// De `lo` a `hi` (no logarítmico, `lo` é o menor positivo); `fixed`: mínimo e máximo à mão.
    fn new(lo: f64, hi: f64, log: bool, reverse: bool, fixed: Option<(f64, f64)>) -> Axis {
        if log {
            // Sem nenhum valor positivo o menor positivo vinha `f64::MAX` e o eixo ia ao infinito
            // (o laço das marcas não terminava): sem dado válido, de 1 a 10.
            let lo = if lo > 0.0 && lo < 1e300 { lo } else { 1.0 };
            let hi = if hi > lo && hi < 1e300 { hi } else { lo * 10.0 };
            let (mut min, mut max) = (10f64.powf(lo.log10().floor()), 10f64.powf(hi.log10().ceil()));
            if let Some((a, b)) = fixed.filter(|(a, b)| *a > 0.0 && b > a) {
                (min, max) = (a, b);
            }
            if max <= min {
                max = min * 10.0;
            }
            return Axis { min, max, step: 0.0, log, reverse };
        }
        let (min, max, step) = match fixed {
            Some((a, b)) if b > a => (a, b, nice_scale(a, b).2),
            _ => nice_scale(lo, hi),
        };
        Axis { min, max, step, log, reverse }
    }

    /// Onde `v` cai, de 0 (embaixo) a 1 (em cima).
    fn frac(&self, v: f64) -> f64 {
        let t = if self.log {
            (v.max(self.min * 1e-6).log10() - self.min.log10()) / (self.max.log10() - self.min.log10())
        } else {
            (v - self.min) / (self.max - self.min)
        };
        if self.reverse { 1.0 - t } else { t }
    }

    fn ticks(&self) -> Vec<f64> {
        // Teto de marcas: nenhum eixo na tela tem mil, e um eixo estragado (infinito, passo
        // pequeno demais) não prende o laço.
        const MAX_TICKS: usize = 1000;
        let mut out = Vec::new();
        if self.log {
            let mut v = self.min;
            while v <= self.max * 1.0001 && v > 0.0 && v.is_finite() && out.len() < MAX_TICKS {
                out.push(v);
                v *= 10.0;
            }
        } else if self.step > 0.0 {
            let mut v = self.min;
            while v <= self.max + self.step * 0.01 && v.is_finite() && out.len() < MAX_TICKS {
                out.push(v);
                v += self.step;
            }
        }
        out
    }

    /// Onde fica o zero (ou a ponta de baixo, se o zero não estiver no eixo).
    fn base(&self) -> f64 {
        if self.log { self.min } else { 0.0f64.clamp(self.min, self.max) }
    }
}

/// O eixo X.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum XAxis {
    /// Um lugar por rótulo (`n` deles).
    Category(usize),
    /// Datas (dias desde 1970): de `lo` a `hi`.
    Time(f64, f64),
    /// Números (dispersão e bolhas).
    Value(f64, f64),
}

/// Um ponto de uma série: o índice, o X (no modo do eixo), o valor e a base (no
/// empilhado, onde a série de baixo terminou).
#[derive(Clone, Copy, Debug)]
struct Point {
    index: usize,
    x: f64,
    y: f64,
    base: f64,
    /// Falta valor entre o ponto anterior e este: a linha e a área recomeçam aqui.
    gap: bool,
}

/// Os trechos de uma linha: os pontos seguidos, sem um valor faltando entre eles.
fn runs(points: &[Point]) -> impl Iterator<Item = &[Point]> {
    points.chunk_by(|_, next| !next.gap)
}

/// Acima de quantos pontos por pixel da largura uma linha é reduzida.
const REDUCE_ABOVE: f64 = 4.0;

/// Uma linha enorme (o sensor, o osciloscópio) reduzida por pixel: em cada coluna de pixel,
/// o primeiro, o menor, o maior e o último ponto, na ordem (o desenho sai igual, com os
/// picos, e o custo segue a largura e não a série). Guardada entre os quadros: passar o
/// mouse ou piscar o cursor não percorre a série de novo.
pub(crate) struct Reduced {
    version: u64,
    series: usize,
    /// A soma das empilhadas de que a redução saiu ([`Stacks::tag`]); 0 nas outras.
    stack: u64,
    /// Os extremos da série inteira (o eixo Y automático é o da série toda) e o menor
    /// positivo (o logarítmico).
    lo: f64,
    hi: f64,
    min_pos: f64,
    /// O menor e o maior X da série no eixo de números (o misto com dispersão) e se o X cresce
    /// com o índice (em ordem, são o primeiro e o último); `None` sem nenhum X finito (aí a
    /// linha não é reduzida, e a entrada só guarda isso).
    x_span: Option<((f64, f64), bool)>,
    /// Feita no eixo de números (trocar o tipo do gráfico muda o eixo sem mudar os dados).
    numeric: bool,
    /// A faixa de índices, as colunas e a janela do zoom da última redução, e os índices
    /// escolhidos.
    range: (usize, usize),
    columns: usize,
    window: (u64, u64),
    picked: Vec<Picked>,
}

/// O primeiro índice em `0..len` em que `before` deixa de valer (`before` é verdadeiro e depois
/// falso, como no `partition_point`).
fn partition(len: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, len);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if before(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Os extremos da série (guardados por versão dos dados).
fn summary(values: &[f64]) -> (f64, f64, f64) {
    let (mut lo, mut hi, mut min_pos) = (f64::MAX, f64::MIN, f64::MAX);
    for &v in values.iter().filter(|v| v.is_finite()) {
        lo = lo.min(v);
        hi = hi.max(v);
        if v > 0.0 {
            min_pos = min_pos.min(v);
        }
    }
    (lo, hi, min_pos)
}

/// As séries empilhadas somadas ponto a ponto: o topo de cada uma em cada índice (a base é o
/// topo menos o valor). Refeita só quando os dados mudam ou quando muda quem está escondido ou
/// em que eixo: com milhões de pontos, somar a cada quadro (num mapa por índice) custava mais
/// que o desenho reduzido.
pub(crate) struct Stacks {
    version: u64,
    /// (escondida, no eixo da direita) de cada série: a soma depende disso.
    key: Vec<(bool, bool)>,
    /// Um resumo da `key`: a redução guardada de uma série empilhada vale só para esta soma.
    tag: u64,
    /// O topo de cada série em cada índice; vazio nas escondidas.
    tops: Vec<Vec<f64>>,
    /// O menor e o maior (dos topos e das bases) e o menor positivo de cada série.
    extremes: Vec<(f64, f64, f64)>,
}

/// A soma das empilhadas (do cache, se os dados e as séries visíveis são os mesmos). Na
/// animação os valores mudam a cada quadro: soma sem guardar. Positivos e negativos se
/// empilham separados, e cada eixo Y tem a sua pilha.
fn stacks(chart: &Chart, data: &[Series], animating: bool) -> std::rc::Rc<Stacks> {
    let key: Vec<(bool, bool)> = data.iter().map(|s| (s.hidden, s.right_axis)).collect();
    if !animating {
        if let Some(s) = chart.stacks.borrow().as_ref().filter(|s| s.version == chart.data_version && s.key == key) {
            return s.clone();
        }
    }
    let n = data.iter().map(|s| s.values.len()).max().unwrap_or(0);
    // [eixo da direita][negativos]: os acumulados, criados só os usados.
    let mut acc: [[Vec<f64>; 2]; 2] = Default::default();
    let mut tops = Vec::with_capacity(data.len());
    let mut extremes = Vec::with_capacity(data.len());
    for s in data {
        if s.hidden {
            tops.push(Vec::new());
            extremes.push((f64::MAX, f64::MIN, f64::MAX));
            continue;
        }
        let [pos, neg] = &mut acc[usize::from(s.right_axis)];
        if pos.is_empty() {
            pos.resize(n, 0.0);
            neg.resize(n, 0.0);
        }
        let mut top = Vec::with_capacity(s.values.len());
        let (mut lo, mut hi, mut min_pos) = (f64::MAX, f64::MIN, f64::MAX);
        for (i, &v) in s.values.iter().enumerate() {
            // O que falta não soma nem tem topo.
            if !v.is_finite() {
                top.push(f64::NAN);
                continue;
            }
            let a = if v >= 0.0 { &mut pos[i] } else { &mut neg[i] };
            let base = *a;
            *a += v;
            for y in [base, *a] {
                lo = lo.min(y);
                hi = hi.max(y);
                if y > 0.0 {
                    min_pos = min_pos.min(y);
                }
            }
            top.push(*a);
        }
        tops.push(top);
        extremes.push((lo, hi, min_pos));
    }
    let tag = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (chart.data_version, &key).hash(&mut h);
        // 0 é o "não empilhada" do [`Reduced::stack`].
        h.finish().max(1)
    };
    let stacks = std::rc::Rc::new(Stacks { version: chart.data_version, key, tag, tops, extremes });
    if !animating {
        *chart.stacks.borrow_mut() = Some(stacks.clone());
    }
    stacks
}

/// O menor e o maior X de uma série no eixo de números (o `x` de cada ponto ou, sem ele, o
/// índice) e se ele cresce com o índice. Em ordem (todos finitos), a janela vira uma busca
/// binária e cada coluna de pixel é uma faixa de índices ([`reduce`]); fora de ordem (o laço),
/// a redução é pelos trechos seguidos ([`reduce_runs`]). `None` sem nenhum X finito.
fn x_span(x: &[f64], len: usize) -> Option<((f64, f64), bool)> {
    if len == 0 {
        return None;
    }
    if x.is_empty() {
        return Some(((0.0, (len - 1) as f64), true));
    }
    let x = x.get(..len)?;
    let mut ordered = true;
    let (mut lo, mut hi, mut prev) = (f64::MAX, f64::MIN, f64::NEG_INFINITY);
    for &v in x {
        if !v.is_finite() {
            ordered = false;
            continue;
        }
        if v < prev {
            ordered = false;
        }
        prev = v;
        lo = lo.min(v);
        hi = hi.max(v);
    }
    (lo <= hi).then_some(((lo, hi), ordered))
}

/// `AYLIS_CHART_LOOP_POINTS=1`: a linha com o X fora de ordem desenhada ponto por ponto, como
/// antes da redução por trechos (o "antes" da medição no mesmo binário: `stacked_and_mixed_cost`
/// com o caso `misto_laco`, em `tests/huge_series.rs`).
fn loop_point_by_point() -> bool {
    #[cfg(test)]
    if let Some(on) = tests::POINT_BY_POINT.with(|c| c.get()) {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AYLIS_CHART_LOOP_POINTS").is_some_and(|v| v == "1"))
}

/// Duas listas de pontos em ordem crescente numa só, sem repetir.
fn merge(a: &[Picked], b: &[Picked]) -> Vec<Picked> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let next = if j >= b.len() || (i < a.len() && a[i].0 <= b[j].0) {
            i += 1;
            a[i - 1]
        } else {
            j += 1;
            b[j - 1]
        };
        if out.last().is_none_or(|l: &Picked| l.0 != next.0) {
            out.push(next);
        }
    }
    out
}

/// Uma série a reduzir por pixel depois de saber o eixo X: onde ela está em `series_pts`, o
/// índice dela, os extremos da série inteira, o menor e o maior X (no eixo de números) e se o X
/// cresce com o índice.
struct Pending {
    at: usize,
    series: usize,
    extremes: (f64, f64, f64),
    x_span: (f64, f64),
    ordered: bool,
}

/// Um ponto escolhido pela redução: o índice, e se faltam valores entre a coluna anterior e a dele
/// (o buraco dentro de uma coluna é menor que um pixel e não aparece).
pub(super) type Picked = (usize, bool);

/// Os índices de um trecho (o primeiro, o do menor, o do maior e o último), na ordem e sem
/// repetir.
fn flush(b: &mut [usize; 4], picked: &mut Vec<Picked>) {
    b.sort_unstable();
    for (k, &i) in b.iter().enumerate() {
        if k == 0 || i != b[k - 1] {
            picked.push((i, k == 0 && picked.last().is_some_and(|(last, _)| last + 1 != i)));
        }
    }
}

/// Os índices de `first..=last` que ficam, `columns` colunas, `value(i)` o valor de cada
/// índice e `column(i)` a coluna dele (crescente).
pub(super) fn reduce(value: impl Fn(usize) -> f64, first: usize, last: usize, columns: usize, column: impl Fn(usize) -> usize) -> Vec<Picked> {
    let mut picked = Vec::with_capacity(columns * 4 + 2);
    // O que falta fica de fora: a faixa começa no primeiro valor.
    let Some(first) = (first..=last).find(|&i| value(i).is_finite()) else { return picked };
    // O primeiro, o menor, o maior e o último da coluna atual.
    let mut bucket = [first; 4];
    let mut current = column(first);
    // O menor e o maior valor da coluna (sem recalcular o `value` deles a cada índice).
    let (mut lo, mut hi) = (value(first), value(first));
    for i in first + 1..=last {
        let v = value(i);
        if !v.is_finite() {
            continue;
        }
        let c = column(i);
        if c != current {
            flush(&mut bucket, &mut picked);
            bucket = [i; 4];
            (lo, hi) = (v, v);
            current = c;
            continue;
        }
        if v < lo {
            bucket[1] = i;
            lo = v;
        }
        if v > hi {
            bucket[2] = i;
            hi = v;
        }
        bucket[3] = i;
    }
    flush(&mut bucket, &mut picked);
    picked
}

/// Os índices que ficam de uma linha com o X fora de ordem (o laço, a curva de Lissajous), na
/// ordem dos dados: cada trecho de pontos seguidos na mesma coluna de pixel vira o primeiro, o
/// do menor, o do maior e o último dele. Juntar por coluna, como o [`reduce`], ligaria pontos de
/// voltas diferentes do laço; aqui só se junta o que já era seguido, e o trecho cabe numa coluna,
/// então o desenho sai igual e o custo segue o caminho na tela, não a série. `column(i)`: a
/// coluna do índice, `None` sem X finito (o ponto fica sozinho, como no ponto por ponto).
fn reduce_runs(value: impl Fn(usize) -> f64, len: usize, column: impl Fn(usize) -> Option<i64>) -> Vec<Picked> {
    let mut picked = Vec::new();
    let Some(first) = (0..len).find(|&i| value(i).is_finite()) else { return picked };
    let mut bucket = [first; 4];
    let mut current = column(first);
    let (mut lo, mut hi) = (value(first), value(first));
    for i in first + 1..len {
        let v = value(i);
        if !v.is_finite() {
            continue;
        }
        let c = column(i);
        if c.is_none() || c != current {
            flush(&mut bucket, &mut picked);
            bucket = [i; 4];
            (lo, hi) = (v, v);
            current = c;
            continue;
        }
        if v < lo {
            bucket[1] = i;
            lo = v;
        }
        if v > hi {
            bucket[2] = i;
            hi = v;
        }
        bucket[3] = i;
    }
    flush(&mut bucket, &mut picked);
    picked
}

/// Monta e desenha. `area`: o espaço do gráfico (sem título nem legenda).
pub(super) fn paint(chart: &Chart, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, area: RectF, data: &[Series]) {
    if chart.kind == ChartKind::HorizontalBar {
        return paint_horizontal(chart, canvas, ctx, area, data);
    }
    let kind = chart.kind;
    let n = chart.points();
    // Dispersão antiga: sem X nos pontos, a 1ª série é o X das outras.
    let legacy_x = kind == ChartKind::Scatter && data.len() >= 2 && data.iter().all(|s| s.x.is_empty());
    // As datas dos rótulos, lidas uma vez por versão dos dados (`Chart::times`).
    let times_info = chart.time_axis.then(|| chart.times());
    let times: Option<&[Option<f64>]> = times_info.as_ref().map(|t| t.values.as_slice());
    let numeric = matches!(kind, ChartKind::Scatter | ChartKind::Bubble) || data.iter().any(|s| !s.hidden && matches!(draw_of(kind, s), Draw::Scatter | Draw::Bubble) && !s.x.is_empty());
    // Os pontos de cada série visível.
    let mut series_pts: Vec<(usize, Draw, Vec<Point>)> = Vec::new();
    // As linhas enormes no eixo de categorias (o índice é o X): os pontos saem depois, da
    // redução por pixel na janela do zoom; aqui, só os extremos da série inteira. Na animação
    // (os valores mudam a cada quadro), sem guardar.
    let animating = !chart.anim_from.borrow().is_empty();
    // Empilhados: cada série começa onde as de baixo (no mesmo eixo) terminaram, positivos e
    // negativos separados. A soma é refeita só por versão dos dados (`stacks`).
    let stack = stacked(kind).then(|| stacks(chart, data, animating));
    // No eixo de datas, todas as datas lá e em ordem. No de números (o misto com dispersão), o
    // `x` em ordem é reduzido por coluna e o fora de ordem, pelos trechos seguidos (`x_span`).
    let reducible = !legacy_x && times_info.as_ref().is_none_or(|t| t.ordered);
    let mut pending: Vec<Pending> = Vec::new();
    for (si, s) in data.iter().enumerate() {
        if s.hidden || (legacy_x && si == 0) {
            continue;
        }
        let draw = draw_of(kind, s);
        // A linha, a área e as barras (empilhadas, a pilha inteira é desenhada por coluna).
        let shape = matches!(draw, Draw::Line | Draw::Area | Draw::Bar);
        let fits = times.is_none_or(|t| s.values.len() <= t.len()) && (!numeric || s.x.is_empty() || s.x.len() >= s.values.len());
        if reducible && shape && fits && s.values.len() as f64 > REDUCE_ABOVE * area.width.max(1.0) as f64 {
            if let Some(st) = &stack {
                pending.push(Pending { at: series_pts.len(), series: si, extremes: st.extremes[si], x_span: (0.0, 0.0), ordered: true });
                series_pts.push((si, draw, Vec::new()));
                continue;
            }
            let cached = (!animating)
                .then(|| {
                    chart.reduced.borrow().iter().find(|r| r.version == chart.data_version && r.series == si && r.stack == 0 && r.numeric == numeric).map(|r| ((r.lo, r.hi, r.min_pos), r.x_span))
                })
                .flatten();
            let (extremes, span) = cached.unwrap_or_else(|| (summary(&s.values), if numeric { x_span(&s.x, s.values.len()) } else { Some(((0.0, 0.0), true)) }));
            // O X fora de ordem (só no eixo de números) é reduzido pelos trechos seguidos
            // (`reduce_runs`), salvo com `AYLIS_CHART_LOOP_POINTS=1` (o antes da medição).
            if let Some((span, ordered)) = span.filter(|(_, ordered)| *ordered || !loop_point_by_point()) {
                pending.push(Pending { at: series_pts.len(), series: si, extremes, x_span: span, ordered });
                series_pts.push((si, draw, Vec::new()));
                continue;
            }
            // Sem X finito (ou fora de ordem com `AYLIS_CHART_LOOP_POINTS=1`): ponto por ponto,
            // como antes. Guardado, para não conferir a série inteira de novo a cada quadro.
            if cached.is_none() && !animating {
                let (lo, hi, min_pos) = extremes;
                chart.reduced.borrow_mut().push(Reduced {
                    version: chart.data_version,
                    series: si,
                    stack: 0,
                    lo,
                    hi,
                    min_pos,
                    x_span: span,
                    numeric,
                    range: (0, 0),
                    columns: 0,
                    window: (0, 0),
                    picked: Vec::new(),
                });
            }
        }
        let tops = stack.as_ref().map(|st| st.tops[si].as_slice());
        // O último índice com ponto: um salto depois dele é um valor que falta. Sem o X (a data que
        // não se lê), o ponto só não aparece, como antes.
        let mut missing = false;
        let mut started = false;
        let pts = s
            .values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                if !v.is_finite() {
                    missing = true;
                    return None;
                }
                let x = if legacy_x {
                    *data[0].values.get(i)?
                } else if numeric {
                    s.x.get(i).copied().unwrap_or(i as f64)
                } else if let Some(t) = &times {
                    t.get(i).copied().flatten()?
                } else {
                    i as f64
                };
                if !x.is_finite() {
                    missing = true;
                    return None;
                }
                let gap = std::mem::take(&mut missing) && started && !chart.span_gaps;
                started = true;
                Some(match tops {
                    Some(t) => Point { index: i, x, y: t[i], base: t[i] - v, gap },
                    None => Point { index: i, x, y: *v, base: 0.0, gap },
                })
            })
            .collect();
        series_pts.push((si, draw, pts));
    }
    // As faixas de cada eixo.
    let range = |right: bool| {
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        let mut min_pos = f64::MAX;
        let mut any = false;
        for (si, draw, pts) in &series_pts {
            if data[*si].right_axis != right {
                continue;
            }
            any = true;
            for p in pts {
                for v in [p.y, if stacked(kind) || matches!(draw, Draw::Bar | Draw::Area) { p.base } else { p.y }] {
                    lo = lo.min(v);
                    hi = hi.max(v);
                    if v > 0.0 {
                        min_pos = min_pos.min(v);
                    }
                }
            }
        }
        // As reduzidas: os extremos da série inteira (a área e a barra vão até o zero).
        for p in &pending {
            let (l, h, m) = p.extremes;
            if data[p.series].right_axis != right {
                continue;
            }
            any = true;
            let area_base = if matches!(series_pts[p.at].1, Draw::Area | Draw::Bar) { 0.0 } else { l };
            lo = lo.min(l).min(area_base);
            hi = hi.max(h).max(area_base);
            min_pos = min_pos.min(m);
        }
        any.then_some((lo, hi, min_pos))
    };
    let fixed = (!chart.auto_scale).then_some((chart.y_min, chart.y_max));
    let make_axis = |r: Option<(f64, f64, f64)>, fixed: Option<(f64, f64)>| {
        let (lo, hi, min_pos) = r.unwrap_or((0.0, 1.0, 1.0));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else if chart.log_scale { (min_pos, hi) } else { (lo.min(0.0), hi.max(0.0)) };
        // Uma folga em cima: a linha que chega ao máximo (a acurácia em 1) não fica colada no
        // topo do gráfico, e a bolha não corta na borda.
        let hi = if !chart.log_scale && hi > 0.0 { hi + (hi - lo) * if kind == ChartKind::Bubble { 0.12 } else { 0.05 } } else { hi };
        Axis::new(lo, hi, chart.log_scale, chart.reverse, fixed)
    };
    let left = make_axis(range(false).or_else(|| range(true)), fixed);
    let right = range(true).filter(|_| range(false).is_some()).map(|r| make_axis(Some(r), None));

    // O eixo X.
    let x_axis = if numeric || legacy_x {
        // As linhas reduzidas entram pelo primeiro e o último X (os pontos saem depois).
        let (lo, hi) = series_pts
            .iter()
            .flat_map(|(_, _, p)| p.iter().map(|p| p.x))
            .chain(pending.iter().flat_map(|p| [p.x_span.0, p.x_span.1]))
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
        // Uma folga nas pontas: os pontos (e as bolhas) não ficam em cima da borda.
        let pad = (hi - lo).max(1e-9) * if kind == ChartKind::Bubble { 0.12 } else { 0.05 };
        let (min, max, _) = nice_scale(lo - pad, hi + pad);
        XAxis::Value(min, max)
    } else if let Some(t) = &times {
        let (lo, hi) = t.iter().flatten().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        if lo > hi { XAxis::Category(n) } else if hi - lo < 1e-9 { XAxis::Time(lo - 0.5, hi + 0.5) } else { XAxis::Time(lo - (hi - lo) * 0.03, hi + (hi - lo) * 0.03) }
    } else {
        XAxis::Category(n)
    };
    chart.x_axis.set(Some(x_axis));
    // Ligado a um `ChartSync`: a janela é a dele (a que veio de outro gráfico ou do app).
    if let Some(range) = chart.sync_range(ctx.ui) {
        let window = range.as_ref().and_then(|(a, b)| chart.window_of(x_axis, (a, b))).unwrap_or((0.0, 1.0));
        chart.window.set(window);
        *chart.published_range.borrow_mut() = None;
    }
    // As séries enormes: os pontos da janela do zoom, reduzidos por coluna de pixel (a área
    // é mais larga que o desenho: a coluna nunca é mais grossa que um pixel). No eixo de
    // categorias o X é o índice; no de datas, a data do rótulo; no de números, o `x` do ponto
    // (nos dois, em ordem: a janela vira uma busca binária). Empilhada, a redução é do topo e
    // da base (a borda de baixo da área e da barra é a série de baixo).
    if !pending.is_empty() {
        let (w0, w1) = chart.window.get();
        let span = (w1 - w0).max(1e-6);
        let total = n.max(1) as f64;
        let columns = (area.width.ceil() as usize).max(1);
        let window_bits = (w0.to_bits(), w1.to_bits());
        let mut cache = chart.reduced.borrow_mut();
        cache.retain(|r| r.version == chart.data_version);
        for p in &pending {
            let (si, (lo, hi, min_pos)) = (p.series, p.extremes);
            let s = &data[si];
            let values = &s.values;
            let len = values.len();
            // O X de cada índice (no modo do eixo) e a fração dele no eixo (0 a 1).
            let x_of = |i: usize| -> f64 {
                if numeric {
                    s.x.get(i).copied().unwrap_or(i as f64)
                } else {
                    times.and_then(|t| t[i]).unwrap_or(i as f64)
                }
            };
            let frac = |i: usize| -> f64 {
                match (x_axis, times) {
                    (XAxis::Time(lo, hi), Some(t)) => (t[i].unwrap_or(lo) - lo) / (hi - lo).max(1e-12),
                    (XAxis::Value(lo, hi), _) => (x_of(i) - lo) / (hi - lo).max(1e-12),
                    _ => (i as f64 + 0.5) / total,
                }
            };
            // A faixa à vista, com um ponto a mais de cada lado (a linha chega até a borda). Fora
            // de ordem, a série toda (o que fica fora da janela some no recorte).
            let (first, last) = match x_axis {
                _ if !p.ordered => (0, len - 1),
                XAxis::Time(..) | XAxis::Value(..) => {
                    let first = partition(len, |i| frac(i) < w0).saturating_sub(1);
                    let last = partition(len, |i| frac(i) <= w1).min(len - 1).max(first);
                    (first, last)
                }
                XAxis::Category(_) => {
                    let first = ((w0 * total - 0.5).floor() as isize - 1).clamp(0, len as isize - 1) as usize;
                    let last = ((w1 * total - 0.5).ceil() as isize + 1).clamp(first as isize, len as isize - 1) as usize;
                    (first, last)
                }
            };
            let column = |i: usize| (((frac(i) - w0) / span * columns as f64).floor().max(0.0) as usize).min(columns - 1);
            let tops = stack.as_ref().map(|st| st.tops[si].as_slice());
            let tag = stack.as_ref().map_or(0, |st| st.tag);
            let reuse = if animating {
                None
            } else {
                cache
                    .iter()
                    .find(|r| r.series == si && r.stack == tag && r.numeric == numeric && r.range == (first, last) && r.columns == columns && r.window == window_bits)
                    .map(|r| r.picked.clone())
            };
            let picked = reuse.unwrap_or_else(|| {
                let picked = match tops {
                    // Fora de ordem: os trechos seguidos na mesma coluna, na ordem dos dados. A
                    // coluna sem o limite da janela (o que está antes dela é -1 e o que está
                    // depois, `columns`: o trecho de fora junta, e as pontas dele ficam).
                    _ if !p.ordered => reduce_runs(
                        |i| values[i],
                        len,
                        |i| {
                            let at = (frac(i) - w0) / span * columns as f64;
                            at.is_finite().then(|| at.floor().clamp(-1.0, columns as f64) as i64)
                        },
                    ),
                    Some(t) => merge(&reduce(|i| t[i], first, last, columns, &column), &reduce(|i| t[i] - values[i], first, last, columns, &column)),
                    None => reduce(|i| values[i], first, last, columns, &column),
                };
                if !animating {
                    cache.retain(|r| r.series != si);
                    cache.push(Reduced {
                        version: chart.data_version,
                        series: si,
                        stack: tag,
                        lo,
                        hi,
                        min_pos,
                        x_span: Some((p.x_span, p.ordered)),
                        numeric,
                        range: (first, last),
                        columns,
                        window: window_bits,
                        picked: picked.clone(),
                    });
                }
                picked
            });
            // O ponto sem X (só no fora de ordem) não aparece, e a linha para nele.
            let mut missing = false;
            series_pts[p.at].2 = picked
                .into_iter()
                .filter_map(|(i, gap)| {
                    let x = x_of(i);
                    if !x.is_finite() {
                        missing = true;
                        return None;
                    }
                    let gap = (std::mem::take(&mut missing) || gap) && !chart.span_gaps;
                    Some(match tops {
                        Some(t) => Point { index: i, x, y: t[i], base: t[i] - values[i], gap },
                        None => Point { index: i, x, y: values[i], base: 0.0, gap },
                    })
                })
                .collect();
        }
    }
    let reduced_any = !pending.is_empty();

    // Margens dos rótulos.
    let small = small_text(ctx);
    let label = |v: f64| short(v);
    let width_of = |canvas: &mut dyn Canvas, a: &Axis| a.ticks().iter().map(|v| canvas.measure_text(&label(*v), &small).width).fold(0.0, f32::max) + 10.0;
    let left_w = width_of(canvas, &left);
    let right_w = right.as_ref().map_or(8.0, |a| width_of(canvas, a));
    // Rótulos do X inclinados (`label_angle`): mais espaço embaixo, pelo maior deles.
    let angle = chart.label_angle.clamp(-90.0, 90.0);
    let below = if angle.abs() > 0.5 && matches!(x_axis, XAxis::Category(_)) {
        let longest = chart.data_labels.iter().map(|l| canvas.measure_text(l, &small).width).fold(0.0, f32::max).min(area.height * 0.4);
        longest * angle.to_radians().sin().abs() + 22.0
    } else {
        26.0
    };
    let plot = RectF::new(area.x + left_w, area.y + 4.0, (area.width - left_w - right_w).max(10.0), (area.height - below).max(10.0));
    chart.plot.set(plot);
    let y_px = |a: &Axis, v: f64| plot.bottom() - a.frac(v) as f32 * plot.height;

    // Grade e rótulos do eixo Y (a grade só do da esquerda).
    let grid = Stroke::new(super::grid_color(ctx).with_opacity(0.8), 1.0);
    let mut yl = small.clone();
    yl.h_align = TextAlign::Trailing;
    for t in left.ticks() {
        let y = y_px(&left, t).round() + 0.5;
        canvas.draw_line(PointF::new(plot.x, y), PointF::new(plot.right(), y), &grid);
        canvas.draw_text(&label(t), RectF::new(area.x, y - 9.0, left_w - 6.0, 18.0), &yl);
    }
    if let Some(r) = &right {
        let mut rl = small.clone();
        rl.h_align = TextAlign::Leading;
        for t in r.ticks() {
            let y = y_px(r, t).round() + 0.5;
            canvas.draw_line(PointF::new(plot.right(), y), PointF::new(plot.right() + 4.0, y), &grid);
            canvas.draw_text(&label(t), RectF::new(plot.right() + 6.0, y - 9.0, right_w - 6.0, 18.0), &rl);
        }
    }

    // O eixo X, com o zoom.
    let (w0, w1) = chart.window.get();
    let span = (w1 - w0).max(1e-6);
    let x_frac = |x: f64| -> f64 {
        let t = match x_axis {
            XAxis::Category(n) => (x + 0.5) / n.max(1) as f64,
            XAxis::Time(lo, hi) => (x - lo) / (hi - lo),
            XAxis::Value(lo, hi) => (x - lo) / (hi - lo),
        };
        (t - w0) / span
    };
    let x_px = |x: f64| plot.x + x_frac(x) as f32 * plot.width;
    // A largura de um lugar (barras, colunas da dica).
    let slot = match x_axis {
        XAxis::Category(n) => plot.width / (n.max(1) as f64 * span) as f32,
        _ => {
            // (Os que faltam também têm lugar; nas reduzidas, os pontos que ficaram. A barra tem a
            // largura do lugar dela na série inteira: aproximada, não engorda.)
            let picked = |k: usize| series_pts[k].1 != Draw::Bar && pending.iter().any(|p| p.at == k);
            let places = |k: usize| if picked(k) { series_pts[k].2.len() } else { data[series_pts[k].0].values.len() };
            let count = (0..series_pts.len()).map(places).max().unwrap_or(1).max(1);
            plot.width / (count as f64 * span) as f32
        }
    };
    let mut xl = small.clone();
    xl.h_align = TextAlign::Center;
    match x_axis {
        XAxis::Category(n) => {
            // Inclinados, cabem mais (a altura do texto conta, não a largura).
            let need = if angle.abs() > 0.5 { 20.0 } else { 50.0 };
            let every = ((need / slot).ceil() as usize).max(1);
            for (i, text) in chart.data_labels.iter().enumerate().take(n) {
                let x = x_px(i as f64);
                if i % every == 0 && x >= plot.x - 1.0 && x <= plot.right() + 1.0 {
                    if angle.abs() > 0.5 {
                        // Gira em volta do ponto embaixo do rótulo; o texto termina nele.
                        let mut tl = small.clone();
                        tl.h_align = TextAlign::Trailing;
                        canvas.save();
                        canvas.translate(x, plot.bottom() + 6.0);
                        canvas.rotate(-angle);
                        canvas.draw_text(text, RectF::new(-(below * 3.0), -9.0, below * 3.0, 18.0), &tl);
                        canvas.restore();
                    } else {
                        canvas.draw_text(text, RectF::new(x - slot.max(50.0) / 2.0, plot.bottom() + 4.0, slot.max(50.0), 18.0), &xl);
                    }
                }
            }
        }
        XAxis::Time(lo, hi) => {
            let (a, b) = (lo + (hi - lo) * w0, lo + (hi - lo) * w1);
            for (t, text) in time_ticks(a, b, (plot.width / 70.0).max(2.0) as usize) {
                let x = x_px(t);
                canvas.draw_line(PointF::new(x.round() + 0.5, plot.bottom()), PointF::new(x.round() + 0.5, plot.bottom() + 4.0), &grid);
                canvas.draw_text(&text, RectF::new(x - 45.0, plot.bottom() + 4.0, 90.0, 18.0), &xl);
            }
        }
        XAxis::Value(lo, hi) => {
            let (a, b) = (lo + (hi - lo) * w0, lo + (hi - lo) * w1);
            let (min, max, step) = nice_scale(a, b);
            let mut t = min;
            while t <= max + step * 0.01 {
                let x = x_px(t);
                if x >= plot.x - 1.0 && x <= plot.right() + 1.0 {
                    canvas.draw_text(&short(t), RectF::new(x - 30.0, plot.bottom() + 4.0, 60.0, 18.0), &xl);
                }
                t += step;
            }
        }
    }

    canvas.save();
    canvas.clip_rect(plot.inflate(1.0));
    let theme = ctx.theme;
    let hovered = chart.hovered.get();
    // A coluna destacada: a do mouse ou, sem ele, a do cursor do `sync` e do `highlight_index`.
    let hovered_column = chart.lit_index();
    if let Some(i) = hovered_column {
        let x = match x_axis {
            XAxis::Category(_) => x_px(i as f64),
            _ => series_pts.iter().find_map(|(_, _, p)| p.iter().find(|p| p.index == i)).map_or(-1e9, |p| x_px(p.x)),
        };
        canvas.fill_rect(RectF::new(x - slot / 2.0, plot.y, slot, plot.height), 0.0, &Brush::Solid(theme.color("hover_overlay")));
    }
    // O cursor do `sync`: uma linha no valor do X.
    if let Some(cursor) = chart.sync_cursor(ctx.ui) {
        let at = match x_axis {
            XAxis::Category(_) => chart.index_of_x(&cursor).map(|i| i as f64),
            XAxis::Time(..) => parse_time(&cursor),
            XAxis::Value(..) => cursor.trim().parse::<f64>().ok(),
        };
        if let Some(x) = at.map(|v| x_px(v).round() + 0.5).filter(|x| *x >= plot.x && *x <= plot.right()) {
            let line = Stroke::new(theme.color("text_muted").with_opacity(0.7), 1.0).dashed(vec![3.0, 3.0]);
            canvas.draw_line(PointF::new(x, plot.y), PointF::new(x, plot.bottom()), &line);
        }
    }
    // A faixa sendo selecionada (`select_range`).
    if let Some((a, b)) = chart.selecting() {
        let band = RectF::new(a.min(b), plot.y, (b - a).abs(), plot.height);
        canvas.fill_rect(band, 0.0, &Brush::Solid(theme.color("primary").with_opacity(0.14)));
    }
    let axis_of = |si: usize| if data[si].right_axis { right.as_ref().unwrap_or(&left) } else { &left };
    let pixel = |si: usize, p: &Point| PointF::new(x_px(p.x), y_px(axis_of(si), p.y));
    let base_pixel = |si: usize, p: &Point| PointF::new(x_px(p.x), y_px(axis_of(si), p.base));

    // Áreas primeiro (ficam por baixo de tudo).
    for (si, draw, pts) in &series_pts {
        let s = &data[*si];
        if pts.is_empty() || !matches!(draw, Draw::Line | Draw::Area) {
            continue;
        }
        let fill = match (s.fill, draw) {
            (SeriesFill::None, Draw::Area) => SeriesFill::Origin,
            (f, _) => f,
        };
        if fill == SeriesFill::None {
            continue;
        }
        let axis = axis_of(*si);
        // Um pedaço por trecho sem valores faltando.
        let whole = pts.len();
        for pts in runs(pts) {
            let top: Vec<PointF> = pts.iter().map(|p| pixel(*si, p)).collect();
            let mut path = line_path(&top, chart.stepped, chart.tension);
            let (first, last) = (top[0], top[top.len() - 1]);
            let flat = |y: f32| vec![PointF::new(last.x, y), PointF::new(first.x, y)];
            // A borda de baixo, de trás para a frente.
            let back: Vec<PointF> = match fill {
                // Empilhado: até a série de baixo.
                SeriesFill::Origin if stacked(kind) => pts.iter().rev().map(|p| base_pixel(*si, p)).collect(),
                SeriesFill::Origin => flat(y_px(axis, axis.base())),
                SeriesFill::Start => flat(plot.bottom()),
                SeriesFill::End => flat(plot.y),
                SeriesFill::Series(j) => match series_pts.iter().find(|(sj, _, _)| *sj == j) {
                    // Só a parte da outra debaixo deste trecho (inteira, a outra inteira).
                    Some((sj, _, other)) => {
                        let (from, to) = (pts[0].index, pts[pts.len() - 1].index);
                        other.iter().rev().filter(|p| pts.len() == whole || (from..=to).contains(&p.index)).map(|p| pixel(*sj, p)).collect()
                    }
                    None => continue,
                },
                SeriesFill::None => continue,
            };
            for p in &back {
                path.line_to(p.x, p.y);
            }
            path.close();
            canvas.fill_path(&path, &Brush::Solid(chart.color(ctx, *si).with_opacity(chart.area_opacity.clamp(0.0, 1.0))));
        }
    }

    // Barras: agrupadas no lugar do rótulo (empilhadas, uma por cima da outra).
    let bar_series: Vec<usize> = series_pts.iter().filter(|(_, d, _)| *d == Draw::Bar).map(|(si, _, _)| *si).collect();
    let groups = if stacked(kind) { 1 } else { bar_series.len().max(1) };
    let group_w = slot * 0.72;
    let bar_w = group_w / groups as f32;
    let mut values: Vec<BarValue> = Vec::new();
    for (si, draw, pts) in &series_pts {
        if *draw != Draw::Bar {
            continue;
        }
        let slot_index = if stacked(kind) { 0 } else { bar_series.iter().position(|b| b == si).unwrap_or(0) };
        let color = chart.color(ctx, *si);
        let axis = axis_of(*si);
        for p in pts {
            let x = x_px(p.x) - group_w / 2.0 + bar_w * slot_index as f32;
            let (y0, y1) = (y_px(axis, if stacked(kind) { p.base } else { axis.base() }), y_px(axis, p.y));
            let rect = RectF::from_points(PointF::new(x + 1.0, y1), PointF::new(x + bar_w - 1.0, y0));
            let lit = hovered_column == Some(p.index);
            // Empilhada: sem raio, como a barra deitada, senão o fundo aparece entre os pedaços.
            let radius = if stacked(kind) { 0.0 } else { 3.0_f32.min(bar_w / 3.0) };
            canvas.fill_rect(rect, radius, &Brush::Solid(if lit { color.lerp(Color::WHITE, 0.15) } else { color }));
            if chart.show_values && x + bar_w > plot.x && x < plot.right() {
                let room = if groups == 1 { slot } else { bar_w };
                values.push(BarValue { text: short(p.y - p.base), bar: rect, color, room, up: y1 <= y0, inside: stacked(kind) });
            }
        }
    }
    // Os valores por cima de todas as barras.
    for v in &values {
        v.paint_upright(canvas, ctx, plot);
    }

    // Linhas e os pontos delas.
    for (si, draw, pts) in &series_pts {
        if !matches!(draw, Draw::Line | Draw::Area) || pts.is_empty() {
            continue;
        }
        let s = &data[*si];
        let color = chart.color(ctx, *si);
        let stroke = Stroke::new(color, s.width.unwrap_or(2.5)).dashed(s.dash.clone()).round();
        // Um trecho por vez: a linha para no valor que falta e recomeça no próximo.
        let whole = pts.len();
        for pts in runs(pts) {
            let screen: Vec<PointF> = pts.iter().map(|p| pixel(*si, p)).collect();
            // O valor sozinho entre dois vazios: um ponto, mesmo na série sem marcadores (uma linha
            // de um ponto só não aparece).
            if screen.len() == 1 && whole > 1 && s.point == PointStyle::None {
                let r = (stroke.width / 2.0 + 0.5).max(2.0);
                canvas.fill_ellipse(RectF::new(screen[0].x - r, screen[0].y - r, r * 2.0, r * 2.0), &Brush::Solid(color));
                continue;
            }
            canvas.stroke_path(&line_path(&screen, chart.stepped, chart.tension), &stroke);
            for (p, at) in pts.iter().zip(&screen) {
                let rad = if hovered_column == Some(p.index) { 5.0 } else { 3.5 };
                draw_point(canvas, s.point, *at, rad, color, ctx.style.fill);
            }
        }
    }

    // Dispersão e bolhas (cada ponto tem a sua dica).
    let mut hits = chart.hits.borrow_mut();
    for (si, draw, pts) in &series_pts {
        if !matches!(draw, Draw::Scatter | Draw::Bubble) {
            continue;
        }
        let s = &data[*si];
        let color = chart.color(ctx, *si);
        // Mais pontos que pixels (a dispersão de um milhão): só o de cima de cada célula é
        // desenhado (o último, o que ficaria por cima), com a dica dele, no lugar dele; os de baixo não
        // aparecem de qualquer jeito. Antes, 1 milhão de pontos levava 22 s por quadro.
        // Células de 2 px: o marcador tem 8 px, e a posição anda no máximo 1 px.
        const CELL: f32 = 2.0;
        let (gw, gh) = ((plot.width / CELL).ceil().max(1.0) as usize, (plot.height / CELL).ceil().max(1.0) as usize);
        let top_only = *draw == Draw::Scatter && pts.len() as f64 > REDUCE_ABOVE * plot.width as f64;
        let cell = |at: PointF| -> Option<usize> {
            let (cx, cy) = (((at.x - plot.x) / CELL).floor(), ((at.y - plot.y) / CELL).floor());
            (cx >= 0.0 && cy >= 0.0 && (cx as usize) < gw && (cy as usize) < gh).then(|| cy as usize * gw + cx as usize)
        };
        let mut top: Vec<u32> = Vec::new();
        if top_only {
            top = vec![0; gw * gh];
            for (k, p) in pts.iter().enumerate() {
                if let Some(c) = cell(pixel(*si, p)) {
                    top[c] = k as u32 + 1;
                }
            }
        }
        for (k, p) in pts.iter().enumerate() {
            let at = pixel(*si, p);
            let lit = hovered.is_some_and(|h| !h.is_column() && h.series == *si && h.index == p.index);
            if top_only && !lit && cell(at).is_none_or(|c| top[c] != k as u32 + 1) {
                continue;
            }
            let rad = if *draw == Draw::Bubble { s.radius.get(p.index).copied().unwrap_or(6.0).max(1.0) as f32 } else { 4.0 };
            if *draw == Draw::Bubble {
                let r = RectF::new(at.x - rad, at.y - rad, rad * 2.0, rad * 2.0);
                canvas.fill_ellipse(r, &Brush::Solid(color.with_opacity(if lit { 0.8 } else { 0.55 })));
                canvas.stroke_ellipse(r, &Stroke::new(color, 1.5));
            } else {
                let style = if s.point == PointStyle::None { PointStyle::Circle } else { s.point };
                draw_point(canvas, style, at, if lit { rad + 1.5 } else { rad }, color.with_opacity(0.85), color.with_opacity(0.85));
            }
            hits.push(Hit { shape: Shape::Circle(at, rad), series: *si, index: p.index, at });
        }
    }
    canvas.restore();

    // Uma coluna por rótulo para a dica (todas as séries nele), nos tipos de linha e barra.
    let columns = series_pts.iter().any(|(_, d, _)| matches!(d, Draw::Line | Draw::Bar | Draw::Area));
    if columns {
        let mut seen = std::collections::BTreeMap::new();
        for (si, draw, pts) in &series_pts {
            if !matches!(draw, Draw::Line | Draw::Bar | Draw::Area) {
                continue;
            }
            for p in pts {
                let at = pixel(*si, p);
                let e = seen.entry(p.index).or_insert(at);
                e.y = e.y.min(at.y);
            }
        }
        // Reduzida, a coluna da dica tem pelo menos uns pixels (com milhões de pontos, o lugar
        // de cada um é uma fração de pixel e o mouse não acertaria nenhum).
        let hit_w = if reduced_any { slot.max(3.0) } else { slot };
        // As colunas vão na frente das outras dicas, da última para a primeira, como antes; de
        // uma vez (inserir uma a uma no começo era quadrático: 100 mil pontos levavam 10 s por
        // quadro, medido em 26/11).
        let mut columns: Vec<Hit> = Vec::new();
        for (index, at) in seen {
            let column = RectF::new(at.x - hit_w / 2.0, plot.y, hit_w, plot.height);
            if column.right() >= plot.x && column.x <= plot.right() {
                columns.push(Hit { shape: Shape::Column(column), series: 0, index, at });
            }
        }
        columns.reverse();
        hits.splice(0..0, columns);
    }
}

/// Barras deitadas: os rótulos no eixo vertical, os valores no horizontal.
fn paint_horizontal(chart: &Chart, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, area: RectF, data: &[Series]) {
    let n = chart.points();
    let visible: Vec<usize> = (0..data.len()).filter(|i| !data[*i].hidden).collect();
    if n == 0 || visible.is_empty() {
        return;
    }
    // Muito mais linhas do que pixels: só as que aparecem em cada linha de pixel.
    let picks = Chart::too_many(n, area.height).then(|| chart.row_picks(data, &visible, n, area.height));
    let (mut lo, mut hi, min_pos) = picks.as_ref().map_or_else(|| super::pixels::extent(visible.iter().flat_map(|&si| &data[si].values)), |p| p.extent);
    // Empilhadas (`stacked`): a escala vai até a soma de cada linha.
    if chart.stacked && picks.is_none() {
        for i in 0..n {
            let (neg, pos) = visible.iter().filter_map(|&si| data[si].value(i)).fold((0.0, 0.0), |(a, b), v| if v < 0.0 { (a + v, b) } else { (a, b + v) });
            lo = lo.min(neg);
            hi = hi.max(pos);
        }
    }
    let (lo, hi) = if lo > hi { (0.0, 1.0) } else if chart.log_scale { (min_pos, hi) } else { (lo.min(0.0), hi.max(0.0)) };
    let axis = Axis::new(lo, hi, chart.log_scale, chart.reverse, (!chart.auto_scale).then_some((chart.y_min, chart.y_max)));
    let small = small_text(ctx);
    let every = if picks.is_some() { ((16.0 * n as f32 / area.height.max(1.0)).ceil() as usize).max(1) } else { 1 };
    let label_w = chart.data_labels.iter().step_by(every).map(|l| canvas.measure_text(l, &small).width).fold(0.0, f32::max).min(area.width * 0.35) + 10.0;
    let plot = RectF::new(area.x + label_w, area.y + 4.0, (area.width - label_w - 12.0).max(10.0), (area.height - 26.0).max(10.0));
    chart.plot.set(plot);
    let x_px = |v: f64| plot.x + axis.frac(v) as f32 * plot.width;
    let grid = Stroke::new(super::grid_color(ctx).with_opacity(0.8), 1.0);
    let mut xl = small.clone();
    xl.h_align = TextAlign::Center;
    for t in axis.ticks() {
        let x = x_px(t).round() + 0.5;
        canvas.draw_line(PointF::new(x, plot.y), PointF::new(x, plot.bottom()), &grid);
        canvas.draw_text(&short(t), RectF::new(x - 30.0, plot.bottom() + 4.0, 60.0, 18.0), &xl);
    }
    let row = plot.height / n as f32;
    let mut yl = small.clone();
    yl.h_align = TextAlign::Trailing;
    let hovered = chart.hovered.get().filter(Hit::is_column).map(|h| h.index);
    let group = row * 0.72;
    let bar_h = group / visible.len() as f32;
    let mut values: Vec<BarValue> = Vec::new();
    let mut hits = chart.hits.borrow_mut();
    if picks.is_some() {
        for (i, text) in chart.data_labels.iter().enumerate().take(n).step_by(every) {
            canvas.draw_text(text, RectF::new(area.x, plot.y + row * (i as f32 + 0.5) - 8.0, label_w - 6.0, 16.0), &yl);
        }
    }
    // Reduzidas, a linha da dica tem uns pixels (a de um valor é uma fração de pixel).
    let hit_h = if picks.is_some() { row.max(3.0) } else { row };
    let shown: Box<dyn Iterator<Item = usize>> = match &picks {
        Some(p) => Box::new(p.rows[0].iter().copied()),
        None => Box::new(0..n),
    };
    for i in shown {
        let y = plot.y + row * i as f32;
        if let Some(text) = chart.data_labels.get(i).filter(|_| picks.is_none()) {
            canvas.draw_text(text, RectF::new(area.x, y, label_w - 6.0, row), &yl);
        }
        if hovered == Some(i) {
            canvas.fill_rect(RectF::new(plot.x, y, plot.width, hit_h), 0.0, &Brush::Solid(ctx.theme.color("hover_overlay")));
        }
        let mut tip = PointF::new(plot.x, y + row / 2.0);
        let (mut pos, mut neg) = (axis.base(), axis.base());
        let mut any = false;
        for (k, &si) in visible.iter().enumerate() {
            let Some(v) = data[si].value(i) else { continue };
            any = true;
            let (top, height, from, to) = if chart.stacked {
                // Uma barra só por linha, cada série continuando a anterior.
                let from = if v < 0.0 { neg } else { pos };
                let to = from + v;
                if v < 0.0 { neg = to } else { pos = to }
                (y + (row - group) / 2.0, group, from, to)
            } else {
                (y + (row - group) / 2.0 + bar_h * k as f32, bar_h, axis.base(), v)
            };
            let (x0, x1) = (x_px(from), x_px(to));
            let rect = RectF::from_points(PointF::new(x0, top + 1.0), PointF::new(x1, top + height - 1.0));
            canvas.fill_rect(rect, if chart.stacked { 0.0 } else { 3.0_f32.min(height / 3.0) }, &Brush::Solid(chart.color(ctx, si)));
            if chart.show_values {
                values.push(BarValue { text: short(v), bar: rect, color: chart.color(ctx, si), room: height, up: x1 >= x0, inside: chart.stacked });
            }
            tip.x = tip.x.max(x1.max(x0));
        }
        // Sem valor em nenhuma série, a linha não tem dica.
        if any {
            hits.push(Hit { shape: Shape::Column(RectF::new(plot.x, y, plot.width, hit_h)), series: 0, index: i, at: tip });
        }
    }
    for v in &values {
        v.paint_lying(canvas, ctx, plot);
    }
}

/// O valor escrito numa barra (`show_values`).
struct BarValue {
    text: String,
    bar: RectF,
    color: Color,
    /// O espaço para o texto no sentido da largura da barra.
    room: f32,
    /// A barra cresce para cima (ou, deitada, para a direita).
    up: bool,
    /// Sempre dentro da barra (as empilhadas: depois da ponta vem a de cima).
    inside: bool,
}

impl BarValue {
    const GAP: f32 = 3.0;

    /// O estilo do texto: fora, o do gráfico; dentro, claro ou escuro pela cor da barra.
    fn style(&self, ctx: &PaintCtx<'_>, inside: bool) -> aylis_core::TextStyle {
        let mut style = small_text(ctx);
        style.color = if !inside {
            ctx.text_style().color
        } else if 0.299 * self.color.r as f32 + 0.587 * self.color.g as f32 + 0.114 * self.color.b as f32 > 150.0 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        style.h_align = TextAlign::Center;
        style
    }

    /// Na barra em pé.
    fn paint_upright(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, plot: RectF) {
        let size = canvas.measure_text(&self.text, &self.style(ctx, false));
        let need = size.height + Self::GAP;
        let outside = !self.inside && if self.up { self.bar.y - need >= plot.y - 4.0 } else { self.bar.bottom() + need <= plot.bottom() };
        let width = if outside { self.room } else { self.bar.width };
        if size.width > width || (!outside && self.bar.height < need) {
            return;
        }
        let y = match (outside, self.up) {
            (true, true) => self.bar.y - need,
            (true, false) => self.bar.bottom() + Self::GAP,
            _ if self.inside => self.bar.center().y - size.height / 2.0,
            (false, true) => self.bar.y + Self::GAP,
            (false, false) => self.bar.bottom() - need,
        };
        let half = size.width / 2.0 + 2.0;
        canvas.draw_text(&self.text, RectF::new(self.bar.center().x - half, y, half * 2.0, size.height), &self.style(ctx, !outside));
    }

    /// Na barra deitada.
    fn paint_lying(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, plot: RectF) {
        let size = canvas.measure_text(&self.text, &self.style(ctx, false));
        let need = size.width + 2.0 * Self::GAP;
        // (À direita do desenho sobram 12 pontos antes da borda.)
        let outside = !self.inside && if self.up { self.bar.right() + need <= plot.right() + 10.0 } else { self.bar.x - need >= plot.x };
        // O texto pode passar um pouco da altura da linha: só o vão dele.
        if size.height * 0.8 > self.room || (!outside && self.bar.width < need) {
            return;
        }
        let x = match (outside, self.up) {
            (true, true) => self.bar.right(),
            (true, false) => self.bar.x - need,
            _ if self.inside => self.bar.center().x - need / 2.0,
            (false, true) => self.bar.right() - need,
            (false, false) => self.bar.x,
        };
        canvas.draw_text(&self.text, RectF::new(x, self.bar.center().y - size.height / 2.0, need, size.height), &self.style(ctx, !outside));
    }
}

/// A linha pelos pontos: reta, em degraus ou suavizada (monotônica, `tension` de 0 a 1).
fn line_path(points: &[PointF], stepped: bool, tension: f32) -> Path {
    let mut path = Path::new();
    let Some(first) = points.first() else { return path };
    path.move_to(first.x, first.y);
    if stepped {
        for w in points.windows(2) {
            path.line_to(w[1].x, w[0].y).line_to(w[1].x, w[1].y);
        }
        return path;
    }
    if tension <= 0.0 || points.len() < 3 {
        for p in &points[1..] {
            path.line_to(p.x, p.y);
        }
        return path;
    }
    // Fritsch-Carlson: inclinações que não criam picos entre os pontos.
    let n = points.len();
    let d: Vec<f32> = points.windows(2).map(|w| if (w[1].x - w[0].x).abs() < 1e-6 { 0.0 } else { (w[1].y - w[0].y) / (w[1].x - w[0].x) }).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[i] = t * a * d[i];
            m[i + 1] = t * b * d[i];
        }
    }
    // O tamanho das alças cresce com a tensão (0,4 = a curva do Chart.js).
    let k = (tension / 0.4).clamp(0.0, 1.5);
    for i in 0..n - 1 {
        let (p0, p1) = (points[i], points[i + 1]);
        let dx = (p1.x - p0.x) / 3.0 * k;
        path.cubic_to(p0.x + dx, p0.y + m[i] * dx, p1.x - dx, p1.y - m[i + 1] * dx, p1.x, p1.y);
    }
    path
}

/// Um ponto no desenho `style`, de raio `r`: borda na cor da série, miolo em `inside`.
pub(super) fn draw_point(canvas: &mut dyn Canvas, style: PointStyle, at: PointF, r: f32, color: Color, inside: Color) {
    let stroke = Stroke::new(color, 2.0);
    match style {
        PointStyle::None => {}
        PointStyle::Circle => {
            let dot = RectF::new(at.x - r, at.y - r, r * 2.0, r * 2.0);
            canvas.fill_ellipse(dot, &Brush::Solid(inside));
            canvas.stroke_ellipse(dot, &stroke);
        }
        PointStyle::Square => {
            let dot = RectF::new(at.x - r, at.y - r, r * 2.0, r * 2.0);
            canvas.fill_rect(dot, 0.0, &Brush::Solid(inside));
            canvas.stroke_rect(dot, 0.0, &stroke);
        }
        PointStyle::Triangle | PointStyle::Diamond => {
            let pts: Vec<PointF> = if style == PointStyle::Triangle {
                vec![PointF::new(at.x, at.y - r * 1.2), PointF::new(at.x + r * 1.1, at.y + r * 0.8), PointF::new(at.x - r * 1.1, at.y + r * 0.8)]
            } else {
                vec![PointF::new(at.x, at.y - r * 1.3), PointF::new(at.x + r * 1.3, at.y), PointF::new(at.x, at.y + r * 1.3), PointF::new(at.x - r * 1.3, at.y)]
            };
            let mut p = Path::new();
            p.polygon(&pts, true);
            canvas.fill_path(&p, &Brush::Solid(inside));
            canvas.stroke_path(&p, &stroke);
        }
        PointStyle::Cross => {
            canvas.draw_line(PointF::new(at.x - r, at.y - r), PointF::new(at.x + r, at.y + r), &stroke);
            canvas.draw_line(PointF::new(at.x - r, at.y + r), PointF::new(at.x + r, at.y - r), &stroke);
        }
    }
}

// ---------------------------------------------------------------------------
// Datas do eixo de tempo (dias desde 1970-01-01, com a fração do dia).

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `2026-10-27`, `2026-10-27 14:30[:05]` (ou com `T`), `2026-10` e `27/10/2026`, em dias.
pub fn parse_time(text: &str) -> Option<f64> {
    let text = text.trim();
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((d, t)) => (d, Some(t)),
        None => (text, None),
    };
    let nums = |s: &str, sep: char| s.split(sep).map(|p| p.trim().parse::<i64>().ok()).collect::<Option<Vec<i64>>>();
    let (y, m, d) = if date.contains('/') {
        match nums(date, '/')?.as_slice() {
            [d, m, y] => (*y, *m, *d),
            _ => return None,
        }
    } else {
        match nums(date, '-')?.as_slice() {
            [y, m, d] => (*y, *m, *d),
            [y, m] => (*y, *m, 1),
            _ => return None,
        }
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut days = days_from_civil(y, m as u32, d as u32) as f64;
    if let Some(t) = time {
        let parts = nums(t.trim_end_matches('Z'), ':')?;
        let (h, mi, s) = (parts.first().copied().unwrap_or(0), parts.get(1).copied().unwrap_or(0), parts.get(2).copied().unwrap_or(0));
        days += (h * 3600 + mi * 60 + s) as f64 / 86400.0;
    }
    Some(days)
}

/// Dias desde 1970 como o texto que o `parse_time` lê: `2026-11-23`, ou com a hora
/// (`2026-11-23 14:30`, com os segundos quando há).
pub(crate) fn format_days(days: f64) -> String {
    let whole = days.floor();
    let (y, m, d) = civil_from_days(whole as i64);
    let seconds = ((days - whole) * 86400.0).round() as i64;
    match seconds {
        0 => format!("{y:04}-{m:02}-{d:02}"),
        s if s % 60 == 0 => format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s / 60 % 60),
        s => format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
    }
}

/// As marcas do eixo de tempo entre `lo` e `hi` (dias), no máximo `max` delas: horas, dias,
/// semanas, meses ou anos, com o texto de cada uma.
fn time_ticks(lo: f64, hi: f64, max: usize) -> Vec<(f64, String)> {
    let span = (hi - lo).max(1e-9);
    let max = max.max(2) as f64;
    let date = |t: f64| civil_from_days(t.floor() as i64);
    // Minutos (só num trecho curto, em que as horas dariam uma ou duas marcas), horas e dias.
    let minutes = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0].map(|m| m / 1440.0);
    let minutes = if span < 3.0 / 24.0 { &minutes[..] } else { &[] };
    for step in minutes.iter().copied().chain([1.0 / 24.0, 2.0 / 24.0, 3.0 / 24.0, 6.0 / 24.0, 12.0 / 24.0, 1.0, 2.0, 7.0, 14.0]) {
        if span / step <= max {
            let mut out = Vec::new();
            let mut t = (lo / step).ceil() * step;
            while t <= hi + 1e-9 {
                let (y, m, d) = date(t);
                let text = if step < 1.0 {
                    let minutes = ((t - t.floor()) * 1440.0).round() as i64;
                    if span > 1.0 { format!("{d:02}/{m:02} {:02}:{:02}", minutes / 60, minutes % 60) } else { format!("{:02}:{:02}", minutes / 60, minutes % 60) }
                } else if span > 366.0 {
                    format!("{d:02}/{m:02}/{y}")
                } else {
                    format!("{d:02}/{m:02}")
                };
                out.push((t, text));
                t += step;
            }
            return out;
        }
    }
    // Meses e anos: do primeiro dia do mês.
    let (y0, m0, _) = date(lo);
    for months in [1i64, 2, 3, 6, 12, 24, 60, 120, 240, 600] {
        if span / (months as f64 * 30.44) <= max {
            let mut out = Vec::new();
            let mut index = y0 * 12 + (m0 as i64 - 1);
            index = (index + months - 1) / months * months;
            loop {
                let (y, m) = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
                let t = days_from_civil(y, m, 1) as f64;
                if t > hi + 1e-9 {
                    break;
                }
                if t >= lo - 1e-9 {
                    out.push((t, if months >= 12 { y.to_string() } else { format!("{m:02}/{y}") }));
                }
                index += months;
            }
            return out;
        }
    }
    Vec::new()
}

/// A linha com o X fora de ordem reduzida pelos trechos seguidos (08/12): a imagem igual à do
/// ponto por ponto. Aqui, e não em `tests/`, porque o ponto por ponto é ligado só nesta thread
/// ([`POINT_BY_POINT`](tests::POINT_BY_POINT)), sem mexer nas variáveis de ambiente dos outros
/// testes que rodam ao mesmo tempo.
#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use aylis_core::pages::{Op, RecordingCanvas};
    use aylis_core::{Color, ComponentId, Ui};

    use crate::{Chart, ChartKind, PointStyle, Series, SeriesKind};

    thread_local! {
        /// `Some(true)`: a linha com o X fora de ordem ponto por ponto nesta thread; `Some(false)`:
        /// reduzida; `None`: o que diz o `AYLIS_CHART_LOOP_POINTS`.
        pub(super) static POINT_BY_POINT: Cell<Option<bool>> = const { Cell::new(None) };
    }

    const W: f32 = 1200.0;
    const H: f32 = 400.0;

    /// Uma curva de Lissajous (3:4) com `n` pontos: o X vai e volta 3 vezes, os laços se cruzam.
    fn lissajous(n: usize) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::TAU;
                ((3.0 * t).sin(), (4.0 * t + 0.5).sin())
            })
            .collect()
    }

    /// O misto com a curva como linha (sem marcadores) e dois pontos de dispersão (o eixo X de
    /// números), pintado com a redução ligada ou não.
    fn loop_chart(n: usize, point_by_point: bool) -> (Ui, ComponentId) {
        POINT_BY_POINT.with(|c| c.set(Some(point_by_point)));
        let mut ui = Ui::new();
        let c = ui.add_root(Chart::new(ChartKind::Mixed));
        ui.control_mut(c).unwrap().set_rect(0.0, 0.0, W, H);
        ui.set_prop(c, "animate", false).unwrap();
        ui.set_prop(c, "legend", false).unwrap();
        let mut line = Series::points("laco", &lissajous(n)).with_kind(SeriesKind::Line);
        line.point = PointStyle::None;
        let dots = Series::points("amostras", &[(-1.0, -1.0), (1.0, 1.0)]).with_kind(SeriesKind::Scatter);
        ui.get_mut::<Chart>(c).unwrap().set_data(Vec::new(), vec![line, dots]);
        ui.layout();
        (ui, c)
    }

    /// Os pontos dos caminhos desenhados (só a linha desenha caminho neste gráfico).
    fn path_points(ui: &mut Ui, c: ComponentId) -> usize {
        let mut canvas = RecordingCanvas::new(None);
        ui.paint(c, &mut canvas);
        canvas.ops.iter().map(|op| if let Op::StrokePath { contours, .. } = op { contours.iter().map(|(p, _)| p.len()).sum() } else { 0 }).sum()
    }

    fn render(ui: &mut Ui, c: ComponentId, renderer: &aylis_skia::SkiaRenderer) -> Vec<u32> {
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        let (w, h) = (W as u32, H as u32);
        let mut pixels = vec![0u32; (w * h) as usize];
        assert!(renderer.render_area_to_pixels(&mut pixels, w, h, 1.0, Color::WHITE, None, |canvas| ui.paint_region(c, canvas, None)));
        pixels
    }

    /// A maior diferença entre os canais de dois pixels (0xAARRGGBB).
    fn channel_diff(a: u32, b: u32) -> u32 {
        (0..4).map(|k| ((a >> (k * 8)) & 0xff).abs_diff((b >> (k * 8)) & 0xff)).max().unwrap_or(0)
    }

    /// 1 milhão de pontos em laço: reduzida, a imagem é a do ponto por ponto (a diferença fica
    /// no antisserrilhado de um ou outro pixel na volta do X, que cabe numa coluna) e os pontos
    /// do caminho seguem o caminho na tela, não a série.
    #[test]
    fn a_huge_loop_is_reduced_in_data_order_with_the_same_image() {
        const N: usize = 1_000_000;
        let renderer = aylis_skia::SkiaRenderer::new();
        let (mut slow, c1) = loop_chart(N, true);
        let reference = render(&mut slow, c1, &renderer);
        let all = path_points(&mut slow, c1);
        assert!(all >= N, "ponto por ponto, o caminho tem a série inteira: {all}");
        let (mut fast, c2) = loop_chart(N, false);
        let reduced = render(&mut fast, c2, &renderer);
        let points = path_points(&mut fast, c2);
        POINT_BY_POINT.with(|c| c.set(None));
        // O X percorre a largura 6 vezes (3 idas e 3 voltas), e o eixo é mais largo que a
        // curva: no máximo 6 trocas de coluna por coluna da área, 4 pontos por trecho.
        let limit = 4 * (6 * W as usize + 2);
        assert!(points <= limit, "pontos no caminho reduzido: {points} (limite {limit})");
        assert!(points > 1000, "a curva foi desenhada: {points}");
        let white = Color::WHITE;
        let background = 0xff00_0000 | (u32::from(white.r) << 16) | (u32::from(white.g) << 8) | u32::from(white.b);
        let line = reference.iter().filter(|p| channel_diff(**p, background) > 80).count();
        let differ = reference.iter().zip(&reduced).filter(|(a, b)| channel_diff(**a, **b) > 80).count();
        assert!(line > 5000, "pixels da curva na referência: {line}");
        assert!(differ * 50 <= line, "pixels diferentes: {differ} de {line} da curva");
    }

    /// O número de pontos desenhados não cresce com a série (200 mil e 1 milhão no mesmo laço).
    #[test]
    fn the_reduced_loop_does_not_grow_with_the_series() {
        let (mut a, c1) = loop_chart(200_000, false);
        let (mut b, c2) = loop_chart(1_000_000, false);
        let (pa, pb) = (path_points(&mut a, c1), path_points(&mut b, c2));
        POINT_BY_POINT.with(|c| c.set(None));
        assert!(pa > 1000 && pb <= pa + pa / 5 + 64, "pontos no caminho: {pa} com 200 mil, {pb} com 1 milhão");
    }

    /// Os trechos seguidos na mesma coluna viram o primeiro, o do menor, o do maior e o último,
    /// na ordem; a volta para uma coluna já vista começa outro trecho; sem X, o ponto fica
    /// sozinho.
    #[test]
    fn runs_keep_the_extremes_in_data_order() {
        let values = [5.0, 1.0, 9.0, 4.0, 3.0, 7.0, 2.0, 8.0, 6.0];
        let columns = [Some(0), Some(0), Some(0), Some(0), Some(1), Some(0), None, Some(0), Some(0)];
        let picked = super::reduce_runs(|i| values[i], values.len(), |i| columns[i]);
        assert_eq!(picked, [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|i| (i, false)));
        let values = [5.0, 1.0, 9.0, 4.0, 3.0, 2.0];
        let picked = super::reduce_runs(|i| values[i], values.len(), |_| Some(3));
        assert_eq!(picked, [0, 1, 2, 5].map(|i| (i, false)));
        // O que falta não é escolhido, e só conta como buraco entre dois trechos.
        let values = [5.0, f64::NAN, 9.0, f64::NAN, 3.0, 2.0];
        let picked = super::reduce_runs(|i| values[i], values.len(), |i| Some(i as i64 / 4));
        assert_eq!(picked, [(0, false), (2, false), (4, true), (5, false)]);
        let picked = super::reduce(|i| values[i], 0, 5, 2, |i| i / 4);
        assert_eq!(picked, [(0, false), (2, false), (4, true), (5, false)]);
        assert!(super::reduce(|_| f64::NAN, 0, 5, 2, |i| i / 4).is_empty());
    }

    /// O X em ordem, fora de ordem e sem nenhum finito.
    #[test]
    fn x_span_tells_the_order() {
        assert_eq!(super::x_span(&[0.0, 1.0, 1.0, 3.0], 4), Some(((0.0, 3.0), true)));
        assert_eq!(super::x_span(&[0.0, 2.0, 1.0, 3.0], 4), Some(((0.0, 3.0), false)));
        assert_eq!(super::x_span(&[0.0, f64::NAN, 3.0], 3), Some(((0.0, 3.0), false)));
        assert_eq!(super::x_span(&[f64::NAN], 1), None);
        assert_eq!(super::x_span(&[], 3), Some(((0.0, 2.0), true)));
    }
}
