//! `PaintCanvas`: uma imagem para desenhar com o mouse, como a área do Paint do Windows.
//!
//! - **Ferramentas** (`tool`): `pencil` (lápis, quadrado, sem suavizar), `brush` (pincel
//!   redondo), `eraser` (borracha: pinta com `back_color`), `line`, `rectangle`, `ellipse`
//!   (as formas: arrastar mostra a prévia, soltar desenha), `fill` (balde: pinta a área da
//!   mesma cor), `picker` (conta-gotas: pega a cor do ponto), `select` (seleção), `arrow`
//!   (a seta: uma linha com a ponta cheia no fim, como as formas) e `text` (clicar abre a
//!   caixa do texto; digitar escreve, Shift+Enter quebra a linha, Enter ou clicar fora
//!   confirma, Esc desiste). O texto vira pixel ao confirmar (não se edita depois, como no
//!   Paint), na fonte do controle (`font`) e na cor 1, desenhado pelo renderizador da
//!   plataforma fora da tela (o mesmo caminho dos prints).
//! - **Cores:** o botão esquerdo usa `color`, o direito `back_color` (as "Cor 1" e "Cor 2"
//!   do Paint). Com `filled`, retângulo e elipse são preenchidos com `back_color` e
//!   contornados com `color`.
//! - **Tamanho:** `brush_size` (1 a 64 pixels); `zoom` aumenta a imagem na tela. Com `zoomable`,
//!   o Ctrl+roda e a pinça mudam o zoom em volta do ponteiro (numa `ScrollBox`, o ponto debaixo
//!   dele fica no lugar), e o `on_zoom_change` avisa.
//! - **Eventos:** `on_change` (depois de cada traço), `on_pick` (o conta-gotas achou uma
//!   cor: o [`ColorPick`], com a cor e se foi com o botão direito), `on_cursor` (o
//!   [`PaintCursor`]: o pixel debaixo do mouse e o tamanho da imagem, o novo enquanto uma
//!   alça da borda é arrastada, e `inside` falso ao sair).
//! - **Métodos** (`Ui::invoke`, ou o comando `invoke` do Inspetor e do MCP):
//!   `undo`, `redo`, `clear`, `new` (largura, altura), `resize` (largura, altura), `open` (arquivo), `save` (arquivo:
//!   PNG, JPEG ou BMP pela extensão), `can_undo`, `can_redo`, `size` (`"800 × 600"`) e
//!   `checksum` (um resumo dos pixels, para comparar imagens), `draw_text` (x, y, texto:
//!   escreve na hora, como a ferramenta `text`) e `commit_text` (confirma a caixa aberta).
//! - **Tamanho da imagem:** as alças na borda (direita, embaixo, canto) arrastam o tamanho
//!   novo, como no Paint; o que cresce fica com a cor 2 e o que sobra é cortado.
//! - **Seleção** (`select`): puxar um retângulo seleciona; arrastar por dentro ou as setas
//!   movem (Shift+seta: 10 pixels), Delete apaga com a cor 2, Esc ou Enter soltam. Métodos
//!   `select_all`, `copy`, `cut`, `paste`, `delete`, `deselect` e `has_selection`
//!   (com o foco no controle, Ctrl+A, Ctrl+C, Ctrl+X e Ctrl+V fazem o mesmo).
//! - **Desfazer:** Ctrl+Z desfaz e Ctrl+Y (ou Ctrl+Shift+Z) refaz, como `undo` e `redo`; um
//!   clique que não muda nenhum pixel (fora da imagem) não entra no desfazer nem dá `on_change`.
//!   Esc no meio de uma forma, de uma seleção ou da alça da borda desiste dela.
//!
//! A imagem fica em pixels RGBA na memória; desenhar é feito aqui mesmo (não depende do
//! renderizador), então o resultado é igual em todas as plataformas.

mod history;

use std::cell::{Cell, RefCell};

use aylis_core::{
    Canvas, Color, Component, ControlBase, CursorShape, EventArgs, EventCtx, GestureEvent, Image, ImageSource, Key, KeyEvent, PaintCtx, PointF, PointerButton, PointerEvent, Ui,
    MethodInfo, PropEnum, PropKind, PropValue, RectF, Stroke, WheelEvent, properties,
};

/// A ferramenta do [`PaintCanvas`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintTool {
    #[default]
    Pencil,
    Brush,
    Eraser,
    Line,
    Rectangle,
    Ellipse,
    Fill,
    Picker,
    Select,
    /// A seta: uma linha do ponto apertado até o solto, com a ponta cheia no fim.
    Arrow,
    /// O texto: a caixa abre no clique e vira pixel ao confirmar.
    Text,
}

impl PropEnum for PaintTool {
    const NAMES: &'static [&'static str] = &["pencil", "brush", "eraser", "line", "rectangle", "ellipse", "fill", "picker", "select", "arrow", "text"];
    fn from_index(i: usize) -> Option<Self> {
        use PaintTool::*;
        [Pencil, Brush, Eraser, Line, Rectangle, Ellipse, Fill, Picker, Select, Arrow, Text].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl PaintTool {
    fn is_shape(self) -> bool {
        matches!(self, PaintTool::Line | PaintTool::Rectangle | PaintTool::Ellipse | PaintTool::Arrow)
    }
}

/// Os pixels da imagem (RGBA, sem pré-multiplicar).
#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn new(width: u32, height: u32, color: Color) -> Self {
        let (width, height) = (width.clamp(1, 8192), height.clamp(1, 8192));
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            pixels.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }
        Self { width, height, pixels }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Color> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        Some(Color::rgba(self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]))
    }

    pub fn set(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        self.pixels[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
    }

    /// Um "carimbo" do tamanho do pincel centrado em (x, y): redondo ou quadrado.
    fn stamp(&mut self, x: i32, y: i32, size: i32, round: bool, c: Color) {
        let size = size.max(1);
        let start = -(size - 1) / 2;
        let r = size as f32 / 2.0;
        for dy in start..start + size {
            for dx in start..start + size {
                if round && size > 2 {
                    // Centro do pixel dentro do círculo.
                    let (fx, fy) = (dx as f32 - start as f32 + 0.5 - r, dy as f32 - start as f32 + 0.5 - r);
                    if fx * fx + fy * fy > r * r {
                        continue;
                    }
                }
                self.set(x + dx, y + dy, c);
            }
        }
    }

    /// Uma linha de carimbos de (x0, y0) a (x1, y1) (Bresenham).
    fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), size: i32, round: bool, c: Color) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.stamp(x, y, size, round, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn rectangle(&mut self, a: (i32, i32), b: (i32, i32), size: i32, stroke: Color, fill: Option<Color>) {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        if let Some(f) = fill {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.set(x, y, f);
                }
            }
        }
        self.line((x0, y0), (x1, y0), size, false, stroke);
        self.line((x1, y0), (x1, y1), size, false, stroke);
        self.line((x1, y1), (x0, y1), size, false, stroke);
        self.line((x0, y1), (x0, y0), size, false, stroke);
    }

    fn ellipse(&mut self, a: (i32, i32), b: (i32, i32), size: i32, stroke: Color, fill: Option<Color>) {
        let (x0, x1) = (a.0.min(b.0) as f32, a.0.max(b.0) as f32);
        let (y0, y1) = (a.1.min(b.1) as f32, a.1.max(b.1) as f32);
        let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
        if let Some(f) = fill {
            for y in y0 as i32..=y1 as i32 {
                let t = if ry > 0.0 { (y as f32 - cy) / ry } else { 0.0 };
                if t.abs() > 1.0 {
                    continue;
                }
                let half = rx * (1.0 - t * t).sqrt();
                for x in (cx - half).round() as i32..=(cx + half).round() as i32 {
                    self.set(x, y, f);
                }
            }
        }
        // O contorno: pontos ao longo da volta, ligados por linhas.
        let steps = ((rx + ry) * 4.0).max(8.0) as i32;
        let point = |i: i32| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            ((cx + rx * a.cos()).round() as i32, (cy + ry * a.sin()).round() as i32)
        };
        let mut last = point(0);
        for i in 1..=steps {
            let p = point(i);
            self.line(last, p, size, true, stroke);
            last = p;
        }
    }

    /// O balde: pinta a região ligada da mesma cor de (x, y). Devolve `false` se nada mudou.
    fn flood(&mut self, x: i32, y: i32, c: Color) -> bool {
        let Some(target) = self.get(x, y) else { return false };
        if target == c {
            return false;
        }
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if self.get(x, y) != Some(target) {
                continue;
            }
            // Anda para os lados na linha e empilha as de cima e de baixo.
            let mut left = x;
            while self.get(left - 1, y) == Some(target) {
                left -= 1;
            }
            let mut right = x;
            while self.get(right + 1, y) == Some(target) {
                right += 1;
            }
            for xx in left..=right {
                self.set(xx, y, c);
                for ny in [y - 1, y + 1] {
                    if self.get(xx, ny) == Some(target) {
                        stack.push((xx, ny));
                    }
                }
            }
        }
        true
    }
}

const UNDO_LIMIT: usize = 20;

/// A seleção retangular (ferramenta `select`): a área e, depois de mexida, os pixels soltos
/// por cima da imagem (o lugar de onde saíram já ficou com a cor 2, como no Paint).
#[derive(Clone, Debug)]
struct Selection {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    floating: Option<Bitmap>,
}

impl Selection {
    fn contains(&self, p: (i32, i32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.x + self.w && p.1 < self.y + self.h
    }
}

impl Bitmap {
    /// Os pixels RGBA do retângulo `(x, y, w, h)`, que precisa estar dentro da imagem.
    fn rows(&self, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(w as usize * h as usize * 4);
        for yy in y..y + h {
            let start = (yy as usize * self.width as usize + x as usize) * 4;
            out.extend_from_slice(&self.pixels[start..start + w as usize * 4]);
        }
        out
    }

