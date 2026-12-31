//! O que os gráficos sem o eixo X de linhas desenham quando há muito mais valores do que pixels:
//! o sparkline, o mapa de calor, a pizza e as barras deitadas escolhem por pixel o que aparece, e o
//! custo do quadro segue o tamanho do gráfico, não o dos dados. A escolha fica guardada por versão
//! dos dados.

use std::rc::Rc;

use super::{Chart, Series, cartesian};

/// Acima de quantos valores por pixel o desenho é reduzido (abaixo, nada muda).
const REDUCE_ABOVE: f32 = 4.0;

/// De que a escolha depende: a versão dos dados, quantos pixels e o que está escondido.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    version: u64,
    cells: usize,
    hidden: u64,
}

/// O menor e o maior valor e o menor positivo.
pub(super) type Extent = (f64, f64, f64);

pub(super) fn extent<'a>(values: impl Iterator<Item = &'a f64>) -> Extent {
    values.filter(|v| v.is_finite()).fold((f64::MAX, f64::MIN, f64::MAX), |(lo, hi, pos), &v| (lo.min(v), hi.max(v), if v > 0.0 { pos.min(v) } else { pos }))
}

/// Os índices escolhidos de cada série (ou linha), em ordem, e os extremos de tudo.
#[derive(Default)]
pub(super) struct Picks {
    pub rows: Vec<Vec<usize>>,
    pub extent: Extent,
}

/// Uma fatia da pizza, ou as vizinhas que juntas não passam de um pixel de arco: o índice e o valor
/// da maior, a soma e quantas são.
#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub index: usize,
    pub value: f64,
    pub sum: f64,
    pub count: usize,
}

/// As fatias, a soma e o maior valor.
#[derive(Default)]
pub(super) struct Slices {
    pub list: Vec<Slice>,
    pub total: f64,
    pub max: f64,
    pub count: usize,
}

/// A última escolha de cada desenho.
#[derive(Default)]
pub(super) struct PixelCache {
    picks: Option<(Key, Rc<Picks>)>,
    slices: Option<(Key, Rc<Slices>)>,
}

