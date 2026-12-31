//! O quadro YUV dos decodificadores em BGRA, no processador: 4:2:0, 4:2:2 e 4:4:4, com a cor em
//! planos separados ou intercalada, de 8 a 16 bits.
#![cfg_attr(not(any(windows, target_os = "android", target_vendor = "apple", feature = "ffmpeg")), allow(dead_code))]

/// De onde vêm as cores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Matrix {
    Bt601,
    #[default]
    Bt709,
    Bt2020,
}

impl Matrix {
    /// Sem a informação no vídeo, o que os players fazem: BT.709 de 720 linhas para cima.
    pub(crate) fn guess(height: usize) -> Self {
        if height >= 720 { Self::Bt709 } else { Self::Bt601 }
    }

    /// O peso do vermelho e o do azul no brilho.
    fn weights(self) -> (f64, f64) {
        match self {
            Self::Bt601 => (0.299, 0.114),
            Self::Bt709 => (0.2126, 0.0722),
            Self::Bt2020 => (0.2627, 0.0593),
        }
    }

    /// Os números da conta do YUV para o RGB, na escala de 0 a 255.
    pub(crate) fn scales(self, full: bool) -> Scales {
        let (kr, kb) = self.weights();
        let kg = 1.0 - kr - kb;
        let (black, y, c) = if full { (0.0, 1.0, 1.0) } else { (16.0, 255.0 / 219.0, 255.0 / 224.0) };
        Scales { black, y, c, rv: 2.0 * (1.0 - kr), gu: -2.0 * kb * (1.0 - kb) / kg, gv: -2.0 * kr * (1.0 - kr) / kg, bu: 2.0 * (1.0 - kb) }
    }
}

/// [`Matrix::scales`]: o preto e a escala do brilho, a da cor, e quanto o U e o V pesam em cada canal.
pub(crate) struct Scales {
    pub black: f64,
    pub y: f64,
    pub c: f64,
    pub rv: f64,
    pub gu: f64,
    pub gv: f64,
    pub bu: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Plane<'a> {
    pub data: &'a [u8],
    /// Bytes de uma linha à outra.
    pub stride: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Yuv<'a> {
    pub width: usize,
    pub height: usize,
    pub y: Plane<'a>,
    pub u: Plane<'a>,
    pub v: Plane<'a>,
    /// Amostras de um U ao próximo (2: intercalado com o V).
    pub step: usize,
    /// Quantas vezes a cor é menor, em potências de 2: (1, 1) no 4:2:0.
    pub shift: (u32, u32),
    /// `None`: 8 bits. Senão, amostras de 16 bits (o byte menor primeiro) e quantos bits descem
    /// para chegar a 8 (P010: 8; 10 bits embaixo: 2).
    pub wide: Option<u32>,
    pub matrix: Matrix,
    /// O brilho vai de 0 a 255 (senão, de 16 a 235).
    pub full: bool,
}

/// Em quantas threads converter: uma a cada 300 mil pixels (o vídeo pequeno, e a parede de câmeras,
/// numa só), até 8.
fn threads(pixels: usize) -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    (pixels / 300_000).clamp(1, 8).min(cores)
}