    /// O pedaço `(x, y, w, h)` (o que passar da borda fica transparente).
    fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Bitmap {
        let mut out = Bitmap::new(w.max(1) as u32, h.max(1) as u32, Color::rgba(0, 0, 0, 0));
        for yy in 0..h {
            for xx in 0..w {
                if let Some(c) = self.get(x + xx, y + yy) {
                    out.set(xx, yy, c);
                }
            }
        }
        out
    }

    /// Cola `other` com o canto em (x, y) (os pixels transparentes não cobrem).
    fn stamp_bitmap(&mut self, other: &Bitmap, x: i32, y: i32) {
        for yy in 0..other.height as i32 {
            for xx in 0..other.width as i32 {
                if let Some(c) = other.get(xx, yy).filter(|c| c.a > 0) {
                    self.set(x + xx, y + yy, c);
                }
            }
        }
    }

    /// A seta de `a` a `b`: a linha (redonda, da espessura `size`) e a ponta cheia em `b`, do
    /// tamanho proporcional à espessura.
    fn arrow(&mut self, a: (i32, i32), b: (i32, i32), size: i32, c: Color) {
        let (dx, dy) = ((b.0 - a.0) as f32, (b.1 - a.1) as f32);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0 {
            self.line(a, b, size, true, c);
            return;
        }
        let head = (size as f32 * 3.0 + 6.0).min(len);
        let half = head * 0.5;
        let (ux, uy) = (dx / len, dy / len);
        let base = (b.0 as f32 - ux * head, b.1 as f32 - uy * head);
        // A linha para na base da ponta (a ponta redonda não passa da seta).
        self.line(a, (base.0.round() as i32, base.1.round() as i32), size, true, c);
        let tip = (b.0 as f32 + 0.5, b.1 as f32 + 0.5);
        let left = (base.0 + 0.5 - uy * half, base.1 + 0.5 + ux * half);
        let right = (base.0 + 0.5 + uy * half, base.1 + 0.5 - ux * half);
        self.fill_triangle(tip, left, right, c);
    }

    /// Um triângulo cheio (os pixels com o centro dentro dele).
    fn fill_triangle(&mut self, p: (f32, f32), q: (f32, f32), r: (f32, f32), c: Color) {
        let edge = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
        let (x0, x1) = (p.0.min(q.0).min(r.0).floor() as i32, p.0.max(q.0).max(r.0).ceil() as i32);
        let (y0, y1) = (p.1.min(q.1).min(r.1).floor() as i32, p.1.max(q.1).max(r.1).ceil() as i32);
        for y in y0.max(0)..=y1.min(self.height as i32 - 1) {
            for x in x0.max(0)..=x1.min(self.width as i32 - 1) {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (e0, e1, e2) = (edge(p, q, cx, cy), edge(q, r, cx, cy), edge(r, p, cx, cy));
                if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                    self.set(x, y, c);
                }
            }
        }
    }

    /// Mistura os pixels RGBA `rgba` (`w` x `h`, sem pré-multiplicar) com o canto em (x, y),
    /// pelo alfa deles: o texto com a beirada suave sobre a imagem.
    fn blend(&mut self, x: i32, y: i32, w: u32, h: u32, rgba: &[u8]) {
        for yy in 0..h as i32 {
            for xx in 0..w as i32 {
                let i = ((yy as u32 * w + xx as u32) * 4) as usize;
                let Some(src) = rgba.get(i..i + 4) else { return };
                if src[3] == 0 {
                    continue;
                }
                let Some(dst) = self.get(x + xx, y + yy) else { continue };
                let a = src[3] as f32 / 255.0;
                let mix = |s: u8, d: u8| (s as f32 * a + d as f32 * (1.0 - a)).round() as u8;
                let out_a = (src[3] as f32 + dst.a as f32 * (1.0 - a)).round().min(255.0) as u8;
                self.set(x + xx, y + yy, Color::rgba(mix(src[0], dst.r), mix(src[1], dst.g), mix(src[2], dst.b), out_a));
            }
        }
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
}

/// O texto com o contorno pela distância: `text` é o texto desenhado na cor dele (RGBA sem
/// pré-multiplicar, `w` x `h`) e `coverage`, se houver, o mesmo texto opaco (a silhueta; sem
/// ele, vale o alfa de `text`). Cada pixel ganha o contorno pela distância até a letra, numa
/// camada só com o alfa da `color`: a cor semitransparente fica uniforme (as cópias
/// carimbadas se somavam em manchas), a espessura é exata, e o emoji colorido ganha o
/// contorno na cor pedida (a silhueta vem do alfa dele). O texto vai por cima ("over").
///
/// A borda suave: dentro é o pixel com a cobertura da metade para cima, e a distância até a
/// borda da letra é a distância até o centro do pixel de dentro mais próximo menos meio pixel
/// (a borda passa entre os dois); o pixel de fora com cobertura parcial `a` tem a borda a
/// `0,5 - a` do centro. O alfa do contorno é a parte do pixel dentro da espessura:
/// `clamp(espessura + 0,5 - borda, 0, 1)`.
fn outline_text(text: &[u8], coverage: Option<&[u8]>, w: u32, h: u32, outline: f32, color: Color) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let n = w * h;
    let cov = coverage.unwrap_or(text);
    let alpha = |i: usize| cov.get(i * 4 + 3).copied().unwrap_or(0);
    // O traço fino que não chega à metade em nenhum pixel usa a metade da maior cobertura, para
    // não ficar sem contorno.
    let max = (0..n).map(alpha).max().unwrap_or(0);
    let inside = 128u8.min(max.div_ceil(2)).max(1);
    let mut d2: Vec<f64> = (0..n).map(|i| if alpha(i) >= inside { 0.0 } else { f64::INFINITY }).collect();
    squared_distances(&mut d2, w, h);
    let (t, oa) = (outline as f64, color.a as f64 / 255.0);
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let a = alpha(i);
        let edge = if a >= inside {
            0.0
        } else {
            let far = d2[i].sqrt() - 0.5;
            if a > 0 { far.min(0.5 - a as f64 / 255.0) } else { far }
        };
        let o = (t + 0.5 - edge).clamp(0.0, 1.0) * oa;
        let Some(s) = text.get(i * 4..i * 4 + 4) else { break };
        let ta = s[3] as f64 / 255.0;
        let out_a = ta + o * (1.0 - ta);
        if out_a <= 0.0 {
            continue;
        }
        let mix = |tc: u8, oc: u8| ((tc as f64 * ta + oc as f64 * o * (1.0 - ta)) / out_a).round().clamp(0.0, 255.0) as u8;
        out[i * 4..i * 4 + 4].copy_from_slice(&[mix(s[0], color.r), mix(s[1], color.g), mix(s[2], color.b), (out_a * 255.0).round().min(255.0) as u8]);
    }
    out
}

/// A transformada de distância euclidiana exata (Felzenszwalb e Huttenlocher): `grid` entra
/// com 0 nos pixels de dentro e infinito nos de fora, e sai com o quadrado da distância de
/// cada pixel ao de dentro mais próximo. Uma passada nas linhas e outra nas colunas, cada uma
/// O(n): o contorno de 32 pixels custa o mesmo que o de 1.
fn squared_distances(grid: &mut [f64], w: usize, h: usize) {
    let longest = w.max(h);
    let (mut f, mut d) = (vec![0.0f64; longest], vec![0.0f64; longest]);
    let (mut v, mut z) = (Vec::with_capacity(longest), Vec::with_capacity(longest));
    for y in 0..h {
        let row = &mut grid[y * w..(y + 1) * w];
        f[..w].copy_from_slice(row);
        distance_1d(&f[..w], &mut d[..w], &mut v, &mut z);
        row.copy_from_slice(&d[..w]);
    }
    for x in 0..w {
        for (y, fy) in f[..h].iter_mut().enumerate() {
            *fy = grid[y * w + x];
        }
        distance_1d(&f[..h], &mut d[..h], &mut v, &mut z);
        for (y, &dy) in d[..h].iter().enumerate() {
            grid[y * w + x] = dy;
        }
    }
}

/// A distância em uma dimensão: o envelope inferior das parábolas `(q - p)² + f[p]` dos pontos
/// com `f` finito (`v`, os pontos do envelope; `z`, onde cada um começa a valer).
fn distance_1d(f: &[f64], d: &mut [f64], v: &mut Vec<usize>, z: &mut Vec<f64>) {
    v.clear();
    z.clear();
    for (q, &fq) in f.iter().enumerate() {
        if !fq.is_finite() {
            continue;
        }
        let lifted = fq + (q * q) as f64;
        loop {
            let top = v.last().copied();
            match top {
                None => {
                    v.push(q);
                    z.push(f64::NEG_INFINITY);
                    break;
                }
                Some(p) => {
                    let s = (lifted - (f[p] + (p * p) as f64)) / (2.0 * (q - p) as f64);
                    if s <= z.last().copied().unwrap_or(f64::NEG_INFINITY) {
                        v.pop();
                        z.pop();
                    } else {
                        v.push(q);
                        z.push(s);
                        break;
                    }
                }
            }
        }
    }
    if v.is_empty() {
        d.fill(f64::INFINITY);
        return;
    }
    let mut k = 0;
    for (q, out) in d.iter_mut().enumerate() {
        while k + 1 < v.len() && z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        let dq = q as f64 - p as f64;
        *out = dq * dq + f[p];
    }
}