fn hash(value: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

impl Chart {
    /// `values` numa largura de `pixels`: são demais?
    pub(super) fn too_many(values: usize, pixels: f32) -> bool {
        values as f32 > REDUCE_ABOVE * pixels.max(1.0)
    }

    fn picks(&self, cells: usize, hidden: u64, build: impl FnOnce() -> Picks) -> Rc<Picks> {
        // Na animação os valores mudam a cada quadro: nada a guardar.
        if self.animating() {
            return Rc::new(build());
        }
        let key = Key { version: self.data_version, cells, hidden };
        let mut cache = self.pixels.borrow_mut();
        match &cache.picks {
            Some((k, p)) if *k == key => p.clone(),
            _ => {
                let picks = Rc::new(build());
                cache.picks = Some((key, picks.clone()));
                picks
            }
        }
    }

    /// O sparkline: em cada coluna de pixel, o primeiro, o menor, o maior e o último valor.
    pub(super) fn sparkline_picks(&self, values: &[f64], width: f32) -> Rc<Picks> {
        let columns = (width.ceil() as usize).max(1);
        self.picks(columns, 0, || {
            let n = values.len();
            let picked = cartesian::reduce(|i| values[i], 0, n - 1, columns, |i| i * columns / n);
            Picks { rows: vec![picked.into_iter().map(|(i, _)| i).collect()], extent: extent(values.iter()) }
        })
    }

    /// O mapa de calor com mais colunas do que pixels: em cada coluna de pixel fica a célula mais
    /// quente (o pico não some).
    pub(super) fn heatmap_picks(&self, data: &[Series], cols: usize, columns: usize) -> Rc<Picks> {
        self.picks(columns, 1, || {
            let row = |s: &Series| {
                let mut best: Vec<Option<usize>> = vec![None; columns];
                for (i, v) in s.values.iter().enumerate().filter(|(_, v)| v.is_finite()) {
                    let cell = &mut best[i * columns / cols];
                    if cell.is_none_or(|b| s.values[b] < *v) {
                        *cell = Some(i);
                    }
                }
                best.into_iter().flatten().collect()
            };
            Picks { rows: data.iter().map(row).collect(), extent: extent(data.iter().flat_map(|s| &s.values)) }
        })
    }

    /// As barras deitadas com mais linhas do que pixels: em cada linha de pixel, a que vai mais longe
    /// para cada lado. Os extremos são os das séries visíveis (das somas, com o `stacked`).
    pub(super) fn row_picks(&self, data: &[Series], visible: &[usize], n: usize, height: f32) -> Rc<Picks> {
        let lines = (height.ceil() as usize).max(1);
        self.picks(lines, hash((visible, self.stacked)), || {
            let mut all = extent(visible.iter().flat_map(|&si| &data[si].values));
            let mut rows = Vec::with_capacity(lines * 2);
            // (a linha de pixel, o índice e o quanto vai para a esquerda, o índice e o quanto vai
            // para a direita).
            let mut line = (0, (0, f64::MAX), (0, f64::MIN));
            let mut flush = |low: (usize, f64), high: (usize, f64)| {
                if high.1 > f64::MIN {
                    let (a, b) = (low.0.min(high.0), low.0.max(high.0));
                    rows.push(a);
                    if b != a {
                        rows.push(b);
                    }
                }
            };
            for i in 0..n {
                let values = visible.iter().filter_map(|&si| data[si].value(i));
                let reach = if self.stacked {
                    let (neg, pos) = values.fold((0.0, 0.0), |(a, b), v| if v < 0.0 { (a + v, b) } else { (a, b + v) });
                    (all.0, all.1) = (all.0.min(neg), all.1.max(pos));
                    Some((neg, pos))
                } else {
                    values.fold(None, |r: Option<(f64, f64)>, v| Some(r.map_or((v, v), |(a, b)| (a.min(v), b.max(v)))))
                };
                let at = i * lines / n;
                if at != line.0 {
                    flush(line.1, line.2);
                    line = (at, (0, f64::MAX), (0, f64::MIN));
                }
                if let Some((low, high)) = reach {
                    if low < line.1.1 {
                        line.1 = (i, low);
                    }
                    if high > line.2.1 {
                        line.2 = (i, high);
                    }
                }
            }
            flush(line.1, line.2);
            Picks { rows: vec![rows], extent: all }
        })
    }

    /// As fatias à vista (positivas e não escondidas pela legenda). Com muito mais fatias do que
    /// pixels na volta, as vizinhas que cabem num pixel viram uma só.
    pub(super) fn slices(&self, values: &[f64], radius: f32, equal: bool) -> Rc<Slices> {
        let around = (std::f32::consts::TAU * radius).ceil().max(1.0);
        let build = || {
            let visible = || values.iter().copied().enumerate().filter(|(i, v)| *v > 0.0 && v.is_finite() && !self.label_hidden(*i));
            let (mut total, mut max, mut count) = (0.0, 0.0f64, 0);
            for (_, v) in visible() {
                total += v;
                max = max.max(v);
                count += 1;
            }
            let mut out = Slices { list: Vec::new(), total, max, count };
            // Quanto (do valor ou, nas fatias iguais, da contagem) dá um pixel de arco.
            let pixel = if Self::too_many(count, around) { (if equal { count as f64 } else { total }) / f64::from(around) } else { 0.0 };
            let part = |s: &Slice| if equal { s.count as f64 } else { s.sum };
            for (index, value) in visible() {
                let one = Slice { index, value, sum: value, count: 1 };
                match out.list.last_mut().filter(|last| part(last) < pixel && part(&one) < pixel) {
                    Some(last) => {
                        if value > last.value {
                            (last.index, last.value) = (index, value);
                        }
                        last.sum += value;
                        last.count += 1;
                    }
                    None => out.list.push(one),
                }
            }
            Rc::new(out)
        };
        if self.animating() || !Self::too_many(values.len(), around) {
            return build();
        }
        let key = Key { version: self.data_version, cells: around as usize, hidden: hash((&self.hidden_labels, equal)) };
        let mut cache = self.pixels.borrow_mut();
        match &cache.slices {
            Some((k, s)) if *k == key => s.clone(),
            _ => {
                let slices = build();
                cache.slices = Some((key, slices.clone()));
                slices
            }
        }
    }
}