impl Yuv<'_> {
    /// Os pixels em BGRA, em `out` (`width * height * 4` bytes). `None`: os planos não têm o
    /// tamanho que dizem.
    pub(crate) fn to_bgra(&self, out: &mut [u8]) -> Option<()> {
        let bytes = if self.wide.is_some() { 2 } else { 1 };
        let (cw, ch) = ((self.width + (1 << self.shift.0) - 1) >> self.shift.0, (self.height + (1 << self.shift.1) - 1) >> self.shift.1);
        let fits = |p: &Plane<'_>, samples: usize, rows: usize| samples > 0 && rows > 0 && p.data.len() >= p.stride * (rows - 1) + samples * bytes;
        let chroma = (cw.max(1) - 1) * self.step + 1;
        if !fits(&self.y, self.width, self.height) || !fits(&self.u, chroma, ch) || !fits(&self.v, chroma, ch) || out.len() < self.width * self.height * 4 {
            return None;
        }
        // As contas de cada valor possível, em 16.16.
        let m = self.matrix.scales(self.full);
        let table = |f: &dyn Fn(f64) -> f64| -> [i32; 256] { std::array::from_fn(|i| (f(i as f64) * 65_536.0).round() as i32) };
        let luma = table(&|v| (v - m.black) * m.y + 0.5);
        let c = |v: f64| (v - 128.0) * m.c;
        let rv = table(&|v| c(v) * m.rv);
        let gu = table(&|v| c(v) * m.gu);
        let gv = table(&|v| c(v) * m.gv);
        let bu = table(&|v| c(v) * m.bu);
        let clamp = |v: i32| (v >> 16).clamp(0, 255) as u8;
        let rows = |first: usize, out: &mut [u8]| {
            for (row, line) in out.chunks_exact_mut(self.width * 4).enumerate().map(|(i, l)| (first + i, l)) {
                let y = &self.y.data[row * self.y.stride..];
                let at = (row >> self.shift.1) * self.u.stride;
                let (u, v) = (&self.u.data[at..], &self.v.data[(row >> self.shift.1) * self.v.stride..]);
                let mut paint = |sample: &dyn Fn(&[u8], usize) -> usize| {
                    // Uma cor vale por `1 << shift` pixels.
                    for (i, pixels) in line.chunks_mut(4 << self.shift.0).enumerate() {
                        let (cu, cv) = (sample(u, i * self.step), sample(v, i * self.step));
                        let (r, g, b) = (rv[cv], gu[cu] + gv[cv], bu[cu]);
                        for (k, p) in pixels.chunks_exact_mut(4).enumerate() {
                            let l = luma[sample(y, (i << self.shift.0) + k)];
                            p.copy_from_slice(&[clamp(l + b), clamp(l + g), clamp(l + r), 255]);
                        }
                    }
                };
                match self.wide {
                    None => paint(&|d, i| usize::from(d[i])),
                    Some(down) => paint(&|d, i| usize::from(u16::from_le_bytes([d[i * 2], d[i * 2 + 1]]) >> down).min(255)),
                }
            }
        };
        let out = &mut out[..self.width * self.height * 4];
        let threads = threads(self.width * self.height);
        if threads < 2 {
            rows(0, out);
            return Some(());
        }
        // Em faixas de linhas. A primeira fica nesta thread.
        let band = self.height.div_ceil(threads);
        std::thread::scope(|s| {
            let mut bands = out.chunks_mut(band * self.width * 4).enumerate();
            let first = bands.next();
            for (i, part) in bands {
                let rows = &rows;
                s.spawn(move || rows(i * band, part));
            }
            if let Some((_, part)) = first {
                rows(0, part);
            }
        });
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(yuv: [u8; 3], matrix: Matrix, full: bool) -> [u8; 3] {
        let [y, u, v] = yuv.map(|b| [b]);
        let one = |data| Plane { data, stride: 1 };
        let mut out = [0; 4];
        Yuv { width: 1, height: 1, y: one(&y), u: one(&u), v: one(&v), step: 1, shift: (0, 0), wide: None, matrix, full }.to_bgra(&mut out).unwrap();
        [out[2], out[1], out[0]]
    }

    #[test]
    fn the_colors_of_each_standard() {
        let near = |a: [u8; 3], b: [u8; 3]| assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2), "{a:?} {b:?}");
        near(pixel([16, 128, 128], Matrix::Bt709, false), [0, 0, 0]);
        near(pixel([235, 128, 128], Matrix::Bt709, false), [255, 255, 255]);
        near(pixel([255, 128, 128], Matrix::Bt601, true), [255, 255, 255]);
        // O vermelho puro de cada padrão.
        near(pixel([81, 90, 240], Matrix::Bt601, false), [255, 0, 0]);
        near(pixel([63, 102, 240], Matrix::Bt709, false), [255, 0, 0]);
    }

    /// O mesmo quadro nos três jeitos em que os decodificadores entregam, com o enchimento da linha.
    #[test]
    fn the_layouts_agree() {
        let (w, h) = (6, 4);
        let y: Vec<u8> = (0..h).flat_map(|r| (0..8).map(move |c| 30 + (r * 40 + c * 5) as u8)).collect();
        let (u, v) = ([100u8, 110, 120, 0, 130, 140, 150, 0], [160u8, 150, 140, 0, 130, 120, 110, 0]);
        let uv: Vec<u8> = u.iter().zip(&v).flat_map(|(a, b)| [*a, *b]).collect();
        let plane = |data, stride| Plane { data, stride };
        let run = |yuv: Yuv<'_>| {
            let mut out = vec![0; w * h * 4];
            yuv.to_bgra(&mut out).unwrap();
            out
        };
        let base = || Yuv { width: w, height: h, y: plane(&y, 8), u: plane(&u, 4), v: plane(&v, 4), step: 1, shift: (1, 1), wide: None, matrix: Matrix::Bt709, full: false };
        let planar = run(base());
        assert_eq!(run(Yuv { u: plane(&uv, 8), v: plane(&uv[1..], 8), step: 2, ..base() }), planar);
        let widen = |d: &[u8], up: u32| d.iter().flat_map(|&b| (u16::from(b) << up).to_le_bytes()).collect::<Vec<u8>>();
        let (y8, uv8) = (widen(&y, 8), widen(&uv, 8));
        assert_eq!(run(Yuv { y: plane(&y8, 16), u: plane(&uv8, 16), v: plane(&uv8[2..], 16), step: 2, wide: Some(8), ..base() }), planar);
        // Em faixas, com mais linhas que threads e um resto: o mesmo que linha a linha.
        let (w, h) = (1000usize, 1501usize);
        let y: Vec<u8> = (0..w * h).map(|i| (i * 7 / 5) as u8).collect();
        let uv: Vec<u8> = (0..w * h.div_ceil(2)).map(|i| (i * 11 / 3) as u8).collect();
        let whole = Yuv { width: w, height: h, y: plane(&y, w), u: plane(&uv, w), v: plane(&uv[1..], w), step: 2, ..base() };
        let mut out = vec![0; w * h * 4];
        whole.to_bgra(&mut out).unwrap();
        for row in (0..h - 1).step_by(2) {
            let mut two = vec![0; w * 2 * 4];
            Yuv { height: 2, y: plane(&y[row * w..], w), u: plane(&uv[row / 2 * w..], w), v: plane(&uv[row / 2 * w + 1..], w), ..whole }.to_bgra(&mut two).unwrap();
            assert!(out[row * w * 4..][..two.len()] == two, "linha {row}");
        }
        // Cortado: recusa, sem pânico.
        assert!(Yuv { y: plane(&y[..20], 8), ..base() }.to_bgra(&mut vec![0; w * h * 4]).is_none());
    }
}