/// Uma imagem para desenhar com o mouse (o Paint). Veja o [módulo](self).
pub struct PaintCanvas {
    pub base: ControlBase,
    /// A ferramenta do mouse: `pencil`, `brush`, `eraser`, `line`, `rectangle`, `ellipse`,
    /// `fill` (balde), `picker` (conta-gotas), `select`, `arrow` (seta) ou `text` (o texto, que
    /// vira pixel ao confirmar).
    pub tool: PaintTool,
    /// Cor 1 (botão esquerdo).
    pub color: Color,
    /// Cor 2 (botão direito, borracha e preenchimento das formas).
    pub back_color: Color,
    /// A espessura do traço, em pixels da imagem (1 a 64).
    pub brush_size: i64,
    /// Retângulo e elipse preenchidos com `back_color`.
    pub filled: bool,
    /// O aumento da imagem na tela (1 = tamanho real; de 0,1 a 16).
    pub zoom: f32,
    /// O Ctrl+roda e a pinça mudam o `zoom` (e o `on_zoom_change` avisa).
    pub zoomable: bool,
    /// O contorno do texto (a ferramenta `text` e o `draw_text`), em pixels da imagem: 0, sem
    /// contorno (o padrão). O texto claro sobre um print, legível em qualquer fundo. Sai pela
    /// distância de cada pixel até a letra, numa camada só: a espessura é exata e a cor
    /// semitransparente fica uniforme.
    pub text_outline: f32,
    /// A cor do contorno do texto (o alfa dela vale para o contorno inteiro, por igual).
    pub text_outline_color: Color,
    bitmap: Bitmap,
    history: history::History,
    /// O traço em andamento: o botão e o último ponto (ou o início da forma).
    drag: Option<(PointerButton, (i32, i32), (i32, i32))>,
    /// Os dois últimos pontos do traço de mão livre (em pixels da imagem, com fração): o
    /// traço passa por curvas entre eles, sem as quinas de quando o mouse anda rápido.
    stroke: Vec<(f32, f32)>,
    /// A imagem em blocos de [`TILE`] pixels, para a tela: um traço refaz só os blocos que
    /// tocou (refazer a imagem inteira a cada movimento deixava uma pintura grande lenta,
    /// com poucos pontos do mouse). `None` é bloco a refazer.
    tiles: RefCell<Vec<Option<Image>>>,
    selection: Option<Selection>,
    /// Arrastando a seleção: onde ela foi pega (em relação ao canto dela).
    grab: Option<(i32, i32)>,
    /// Arrastando uma alça da borda: qual e o tamanho novo (em pixels da imagem).
    resizing: Option<(Edge, (u32, u32))>,
    /// A caixa do texto aberta (a ferramenta `text`), até confirmar.
    text_box: Option<TextBox>,
    /// A fonte do controle na última pintura: a do texto que vira pixel.
    text_font: RefCell<aylis_core::FontSpec>,
    /// A prévia com contorno da caixa aberta e o que a gerou: repintar sem mudança (cada
    /// piscada do cursor) desenha a imagem guardada, sem refazer o contorno.
    text_preview: RefCell<Option<(PreviewKey, Option<PreviewImage>)>>,
    /// Quantas vezes o contorno foi calculado (para os testes conferirem a prévia guardada).
    outline_renders: Cell<u32>,
    /// A prévia da forma sendo arrastada: repintar sem mexer desenha a imagem guardada.
    shape_preview: RefCell<Option<(ShapeKey, Image)>>,
    shape_renders: Cell<u32>,
}

/// Uma forma: a ferramenta, as cores (contorno e preenchimento), a espessura e os dois pontos.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ShapeKey {
    tool: PaintTool,
    stroke: Color,
    fill: Option<Color>,
    size: i32,
    from: (i32, i32),
    to: (i32, i32),
}

impl ShapeKey {
    /// Desenha a forma em `bitmap`, cujo canto fica em `(ox, oy)` da imagem.
    fn draw(&self, bitmap: &mut Bitmap, (ox, oy): (i32, i32)) {
        let (a, b) = ((self.from.0 - ox, self.from.1 - oy), (self.to.0 - ox, self.to.1 - oy));
        match self.tool {
            PaintTool::Line => bitmap.line(a, b, self.size, true, self.stroke),
            PaintTool::Rectangle => bitmap.rectangle(a, b, self.size, self.stroke, self.fill),
            PaintTool::Ellipse => bitmap.ellipse(a, b, self.size, self.stroke, self.fill),
            PaintTool::Arrow => bitmap.arrow(a, b, self.size, self.stroke),
            _ => {}
        }
    }
}

/// O que gera a prévia do texto com contorno. O zoom não entra: a imagem sai no tamanho da
/// imagem (os pixels que o confirmar mistura) e o zoom só a estica na tela, como os blocos.
#[derive(Clone, Debug, PartialEq)]
struct PreviewKey {
    text: String,
    style: aylis_core::TextStyle,
    outline: f32,
    outline_color: Color,
}

/// A prévia pronta: a imagem, o tamanho e a margem do contorno (o canto fica `margin`
/// pixels acima e à esquerda do ponto do texto).
type PreviewImage = (Image, u32, u32, i32);

/// O texto pronto para virar pixel: RGBA sem pré-multiplicar, com o canto `margin` pixels
/// acima e à esquerda do ponto do texto (o espaço do contorno).
struct TextPixels {
    width: u32,
    height: u32,
    margin: i32,
    rgba: Vec<u8>,
}

/// O texto sendo escrito: o canto (em pixels da imagem), o texto e a cor.
#[derive(Clone, Debug)]
struct TextBox {
    x: i32,
    y: i32,
    text: String,
    color: Color,
}

/// As alças da borda da imagem, como no Paint: à direita, embaixo e no canto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Right,
    Bottom,
    Corner,
}

/// O lado dos blocos da imagem na tela. Cada bloco leva um pixel a mais à direita e embaixo
/// (o começo do vizinho), para não aparecer emenda com zoom.
const TILE: u32 = 256;

/// O lado das alças e o espaço que sobra à direita e embaixo da imagem para elas.
const HANDLE: f32 = 7.0;
const HANDLE_MARGIN: f32 = 12.0;

impl Default for PaintCanvas {
    fn default() -> Self {
        let mut base = ControlBase::new(640.0, 400.0);
        // O dedo desenha, em vez de rolar a tela.
        base.set_cursor(CursorShape::Crosshair).set_can_focus(true).set_pan_on_touch(false);
        let mut c = Self {
            base,
            tool: PaintTool::Pencil,
            color: Color::rgb(0, 0, 0),
            back_color: Color::rgb(255, 255, 255),
            brush_size: 3,
            filled: false,
            zoom: 1.0,
            zoomable: false,
            text_outline: 0.0,
            text_outline_color: Color::rgb(255, 255, 255),
            bitmap: Bitmap::new(640, 400, Color::rgb(255, 255, 255)),
            history: history::History::default(),
            drag: None,
            stroke: Vec::new(),
            tiles: RefCell::new(Vec::new()),
            selection: None,
            grab: None,
            resizing: None,
            text_box: None,
            text_font: RefCell::new(aylis_core::FontSpec::default()),
            text_preview: RefCell::new(None),
            outline_renders: Cell::new(0),
            shape_preview: RefCell::new(None),
            shape_renders: Cell::new(0),
        };
        c.fit();
        c
    }
}

impl PaintCanvas {
    pub fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }

    /// O controle do tamanho da imagem (vezes o zoom), mais o espaço das alças da borda.
    fn fit(&mut self) {
        let z = self.zoom.clamp(0.1, 16.0);
        self.base.set_width(self.bitmap.width as f32 * z + HANDLE_MARGIN).set_height(self.bitmap.height as f32 * z + HANDLE_MARGIN);
    }

    /// A imagem na tela (sem o espaço das alças).
    fn image_rect(&self) -> RectF {
        let z = self.zoom.clamp(0.1, 16.0);
        RectF::new(0.0, 0.0, self.bitmap.width as f32 * z, self.bitmap.height as f32 * z)
    }

    /// Onde fica cada alça (nas coordenadas do controle).
    fn handles(&self) -> [(Edge, RectF); 3] {
        let r = self.image_rect();
        let (w, h) = (r.width, r.height);
        [
            (Edge::Right, RectF::new(w + 1.0, h / 2.0 - HANDLE / 2.0, HANDLE, HANDLE)),
            (Edge::Bottom, RectF::new(w / 2.0 - HANDLE / 2.0, h + 1.0, HANDLE, HANDLE)),
            (Edge::Corner, RectF::new(w + 1.0, h + 1.0, HANDLE, HANDLE)),
        ]
    }

    /// A alça sob o ponto (com uma folga para o dedo e o mouse).
    fn edge_at(&self, p: PointF) -> Option<Edge> {
        self.handles().into_iter().find(|(_, r)| r.inflate(4.0).contains(p)).map(|(e, _)| e)
    }

    /// Muda o tamanho da imagem, como as alças da borda do Paint: o que sobra é cortado e o
    /// que cresce fica com a cor 2. Dá para desfazer.
    pub fn resize_image(&mut self, width: u32, height: u32) {
        let (width, height) = (width.clamp(1, 8192), height.clamp(1, 8192));
        if (width, height) == (self.bitmap.width, self.bitmap.height) {
            return;
        }
        self.commit_selection();
        self.checkpoint();
        let mut resized = Bitmap::new(width, height, self.back_color);
        resized.stamp_bitmap(&self.bitmap, 0, 0);
        self.bitmap = resized;
        self.history.seal(&self.bitmap);
        self.fit();
        self.changed();
    }

    fn changed(&mut self) {
        self.tiles.borrow_mut().clear();
    }

    /// Mudaram só os pixels de `(x0, y0)` a `(x1, y1)` (inclusive): refaz os blocos deles.
    fn changed_area(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (cols, rows) = self.tile_grid();
        let mut tiles = self.tiles.borrow_mut();
        if tiles.len() != (cols * rows) as usize {
            tiles.clear();
            return;
        }
        // Um pixel no começo de um bloco também está na sobra do bloco anterior.
        let t = TILE as i32;
        let (cx0, cy0) = (((x0 - 1).max(0) / t) as u32, ((y0 - 1).max(0) / t) as u32);
        let (cx1, cy1) = ((x1.max(0) / t) as u32, (y1.max(0) / t) as u32);
        for ty in cy0..=cy1.min(rows.saturating_sub(1)) {
            for tx in cx0..=cx1.min(cols.saturating_sub(1)) {
                tiles[(ty * cols + tx) as usize] = None;
            }
        }
    }

    fn tile_grid(&self) -> (u32, u32) {
        (self.bitmap.width.div_ceil(TILE), self.bitmap.height.div_ceil(TILE))
    }

    fn checkpoint(&mut self) {
        self.history.begin(&self.bitmap);
    }

    /// Quantos bytes o desfazer guarda (para os testes e as medições).
    #[doc(hidden)]
    pub fn history_bytes(&self) -> usize {
        self.history.bytes()
    }

    /// Quantas vezes a prévia da forma foi desenhada.
    #[doc(hidden)]
    pub fn shape_renders(&self) -> u32 {
        self.shape_renders.get()
    }

    /// Muda o zoom em volta do ponto `at` do controle. Numa `ScrollBox`, a rolagem acompanha e o
    /// ponto fica debaixo do ponteiro.
    fn zoom_around(&mut self, ctx: &mut EventCtx<'_>, factor: f32, at: PointF) {
        let before = self.zoom.clamp(0.1, 16.0);
        let zoom = (before * factor).clamp(0.1, 16.0);
        if zoom == before || !zoom.is_finite() {
            return;
        }
        self.zoom = zoom;
        self.fit();
        let grown = zoom / before - 1.0;
        let (dx, dy) = (at.x * grown, at.y * grown);
        let id = ctx.id;
        ctx.ui.poster().post(move |ui| {
            let Some(host) = ui.parent(id) else { return };
            let on = |ui: &Ui, name: &str| matches!(ui.get_prop(host, name), Ok(PropValue::Bool(true)));
            let (both, sideways) = (on(ui, "both"), on(ui, "horizontal"));
            // O alcance da rolagem depende do tamanho novo.
            ui.layout();
            let mut scroll = |name: &str, by: f32| {
                if let Some(now) = ui.get_prop(host, name).ok().and_then(|v| v.to_f32().ok()) {
                    let _ = ui.set_prop(host, name, now + by);
                }
            };
            if both {
                scroll("scroll_x", dx);
            }
            scroll("scroll_position", if sideways && !both { dx } else { dy });
        });
        ctx.fire("on_zoom_change", EventArgs::Value(PropValue::Float(f64::from(zoom))));
        ctx.invalidate();
        ctx.repaint();
    }

    fn to_image(&self, p: PointF) -> (i32, i32) {
        let z = self.zoom.clamp(0.1, 16.0);
        ((p.x / z).floor() as i32, (p.y / z).floor() as i32)
    }

    fn colors(&self, button: PointerButton) -> (Color, Color) {
        if button == PointerButton::Secondary { (self.back_color, self.color) } else { (self.color, self.back_color) }
    }

    fn size(&self) -> i32 {
        self.brush_size.clamp(1, 64) as i32
    }

    /// Desenha o traço de `from` a `to` com a ferramenta de mão livre.
    fn freehand(&mut self, button: PointerButton, from: (i32, i32), to: (i32, i32)) {
        let (fore, _) = self.colors(button);
        let size = self.size();
        match self.tool {
            PaintTool::Pencil => self.bitmap.line(from, to, size, false, fore),
            PaintTool::Brush => self.bitmap.line(from, to, size, true, fore),
            // A borracha é quadrada e maior, como no Paint.
            PaintTool::Eraser => self.bitmap.line(from, to, size * 2 + 2, false, self.back_color),
            _ => {}
        }
        let r = size * 2 + 4;
        self.changed_area(from.0.min(to.0) - r, from.1.min(to.1) - r, from.0.max(to.0) + r, from.1.max(to.1) + r);
    }

    /// O traço de mão livre por uma curva de `from` a `to` puxada por `control`, em
    /// pedaços de uns 2 pixels.
    fn freehand_curve(&mut self, button: PointerButton, from: (f32, f32), control: (f32, f32), to: (f32, f32)) {
        let dist = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        let steps = ((dist(from, control) + dist(control, to)) / 2.0).ceil().clamp(1.0, 2000.0) as usize;
        let pixel = |p: (f32, f32)| (p.0.floor() as i32, p.1.floor() as i32);
        let mut last = pixel(from);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            let p = (
                u * u * from.0 + 2.0 * u * t * control.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * control.1 + t * t * to.1,
            );
            let p = pixel(p);
            if p != last {
                self.freehand(button, last, p);
                last = p;
            }
        }
    }

    /// Mais um ponto do traço de mão livre: a curva vai do meio do segmento anterior ao meio
    /// do novo, puxada pelo ponto do meio (assim os pedaços se emendam sem quinas).
    fn stroke_to(&mut self, button: PointerButton, p: (f32, f32)) {
        let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        match self.stroke[..] {
            [a, b] => self.freehand_curve(button, mid(a, b), b, mid(b, p)),
            [b] => self.freehand_curve(button, b, b, mid(b, p)),
            _ => {}
        }
        if self.stroke.len() == 2 {
            self.stroke.remove(0);
        }
        self.stroke.push(p);
    }

    /// Fim do traço: do meio do último segmento até o último ponto.
    fn stroke_end(&mut self, button: PointerButton) {
        if let [a, b] = self.stroke[..] {
            let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            self.freehand_curve(button, m, b, b);
        }
        self.stroke.clear();
    }

    fn to_image_f(&self, p: PointF) -> (f32, f32) {
        let z = self.zoom.clamp(0.1, 16.0);
        (p.x / z, p.y / z)
    }

    /// Onde os pixels `(x, y, largura, altura)` da imagem aparecem no controle (com o zoom),
    /// com folga para o contorno tracejado da seleção.
    fn image_area(&self, (x, y, w, h): (i32, i32, i32, i32)) -> RectF {
        let z = self.zoom.clamp(0.1, 16.0);
        RectF::new(x as f32 * z, y as f32 * z, w as f32 * z, h as f32 * z).inflate(2.0)
    }

    fn shape(&self, button: PointerButton, from: (i32, i32), to: (i32, i32)) -> ShapeKey {
        let (stroke, back) = self.colors(button);
        ShapeKey { tool: self.tool, stroke, fill: self.filled.then_some(back), size: self.size(), from, to }
    }

    // ----- seleção -----

    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    /// A imagem como aparece (com a seleção solta por cima): o que se grava.
    fn composited(&self) -> std::borrow::Cow<'_, Bitmap> {
        match &self.selection {
            Some(Selection { x, y, floating: Some(f), .. }) => {
                let mut b = self.bitmap.clone();
                b.stamp_bitmap(f, *x, *y);
                std::borrow::Cow::Owned(b)
            }
            _ => std::borrow::Cow::Borrowed(&self.bitmap),
        }
    }

    /// Solta a seleção na imagem (Enter, Esc, clicar fora, trocar de ferramenta).
    pub fn commit_selection(&mut self) {
        if let Some(Selection { x, y, floating: Some(f), .. }) = self.selection.take() {
            // O passo aberto quando ela saiu do lugar termina aqui.
            if !self.history.is_open() {
                self.checkpoint();
            }
            self.bitmap.stamp_bitmap(&f, x, y);
            self.history.seal(&self.bitmap);
            self.changed();
        }
    }

    /// Descola os pixels da área (a primeira vez que a seleção mexe): o lugar fica com a
    /// cor 2, e dá para desfazer.
    fn lift(&mut self) {
        let Some(sel) = &self.selection else { return };
        if sel.floating.is_some() {
            return;
        }
        let (x, y, w, h) = (sel.x, sel.y, sel.w, sel.h);
        self.checkpoint();
        let f = self.bitmap.crop(x, y, w, h);
        self.bitmap.fill_rect(x, y, w, h, self.back_color);
        if let Some(sel) = &mut self.selection {
            sel.floating = Some(f);
        }
        self.changed();
    }

    /// Anda com a seleção (as setas: 1 pixel; com Shift, 10).
    pub fn move_selection(&mut self, dx: i32, dy: i32) -> bool {
        if self.selection.is_none() {
            return false;
        }
        self.lift();
        if let Some(sel) = &mut self.selection {
            sel.x += dx;
            sel.y += dy;
        }
        true
    }

    /// Seleciona a imagem inteira (Ctrl+A).
    pub fn select_all(&mut self) {
        self.commit_selection();
        self.tool = PaintTool::Select;
        self.selection = Some(Selection { x: 0, y: 0, w: self.bitmap.width as i32, h: self.bitmap.height as i32, floating: None });
    }

    /// Copia a seleção para a área de transferência do Aylis (Ctrl+C): os outros apps
    /// colam a imagem também.
    pub fn copy_selection(&mut self, ui: &mut Ui) -> bool {
        let Some(sel) = &self.selection else { return false };
        let b = match &sel.floating {
            Some(f) => f.clone(),
            None => self.bitmap.crop(sel.x, sel.y, sel.w, sel.h),
        };
        aylis_core::clipboard::set(ui, aylis_core::clipboard::ClipboardContent::image(Image::rgba(b.width, b.height, b.pixels)));
        true
    }

    /// Apaga a área selecionada com a cor 2 (Delete).
    pub fn delete_selection(&mut self) -> bool {
        let Some(sel) = self.selection.take() else { return false };
        if sel.floating.is_none() {
            self.checkpoint();
            self.bitmap.fill_rect(sel.x, sel.y, sel.w, sel.h, self.back_color);
        }
        self.history.seal(&self.bitmap);
        self.changed();
        true
    }

    /// Cola a imagem da área de transferência (a copiada aqui ou noutro app) no canto de
    /// cima, como seleção solta (Ctrl+V).
    pub fn paste(&mut self, ui: &mut Ui) -> bool {
        let Some(image) = aylis_core::clipboard::image(ui) else { return false };
        let (width, height, pixels) = match aylis_core::clipboard::rgba(&image) {
            Some((w, h, px)) => (w, h, px.into_owned()),
            None => match image.source() {
                aylis_core::ImageSource::Encoded(bytes) => {
                    let Ok(decoded) = ::image::load_from_memory(bytes) else { return false };
                    let decoded = decoded.to_rgba8();
                    (decoded.width(), decoded.height(), decoded.into_raw())
                }
                _ => return false,
            },
        };
        if width == 0 || height == 0 || width > 8192 || height > 8192 {
            return false;
        }
        let clip = Bitmap { width, height, pixels };
        self.commit_selection();
        self.checkpoint();
        self.tool = PaintTool::Select;
        self.selection = Some(Selection { x: 0, y: 0, w: clip.width as i32, h: clip.height as i32, floating: Some(clip) });
        true
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self) -> bool {
        // Uma seleção solta volta para o lugar (o ponto de desfazer é de antes de ela sair).
        self.selection = None;
        self.stop_stroke();
        if !self.history.undo(&mut self.bitmap) {
            return false;
        }
        self.fit();
        self.changed();
        true
    }

    pub fn redo(&mut self) -> bool {
        self.commit_selection();
        self.stop_stroke();
        if !self.history.redo(&mut self.bitmap) {
            return false;
        }
        self.fit();
        self.changed();
        true
    }

    /// O traço em andamento acaba aqui (o desfazer pelo código no meio dele).
    fn stop_stroke(&mut self) {
        self.drag = None;
        self.grab = None;
        self.stroke.clear();
    }

    /// Desiste da forma, do retângulo da seleção ou da alça sendo arrastada (Esc).
    fn cancel_drag(&mut self) -> bool {
        if self.resizing.take().is_some() {
            return true;
        }
        let marquee = self.tool == PaintTool::Select && self.grab.is_none();
        if self.drag.is_none() || !(self.tool.is_shape() || marquee) {
            return false;
        }
        if !marquee {
            self.history.forget();
        }
        self.stop_stroke();
        true
    }

    /// Uma imagem nova em branco (`back_color`), que também pode ser desfeita.
    pub fn new_image(&mut self, width: u32, height: u32) {
        self.selection = None;
        self.checkpoint();
        self.bitmap = Bitmap::new(width, height, self.back_color);
        self.history.seal(&self.bitmap);
        self.fit();
        self.changed();
    }

    /// Abre um PNG, JPEG, BMP ou GIF.
    pub fn open(&mut self, path: &str) -> Result<(), String> {
        let img = ::image::open(path).map_err(|e| format!("{path}: {e}"))?.to_rgba8();
        self.commit_selection();
        self.checkpoint();
        self.bitmap = Bitmap { width: img.width(), height: img.height(), pixels: img.into_raw() };
        self.history.seal(&self.bitmap);
        self.fit();
        self.changed();
        Ok(())
    }

    /// Grava em PNG, JPEG ou BMP (pela extensão; sem extensão conhecida, PNG).
    pub fn save(&self, path: &str) -> Result<(), String> {
        let b = self.composited();
        let lower = path.to_lowercase();
        let result = if lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".bmp") {
            // Sem alfa nesses formatos.
            let rgb: Vec<u8> = b.pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            ::image::save_buffer(path, &rgb, b.width, b.height, ::image::ExtendedColorType::Rgb8)
        } else {
            ::image::save_buffer_with_format(path, &b.pixels, b.width, b.height, ::image::ExtendedColorType::Rgba8, ::image::ImageFormat::Png)
        };
        result.map_err(|e| format!("{path}: {e}"))
    }

    // ----- texto -----

    /// A altura de uma linha do texto na fonte `font`.
    fn text_line_height(font: &aylis_core::FontSpec) -> f32 {
        (font.size * 1.3).ceil().max(1.0)
    }

    /// O texto (com `\n` quebrando a linha) pronto para virar pixel, com o contorno: o
    /// renderizador da plataforma desenha fora da tela e o contorno sai da cobertura das
    /// letras ([`outline_text`]). A mesma função serve o `draw_text_at` e a prévia da caixa
    /// aberta, então a prévia é o que vai para a imagem. `None` sem o desenho fora da tela.
    fn text_pixels(&self, ui: &Ui, text: &str, color: Color) -> Option<TextPixels> {
        let service = ui.services().offscreen.as_ref()?;
        let style = self.text_style(color);
        let lh = Self::text_line_height(&style.font);
        let lines: Vec<&str> = text.split('\n').collect();
        let width = lines.iter().map(|l| ui.measure_text(l, &style).width).fold(0.0f32, f32::max);
        // A margem: 1 pixel e o contorno, dos dois lados.
        let (outline, outline_color) = (self.outline_px(), self.text_outline_color);
        let m = 1 + outline.ceil() as u32;
        let (w, h) = ((width.ceil() as u32 + 2 + 2 * m).min(8192), ((lh * lines.len() as f32).ceil() as u32 + 2 * m).min(8192));
        let len = (w * h * 4) as usize;
        let render = |style: &aylis_core::TextStyle| {
            let rgba = service.render_rgba(w, h, 1.0, Color::TRANSPARENT, &mut |canvas| {
                for (i, line) in lines.iter().enumerate() {
                    canvas.draw_text(line, RectF::new(m as f32, m as f32 + i as f32 * lh, w as f32, lh), style);
                }
            });
            rgba.filter(|px| px.len() >= len).map(|mut px| {
                px.truncate(len);
                px
            })
        };
        let text_rgba = render(&style)?;
        let rgba = if outline > 0.0 {
            self.outline_renders.set(self.outline_renders.get() + 1);
            // A silhueta vem do texto opaco: com a cor do texto semitransparente, a cobertura
            // dela não passaria da metade e o contorno não acharia as letras.
            let coverage = if color.a == 255 {
                None
            } else {
                let mut opaque = style.clone();
                opaque.color = Color::rgba(color.r, color.g, color.b, 255);
                Some(render(&opaque)?)
            };
            outline_text(&text_rgba, coverage.as_deref(), w, h, outline, outline_color)
        } else {
            text_rgba
        };
        Some(TextPixels { width: w, height: h, margin: m as i32, rgba })
    }

    /// A prévia com contorno da caixa aberta: a imagem do [`text_pixels`](Self::text_pixels),
    /// guardada e refeita só quando muda o texto, o estilo ou o contorno (a piscada do cursor
    /// e as outras repinturas não recalculam nada). `None` com o texto vazio ou sem o desenho
    /// fora da tela.
    fn outlined_preview(&self, ui: &Ui, tb: &TextBox) -> Option<PreviewImage> {
        if tb.text.trim().is_empty() || ui.services().offscreen.is_none() {
            return None;
        }
        let key = PreviewKey { text: tb.text.clone(), style: self.text_style(tb.color), outline: self.outline_px(), outline_color: self.text_outline_color };
        let mut cache = self.text_preview.borrow_mut();
        if let Some((k, image)) = cache.as_ref()
            && *k == key
        {
            return image.clone();
        }
        let image = self.text_pixels(ui, &tb.text, tb.color).map(|p| (Image::rgba(p.width, p.height, p.rgba), p.width, p.height, p.margin));
        *cache = Some((key, image.clone()));
        image
    }

    /// Quantas vezes o contorno do texto foi calculado: os testes conferem que a caixa aberta
    /// repintada sem mudança usa a prévia guardada.
    #[doc(hidden)]
    pub fn outline_renders(&self) -> u32 {
        self.outline_renders.get()
    }

    /// O contorno do texto, limitado (0 a 32 pixels).
    fn outline_px(&self) -> f32 {
        if self.text_outline.is_finite() { self.text_outline.clamp(0.0, 32.0) } else { 0.0 }
    }

    /// O estilo do texto que vira pixel.
    fn text_style(&self, color: Color) -> aylis_core::TextStyle {
        let font = self.text_font.borrow().clone();
        aylis_core::TextStyle { font, color, wrap: false, ..Default::default() }
    }

    /// Escreve `text` (com `\n` quebrando a linha) com o canto em (x, y) da imagem, na fonte
    /// do controle e na cor `color`: o renderizador da plataforma desenha fora da tela e os
    /// pixels se misturam na imagem (dá para desfazer). `false` sem o desenho fora da tela
    /// (o navegador, por enquanto) ou com o texto vazio.
    pub fn draw_text_at(&mut self, ui: &Ui, x: i32, y: i32, text: &str, color: Color) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let Some(px) = self.text_pixels(ui, text, color) else { return false };
        self.blend_text(x, y, &px);
        true
    }

    /// Mistura o texto pronto na imagem com o ponto do texto em (x, y) (dá para desfazer).
    fn blend_text(&mut self, x: i32, y: i32, px: &TextPixels) {
        self.commit_selection();
        self.checkpoint();
        let (x0, y0) = (x - px.margin, y - px.margin);
        self.bitmap.blend(x0, y0, px.width, px.height, &px.rgba);
        self.history.seal(&self.bitmap);
        self.changed_area(x0, y0, x0 + px.width as i32, y0 + px.height as i32);
    }

    /// Confirma a caixa do texto aberta: o texto vira pixel. `true` se mudou a imagem. A
    /// prévia guardada, se ainda é deste texto, vai direto para a imagem (o contorno grosso
    /// não é calculado de novo ao confirmar).
    pub fn commit_text(&mut self, ui: &Ui) -> bool {
        let Some(tb) = self.text_box.take() else { return false };
        let cached = self.text_preview.get_mut().take();
        if tb.text.trim().is_empty() {
            return false;
        }
        let key = PreviewKey { text: tb.text.clone(), style: self.text_style(tb.color), outline: self.outline_px(), outline_color: self.text_outline_color };
        if let Some((k, Some((image, width, height, margin)))) = cached
            && k == key
            && let ImageSource::Rgba { pixels, .. } = image.source()
            && pixels.len() == (width * height * 4) as usize
        {
            let px = TextPixels { width, height, margin, rgba: pixels.clone() };
            self.blend_text(tb.x, tb.y, &px);
            return true;
        }
        self.draw_text_at(ui, tb.x, tb.y, &tb.text, tb.color)
    }

    /// A caixa do texto na tela (com o zoom), para a prévia e a repintura.
    fn text_box_area(&self, mut canvas_measure: impl FnMut(&str, &aylis_core::TextStyle) -> f32) -> Option<RectF> {
        let tb = self.text_box.as_ref()?;
        let style = self.text_style(tb.color);
        let lh = Self::text_line_height(&style.font);
        let lines: Vec<&str> = tb.text.split('\n').collect();
        let width = lines.iter().map(|l| canvas_measure(l, &style)).fold(style.font.size, f32::max);
        let z = self.zoom.clamp(0.1, 16.0);
        let outline = self.outline_px();
        Some(RectF::new((tb.x as f32 - outline) * z, (tb.y as f32 - outline) * z, (width + 4.0 + 2.0 * outline) * z, (lh * lines.len() as f32 + 2.0 * outline) * z).inflate(3.0))
    }

    fn after_set(&mut self, name: &str) {
        if name == "tool" && self.tool != PaintTool::Select {
            self.commit_selection();
        }
        if name == "zoom" {
            self.zoom = self.zoom.clamp(0.1, 16.0);
            self.fit();
        }
        self.brush_size = self.brush_size.clamp(1, 64);
    }
}

/// O registro de um tamanho de imagem (o resultado do `PaintCanvas.size`).
pub const IMAGE_SIZE: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "ImageSize", fields: &[("width", PropKind::Int), ("height", PropKind::Int)] };

/// O tamanho da imagem, em pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

/// O registro do [`ColorPick`] no acesso tipado.
pub const COLOR_PICK: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "ColorPick", fields: &[("color", PropKind::Color), ("secondary", PropKind::Bool)] };

/// A cor que o conta-gotas pegou (`on_pick`): a cor e se foi com o botão direito (a cor 2,
/// `back_color`) ou com o esquerdo (a cor 1, `color`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ColorPick {
    #[serde(with = "hex_color")]
    pub color: Color,
    pub secondary: bool,
}

impl aylis_core::EventValue for ColorPick {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&COLOR_PICK));
    fn from_args(args: &EventArgs) -> Option<Self> {
        record_of(args)
    }
}

/// O registro do [`PaintCursor`] no acesso tipado.
pub const PAINT_CURSOR: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "PaintCursor",
    fields: &[
        ("x", PropKind::Int),
        ("y", PropKind::Int),
        ("width", PropKind::Int),
        ("height", PropKind::Int),
        ("inside", PropKind::Bool),
        ("resizing", PropKind::Bool),
    ],
};

/// O mouse sobre a imagem (`on_cursor`), para o rodapé de um editor: o pixel debaixo dele
/// (`x`, `y`, que podem cair fora da imagem) e o tamanho da imagem (`width`, `height`).
/// Arrastando uma alça da borda, `resizing` e o tamanho é o novo; saindo do controle,
/// `inside` fica falso.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PaintCursor {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub inside: bool,
    pub resizing: bool,
}

impl aylis_core::EventValue for PaintCursor {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&PAINT_CURSOR));
    fn from_args(args: &EventArgs) -> Option<Self> {
        record_of(args)
    }
}

/// O registro que um evento leva (o JSON no `EventArgs::Text`, ou num valor texto).
fn record_of<T: serde::de::DeserializeOwned>(args: &EventArgs) -> Option<T> {
    serde_json::from_str(args.text()?).ok()
}

/// O JSON de um registro de evento.
fn record_event<T: serde::Serialize>(value: &T) -> EventArgs {
    EventArgs::Text(serde_json::to_string(value).unwrap_or_default())
}

/// A cor de um registro no JSON: `#RRGGBB` (ou `#RRGGBBAA`), como nas propriedades.
mod hex_color {
    use aylis_core::Color;

    pub fn serialize<S: serde::Serializer>(color: &Color, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&color.to_hex())
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        Ok(Color::from_hex(&text).unwrap_or_default())
    }
}

impl Component for PaintCanvas {
    crate::leaf_control!("PaintCanvas");

    fn methods(&self) -> &'static [MethodInfo] {
        use PropKind::{Bool, Int, String};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("undo", &[], Some(Bool)),
            MethodInfo::new("redo", &[], Some(Bool)),
            MethodInfo::new("can_undo", &[], Some(Bool)),
            MethodInfo::new("can_redo", &[], Some(Bool)),
            MethodInfo::new("size", &[], Some(PropKind::Record(&IMAGE_SIZE))),
            MethodInfo::new("checksum", &[], Some(String)),
            MethodInfo::new("clear", &[], Some(Bool)),
            MethodInfo::new("resize", &[Int, Int], Some(Bool)).params(&["width", "height"]),
            MethodInfo::new("new", &[Int, Int], Some(Bool)).params(&["width", "height"]),
            MethodInfo::new("open", &[String], Some(Bool)).params(&["path"]),
            MethodInfo::new("save", &[String], Some(Bool)).params(&["path"]),
            MethodInfo::new("select_all", &[], Some(Bool)),
            MethodInfo::new("has_selection", &[], Some(Bool)),
            MethodInfo::new("copy", &[], Some(Bool)),
            MethodInfo::new("cut", &[], Some(Bool)),
            MethodInfo::new("paste", &[], Some(Bool)),
            MethodInfo::new("delete", &[], Some(Bool)),
            MethodInfo::new("deselect", &[], Some(Bool)),
            MethodInfo::new("draw_text", &[Int, Int, String], Some(Bool)).params(&["x", "y", "text"]),
            MethodInfo::new("commit_text", &[], Some(Bool)),
        ];
        METHODS
    }

    properties! {
        tool: PaintTool => "Behavior",
        color: Color => "Appearance",
        back_color: Color => "Appearance",
        brush_size: i64 [min(1.0), max(1000.0)] => "Behavior",
        filled: bool => "Behavior",
        zoom: f32 => "Appearance",
        zoomable: bool => "Behavior",
        text_outline: f32 [min(0.0), max(32.0)] => "Appearance",
        text_outline_color: Color => "Appearance";
        events: on_change: (), on_pick: ColorPick, on_cursor: PaintCursor, on_zoom_change: f64;
        on_set: after_set
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if !self.zoomable || !event.modifiers.ctrl || event.touch {
            return;
        }
        let up = if event.delta.y != 0.0 { event.delta.y > 0.0 } else { event.delta.x > 0.0 };
        self.zoom_around(ctx, if up { 1.1 } else { 1.0 / 1.1 }, event.position);
        ctx.set_handled();
    }

    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &GestureEvent) {
        if !self.zoomable {
            return;
        }
        self.zoom_around(ctx, event.delta_scale, event.center);
        ctx.set_handled();
    }

    // A ferramenta `text` recebe o que se digita (e o teclado virtual).
    fn accepts_text(&self) -> bool {
        self.tool == PaintTool::Text
    }

    fn text_input(&mut self, ctx: &mut EventCtx<'_>, text: &str) {
        let Some(tb) = &mut self.text_box else { return };
        tb.text.extend(text.chars().filter(|c| !c.is_control()));
        ctx.repaint();
        ctx.set_handled();
    }

    // Trocar de ferramenta ou sair do controle confirma o texto aberto.
    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "tool" && self.tool != PaintTool::Text && self.commit_text(ctx.ui) {
            ctx.fire("on_change", EventArgs::None);
            ctx.repaint();
        }
    }

    fn focus_exit(&mut self, ctx: &mut EventCtx<'_>) {
        if self.commit_text(ctx.ui) {
            ctx.fire("on_change", EventArgs::None);
        }
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        *self.text_font.borrow_mut() = ctx.text_style().font;
        let b = &self.bitmap;
        let z = self.zoom.clamp(0.1, 16.0);
        let (cols, rows) = self.tile_grid();
        let mut tiles = self.tiles.borrow_mut();
        if tiles.len() != (cols * rows) as usize {
            *tiles = vec![None; (cols * rows) as usize];
        }
        for ty in 0..rows {
            for tx in 0..cols {
                let (x, y) = (tx * TILE, ty * TILE);
                let (w, h) = ((TILE + 1).min(b.width - x), (TILE + 1).min(b.height - y));
                let image = tiles[(ty * cols + tx) as usize].get_or_insert_with(|| Image::rgba(w, h, b.rows(x, y, w, h))).clone();
                let dest = RectF::new(x as f32 * z, y as f32 * z, w as f32 * z, h as f32 * z);
                canvas.draw_image(&image, RectF::new(0.0, 0.0, w as f32, h as f32), dest, 1.0);
            }
        }
        drop(tiles);
        // A prévia da forma sendo arrastada, desenhada como vai ficar.
        if let Some((button, start, end)) = self.drag.filter(|_| self.tool.is_shape()) {
            let (x0, y0, x1, y1) = (start.0.min(end.0), start.1.min(end.1), start.0.max(end.0), start.1.max(end.1));
            let off = (x0 - self.size(), y0 - self.size());
            let key = self.shape(button, start, end);
            let mut kept = self.shape_preview.borrow_mut();
            if kept.as_ref().is_none_or(|(k, _)| *k != key) {
                let mut preview = Bitmap::new((x1 - x0 + 1 + 2 * self.size()) as u32, (y1 - y0 + 1 + 2 * self.size()) as u32, Color::rgba(0, 0, 0, 0));
                key.draw(&mut preview, off);
                self.shape_renders.set(self.shape_renders.get() + 1);
                *kept = Some((key, Image::rgba(preview.width, preview.height, preview.pixels)));
            }
            let Some((_, img)) = kept.as_ref() else { return };
            let z = self.zoom.clamp(0.1, 16.0);
            let (w, h) = ((x1 - x0 + 1 + 2 * self.size()) as f32, (y1 - y0 + 1 + 2 * self.size()) as f32);
            let dest = RectF::new(off.0 as f32 * z, off.1 as f32 * z, w * z, h * z);
            canvas.draw_image(img, RectF::new(0.0, 0.0, w, h), dest, 1.0);
        }
        // A seleção: os pixels soltos e o contorno tracejado (o retângulo sendo puxado,
        // enquanto arrasta).
        let z = self.zoom.clamp(0.1, 16.0);
        let area = match (&self.selection, self.drag.filter(|_| self.tool == PaintTool::Select && self.grab.is_none())) {
            (_, Some((_, a, b))) => Some((a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1)),
            (Some(sel), None) => {
                if let Some(f) = &sel.floating {
                    let img = Image::rgba(f.width, f.height, f.pixels.clone());
                    let dest = RectF::new(sel.x as f32 * z, sel.y as f32 * z, f.width as f32 * z, f.height as f32 * z);
                    canvas.draw_image(&img, RectF::new(0.0, 0.0, f.width as f32, f.height as f32), dest, 1.0);
                }
                Some((sel.x, sel.y, sel.w, sel.h))
            }
            (None, None) => None,
        };
        if let Some((x, y, w, h)) = area {
            let r = RectF::new(x as f32 * z + 0.5, y as f32 * z + 0.5, w as f32 * z - 1.0, h as f32 * z - 1.0);
            canvas.stroke_rect(r, 0.0, &Stroke::new(Color::rgb(255, 255, 255), 1.0));
            canvas.stroke_rect(r, 0.0, &Stroke::new(Color::rgb(0, 120, 215), 1.0).dashed(vec![4.0, 4.0]));
        }
        // As alças da borda (quadradinhos brancos, como no Paint) e, arrastando uma, o
        // contorno do tamanho novo.
        if !ctx.design {
            for (_, h) in self.handles() {
                canvas.fill_rect(h, 0.0, &aylis_core::Brush::Solid(Color::rgb(255, 255, 255)));
                canvas.stroke_rect(h.inflate(-0.5), 0.0, &Stroke::new(Color::rgb(0x6E, 0x6E, 0x6E), 1.0));
            }
        }
        if let Some((_, (w, h))) = self.resizing {
            let r = RectF::new(0.5, 0.5, w as f32 * z - 1.0, h as f32 * z - 1.0);
            canvas.stroke_rect(r, 0.0, &Stroke::new(Color::rgb(0, 120, 215), 1.0).dashed(vec![3.0, 3.0]));
        }
        // A caixa do texto aberto: o texto como vai ficar (com o zoom), o contorno tracejado e
        // o cursor no fim.
        if let Some(tb) = &self.text_box {
            let mut style = self.text_style(tb.color);
            let lh = Self::text_line_height(&style.font) * z;
            style.font.size *= z;
            let lines: Vec<&str> = tb.text.split('\n').collect();
            let (x, y) = (tb.x as f32 * z, tb.y as f32 * z);
            // Com contorno: a imagem guardada, os mesmos pixels que o confirmar mistura (no
            // tamanho da imagem, esticada pelo zoom como os blocos). Sem contorno, ou sem o
            // desenho fora da tela (onde o texto nem vira pixel), o texto direto, sem contorno.
            let preview = if self.outline_px() > 0.0 { self.outlined_preview(ctx.ui, tb) } else { None };
            if let Some((image, w, h, m)) = preview {
                let dest = RectF::new((tb.x - m) as f32 * z, (tb.y - m) as f32 * z, w as f32 * z, h as f32 * z);
                canvas.draw_image(&image, RectF::new(0.0, 0.0, w as f32, h as f32), dest, 1.0);
            } else {
                for (i, line) in lines.iter().enumerate() {
                    let w = canvas.measure_text(line, &style).width + 8.0;
                    canvas.draw_text(line, RectF::new(x, y + i as f32 * lh, w, lh), &style);
                }
            }
            let last = lines.last().copied().unwrap_or("");
            let caret_x = x + canvas.measure_text(last, &style).width + 1.0;
            let caret_y = y + (lines.len() - 1) as f32 * lh;
            canvas.draw_line(PointF::new(caret_x, caret_y + 2.0), PointF::new(caret_x, caret_y + lh - 2.0), &Stroke::new(tb.color, 1.0));
            let area = self.text_box_area(|t, st| canvas.measure_text(t, st).width);
            if let Some(area) = area {
                canvas.stroke_rect(area, 0.0, &Stroke::new(ctx.theme.color("primary"), 1.0).dashed(vec![3.0, 3.0]));
            }
        }
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, e: &KeyEvent) {
        // A caixa do texto: apagar, quebrar a linha (Shift+Enter), confirmar (Enter) e
        // desistir (Esc).
        if e.key == Key::Escape && self.cancel_drag() {
            ctx.set_handled();
            ctx.repaint();
            return;
        }
        if let Some(tb) = &mut self.text_box {
            let done = match e.key {
                Key::Backspace => {
                    tb.text.pop();
                    true
                }
                Key::Enter if e.modifiers.shift => {
                    tb.text.push('\n');
                    true
                }
                Key::Enter => {
                    if self.commit_text(ctx.ui) {
                        ctx.fire("on_change", EventArgs::None);
                    }
                    true
                }
                Key::Escape => {
                    self.text_box = None;
                    *self.text_preview.get_mut() = None;
                    true
                }
                _ => false,
            };
            if done {
                ctx.set_handled();
                ctx.repaint();
            }
            return;
        }
        // Os atalhos de sempre: desfazer, refazer, selecionar tudo, copiar, recortar e colar
        // (pelos mesmos métodos do `invoke`).
        if e.modifiers.ctrl && !e.modifiers.alt && self.drag.is_none() {
            let method = match e.key {
                Key::Char('z') if e.modifiers.shift => "redo",
                Key::Char('z') => "undo",
                Key::Char('y') => "redo",
                Key::Char('a') => "select_all",
                Key::Char('c') => "copy",
                Key::Char('x') => "cut",
                Key::Char('v') => "paste",
                _ => return,
            };
            let changed = matches!(method, "undo" | "redo") && self.invoke(ctx, method, &[]).is_ok_and(|r| r == PropValue::Bool(true));
            if changed {
                ctx.fire("on_change", EventArgs::None);
            } else if !matches!(method, "undo" | "redo") {
                let _ = self.invoke(ctx, method, &[]);
            }
            ctx.set_handled();
            ctx.repaint();
            return;
        }
        if self.selection.is_none() || e.modifiers.ctrl || e.modifiers.alt {
            return;
        }
        let step = if e.modifiers.shift { 10 } else { 1 };
        let done = match e.key {
            Key::Left => self.move_selection(-step, 0),
            Key::Right => self.move_selection(step, 0),
            Key::Up => self.move_selection(0, -step),
            Key::Down => self.move_selection(0, step),
            Key::Delete => self.delete_selection(),
            Key::Escape | Key::Enter => {
                self.commit_selection();
                true
            }
            _ => false,
        };
        if done {
            ctx.set_handled();
            ctx.fire("on_change", EventArgs::None);
            ctx.repaint();
        }
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, e: &PointerEvent) {
        if !matches!(e.button, PointerButton::Primary | PointerButton::Secondary) {
            return;
        }
        // Uma alça da borda: redimensionar a imagem, com qualquer ferramenta.
        if let Some(edge) = self.edge_at(e.position).filter(|_| e.button == PointerButton::Primary) {
            self.resizing = Some((edge, (self.bitmap.width, self.bitmap.height)));
            ctx.repaint();
            return;
        }
        let p = self.to_image(e.position);
        // Um clique com a caixa do texto aberta confirma o que foi escrito.
        if self.commit_text(ctx.ui) {
            ctx.fire("on_change", EventArgs::None);
        }
        match self.tool {
            PaintTool::Text => {
                let inside = p.0 >= 0 && p.1 >= 0 && (p.0 as u32) < self.bitmap.width && (p.1 as u32) < self.bitmap.height;
                if inside {
                    let (color, _) = self.colors(e.button);
                    self.text_box = Some(TextBox { x: p.0, y: p.1, text: String::new(), color });
                }
                ctx.request_focus(ctx.id);
            }
            PaintTool::Picker => {
                if let Some(c) = self.bitmap.get(p.0, p.1) {
                    let c = Color::rgb(c.r, c.g, c.b);
                    let second = e.button == PointerButton::Secondary;
                    if second {
                        self.back_color = c;
                    } else {
                        self.color = c;
                    }
                    ctx.fire("on_pick", record_event(&ColorPick { color: c, secondary: second }));
                }
            }
            PaintTool::Fill => {
                let (fore, _) = self.colors(e.button);
                self.checkpoint();
                self.bitmap.flood(p.0, p.1, fore);
                if self.history.seal_changed(&self.bitmap) {
                    self.changed();
                    ctx.fire("on_change", EventArgs::None);
                }
            }
            PaintTool::Select => {
                // Dentro da seleção: pega para arrastar; fora: solta a anterior e começa outra.
                match &self.selection {
                    Some(sel) if sel.contains(p) => {
                        let grab = (p.0 - sel.x, p.1 - sel.y);
                        self.lift();
                        self.grab = Some(grab);
                    }
                    _ => {
                        self.commit_selection();
                        self.grab = None;
                    }
                }
                self.drag = Some((e.button, p, p));
                ctx.request_focus(ctx.id);
            }
            _ => {
                self.checkpoint();
                self.drag = Some((e.button, p, p));
                if !self.tool.is_shape() {
                    self.freehand(e.button, p, p);
                    self.stroke = vec![self.to_image_f(e.position)];
                }
            }
        }
        ctx.repaint();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, e: &PointerEvent) {
        let p = self.to_image(e.position);
        if let Some((edge, _)) = self.resizing {
            // O tamanho novo acompanha o mouse; o rodapé mostra o tamanho.
            let (w, h) = ((p.0.max(0) + 1) as u32, (p.1.max(0) + 1) as u32);
            let size = match edge {
                Edge::Right => (w, self.bitmap.height),
                Edge::Bottom => (self.bitmap.width, h),
                Edge::Corner => (w, h),
            };
            self.resizing = Some((edge, size));
            let cursor = PaintCursor { x: p.0 as i64, y: p.1 as i64, width: size.0 as i64, height: size.1 as i64, inside: true, resizing: true };
            ctx.fire("on_cursor", record_event(&cursor));
            ctx.repaint();
            return;
        }
        // Sobre uma alça, a seta de redimensionar; no resto, a cruz de desenhar.
        let cursor = match self.edge_at(e.position) {
            Some(Edge::Right) => CursorShape::ResizeHorizontal,
            Some(Edge::Bottom) => CursorShape::ResizeVertical,
            Some(Edge::Corner) => CursorShape::ResizeNwSe,
            None => CursorShape::Crosshair,
        };
        self.base.set_cursor(cursor);
        let (width, height) = (self.bitmap.width as i64, self.bitmap.height as i64);
        ctx.fire("on_cursor", record_event(&PaintCursor { x: p.0 as i64, y: p.1 as i64, width, height, inside: true, resizing: false }));
        let Some((button, start, _)) = self.drag else { return };
        if self.tool == PaintTool::Select {
            // Arrastando a seleção solta: só onde ela estava e onde ficou (numa imagem 4K, a
            // tela inteira a cada movimento custava ~35 ms no Skia, `medicoes/drag_4k.json`).
            if let (Some(g), Some(sel)) = (self.grab, &mut self.selection) {
                let before = (sel.x, sel.y, sel.w, sel.h);
                sel.x = p.0 - g.0;
                sel.y = p.1 - g.1;
                let after = (sel.x, sel.y, sel.w, sel.h);
                self.drag = Some((button, start, p));
                ctx.repaint_part(self.image_area(before).union(self.image_area(after)));
                return;
            }
            self.drag = Some((button, start, p));
        } else if self.tool.is_shape() {
            self.drag = Some((button, start, p));
        } else {
            // Mão livre: o pedaço novo do traço fica entre os pontos guardados e o novo (a
            // curva passa dentro deles), com a espessura do pincel em volta.
            let to = self.to_image_f(e.position);
            let (mut x0, mut y0, mut x1, mut y1) = (to.0, to.1, to.0, to.1);
            for &(x, y) in &self.stroke {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
            self.stroke_to(button, to);
            self.drag = Some((button, start, p));
            let r = self.size() * 2 + 4;
            let (ax, ay) = (x0.floor() as i32 - r, y0.floor() as i32 - r);
            ctx.repaint_part(self.image_area((ax, ay, x1.ceil() as i32 + r - ax + 1, y1.ceil() as i32 + r - ay + 1)));
            return;
        }
        ctx.repaint();
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, e: &PointerEvent) {
        if let Some((_, (w, h))) = self.resizing.take() {
            if (w, h) != (self.bitmap.width, self.bitmap.height) {
                self.resize_image(w, h);
                ctx.fire("on_change", EventArgs::None);
                ctx.invalidate();
            }
            // Soltou fora do controle: a saída já foi avisada durante o arrasto (o núcleo tira
            // o hover com a captura ativa), e o `on_cursor` do arrasto a desfez; avisa de novo.
            let b = self.base.bounds();
            if !RectF::new(0.0, 0.0, b.width, b.height).contains(e.position) {
                let (width, height) = (self.bitmap.width as i64, self.bitmap.height as i64);
                ctx.fire("on_cursor", record_event(&PaintCursor { width, height, ..Default::default() }));
            }
            ctx.repaint();
            return;
        }
        let Some((button, start, _)) = self.drag.take() else { return };
        if !self.tool.is_shape() && self.tool != PaintTool::Select {
            self.stroke_end(button);
        }
        if self.tool == PaintTool::Select {
            if self.grab.take().is_none() {
                // O retângulo puxado vira a seleção (dentro da imagem).
                let end = self.to_image(e.position);
                let (w, h) = (self.bitmap.width as i32, self.bitmap.height as i32);
                let (x0, y0) = (start.0.min(end.0).clamp(0, w), start.1.min(end.1).clamp(0, h));
                let (x1, y1) = ((start.0.max(end.0) + 1).clamp(0, w), (start.1.max(end.1) + 1).clamp(0, h));
                self.selection = (x1 - x0 > 1 && y1 - y0 > 1).then_some(Selection { x: x0, y: y0, w: x1 - x0, h: y1 - y0, floating: None });
            } else {
                ctx.fire("on_change", EventArgs::None);
            }
            ctx.repaint();
            return;
        }
        if self.tool.is_shape() {
            let end = self.to_image(e.position);
            self.shape(button, start, end).draw(&mut self.bitmap, (0, 0));
            *self.shape_preview.get_mut() = None;
            self.changed();
        }
        // O traço que não mudou nenhum pixel (fora da imagem, ou da cor que já estava) não é
        // um passo do desfazer nem uma mudança.
        if !self.history.seal_changed(&self.bitmap) {
            ctx.repaint();
            return;
        }
        ctx.fire("on_change", EventArgs::None);
        ctx.repaint();
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        let (width, height) = (self.bitmap.width as i64, self.bitmap.height as i64);
        ctx.fire("on_cursor", record_event(&PaintCursor { width, height, ..Default::default() }));
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| match args.get(i) {
            Some(PropValue::String(s)) => Ok(s.clone()),
            _ => Err(format!("{method}: falta o arquivo")),
        };
        let number = |i: usize, default: u32| args.get(i).and_then(|v| v.to_i64().ok()).map_or(default, |n| n.clamp(1, 8192) as u32);
        let result = match method {
            "undo" => PropValue::Bool(self.undo()),
            "redo" => PropValue::Bool(self.redo()),
            "can_undo" => return Ok(PropValue::Bool(self.can_undo())),
            "can_redo" => return Ok(PropValue::Bool(self.can_redo())),
            "size" => {
                let size = ImageSize { width: self.bitmap.width, height: self.bitmap.height };
                return Ok(PropValue::String(serde_json::to_string(&size).unwrap_or_default()));
            }
            // Um resumo dos pixels (FNV-1a): duas imagens iguais dão o mesmo texto.
            "checksum" => {
                let b = self.composited();
                let hash = b.pixels.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
                return Ok(PropValue::String(format!("{}x{}:{hash:016x}", b.width, b.height)));
            }
            "clear" => {
                self.new_image(self.bitmap.width, self.bitmap.height);
                PropValue::Bool(true)
            }
            "resize" => {
                let (w, h) = (number(0, self.bitmap.width), number(1, self.bitmap.height));
                self.resize_image(w, h);
                PropValue::Bool(true)
            }
            "new" => {
                let (w, h) = (number(0, self.bitmap.width), number(1, self.bitmap.height));
                self.new_image(w, h);
                PropValue::Bool(true)
            }
            "open" => {
                self.open(&text(0)?)?;
                PropValue::Bool(true)
            }
            "save" => {
                self.save(&text(0)?)?;
                return Ok(PropValue::Bool(true));
            }
            "select_all" => {
                self.select_all();
                PropValue::Bool(true)
            }
            "has_selection" => return Ok(PropValue::Bool(self.has_selection())),
            "copy" => return Ok(PropValue::Bool(self.copy_selection(ctx.ui))),
            "cut" => {
                let ok = self.copy_selection(ctx.ui) && self.delete_selection();
                if ok {
                    ctx.fire("on_change", EventArgs::None);
                }
                PropValue::Bool(ok)
            }
            "paste" => {
                let ok = self.paste(ctx.ui);
                if ok {
                    ctx.fire("on_change", EventArgs::None);
                }
                PropValue::Bool(ok)
            }
            "delete" => {
                let ok = self.delete_selection();
                if ok {
                    ctx.fire("on_change", EventArgs::None);
                }
                PropValue::Bool(ok)
            }
            "deselect" => {
                self.commit_selection();
                PropValue::Bool(true)
            }
            "draw_text" => {
                let at = |i: usize| args.get(i).and_then(|v| v.to_i64().ok()).unwrap_or(0) as i32;
                let content = match args.get(2) {
                    Some(PropValue::String(s)) => s.clone(),
                    _ => return Err("draw_text: falta o texto".into()),
                };
                let ok = self.draw_text_at(ctx.ui, at(0), at(1), &content, self.color);
                if ok {
                    ctx.fire("on_change", EventArgs::None);
                }
                PropValue::Bool(ok)
            }
            "commit_text" => {
                let ok = self.commit_text(ctx.ui);
                if ok {
                    ctx.fire("on_change", EventArgs::None);
                }
                PropValue::Bool(ok)
            }
            _ => return Err(format!("PaintCanvas não tem o método '{method}'")),
        };
        ctx.invalidate();
        ctx.repaint();
        Ok(result)
    }
}
