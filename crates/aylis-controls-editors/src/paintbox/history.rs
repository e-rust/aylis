//! O desfazer do [`PaintCanvas`](super::PaintCanvas): cada passo guarda só os blocos que mudaram,
//! e não a imagem inteira (20 traços numa imagem 4K custavam 663 MB). Enquanto um passo está em
//! andamento há uma cópia inteira da imagem de antes; ao fechar o passo, ela vira os blocos.

use super::{Bitmap, UNDO_LIMIT};

/// O lado dos blocos guardados, em pixels.
const BLOCK: u32 = 64;

/// Os pixels de um bloco; o de uma cor só (o fundo, a área do balde) guarda só ela.
enum Pixels {
    Solid([u8; 4]),
    Full(Box<[u8]>),
}

/// Um passo: o que pôr de volta na imagem.
struct Step {
    width: u32,
    height: u32,
    blocks: Vec<(u32, Pixels)>,
}

/// O lugar do bloco `index` numa imagem de `width` × `height`: x, y, largura e altura.
fn place(index: u32, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let cols = width.div_ceil(BLOCK);
    let (x, y) = (index % cols * BLOCK, index / cols * BLOCK);
    (x, y, BLOCK.min(width - x), BLOCK.min(height - y))
}

fn row(b: &Bitmap, x: u32, y: u32, w: u32) -> std::ops::Range<usize> {
    let start = (y as usize * b.width as usize + x as usize) * 4;
    start..start + w as usize * 4
}

fn grab(b: &Bitmap, index: u32) -> Pixels {
    let (x, y, w, h) = place(index, b.width, b.height);
    let start = row(b, x, y, 1).start;
    let first = [b.pixels[start], b.pixels[start + 1], b.pixels[start + 2], b.pixels[start + 3]];
    if (y..y + h).all(|yy| b.pixels[row(b, x, yy, w)].chunks_exact(4).all(|p| p == first)) {
        return Pixels::Solid(first);
    }
    Pixels::Full(b.rows(x, y, w, h).into_boxed_slice())
}

fn put(b: &mut Bitmap, index: u32, pixels: &Pixels) {
    let (x, y, w, h) = place(index, b.width, b.height);
    for yy in 0..h {
        let range = row(b, x, y + yy, w);
        let line = &mut b.pixels[range];
        match pixels {
            Pixels::Solid(c) => line.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(c)),
            Pixels::Full(all) => {
                let start = (yy * w) as usize * 4;
                line.copy_from_slice(&all[start..start + line.len()]);
            }
        }
    }
}

impl Step {
    /// Os blocos de `old` que faltam para voltar de `new` a ele (de outro tamanho, todos).
    fn between(old: &Bitmap, new: &Bitmap) -> Self {
        let (width, height) = (old.width, old.height);
        let resized = (width, height) != (new.width, new.height);
        let changed = |i: &u32| {
            let (x, y, w, h) = place(*i, width, height);
            resized || (y..y + h).any(|yy| old.pixels[row(old, x, yy, w)] != new.pixels[row(new, x, yy, w)])
        };
        let count = width.div_ceil(BLOCK) * height.div_ceil(BLOCK);
        Self { width, height, blocks: (0..count).filter(changed).map(|i| (i, grab(old, i))).collect() }
    }

    /// Põe os blocos na imagem e devolve o passo contrário.
    fn apply(self, bitmap: &mut Bitmap) -> Self {
        let (width, height) = (bitmap.width, bitmap.height);
        if (width, height) == (self.width, self.height) {
            let blocks = self.blocks.into_iter().map(|(i, new)| {
                let old = grab(bitmap, i);
                put(bitmap, i, &new);
                (i, old)
            });
            return Self { width, height, blocks: blocks.collect() };
        }
        let mut target = Bitmap { width: self.width, height: self.height, pixels: vec![0; self.width as usize * self.height as usize * 4] };
        for (i, pixels) in &self.blocks {
            put(&mut target, *i, pixels);
        }
        let back = Self::between(bitmap, &target);
        *bitmap = target;
        back
    }

    fn bytes(&self) -> usize {
        self.blocks.iter().map(|(_, p)| std::mem::size_of::<(u32, Pixels)>() + if let Pixels::Full(all) = p { all.len() } else { 0 }).sum()
    }
}

#[derive(Default)]
pub(super) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// A imagem de antes do passo em andamento e o refazer que ele descartou (volta se nada mudar).
    pending: Option<(Bitmap, Vec<Step>)>,
}

impl History {
    /// Começa um passo: guarda a imagem como está.
    pub fn begin(&mut self, bitmap: &Bitmap) {
        self.seal(bitmap);
        self.pending = Some((bitmap.clone(), std::mem::take(&mut self.redo)));
        if self.undo.len() >= UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    pub fn is_open(&self) -> bool {
        self.pending.is_some()
    }

    /// Fecha o passo em andamento: da imagem de antes ficam só os blocos que mudaram.
    pub fn seal(&mut self, bitmap: &Bitmap) {
        if let Some((before, _)) = self.pending.take() {
            self.undo.push(Step::between(&before, bitmap));
        }
    }

    /// Fecha o passo do traço; sem pixel mudado, ele não conta e o refazer volta (`false`).
    pub fn seal_changed(&mut self, bitmap: &Bitmap) -> bool {
        if self.pending.as_ref().is_some_and(|(before, _)| before == bitmap) {
            self.forget();
            return false;
        }
        self.seal(bitmap);
        true
    }

    /// Desiste do passo em andamento (que ainda não mudou a imagem).
    pub fn forget(&mut self) {
        if let Some((_, redo)) = self.pending.take() {
            self.redo = redo;
        }
    }

    pub fn can_undo(&self) -> bool {
        self.pending.is_some() || !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, bitmap: &mut Bitmap) -> bool {
        self.seal(bitmap);
        let Some(step) = self.undo.pop() else { return false };
        self.redo.push(step.apply(bitmap));
        true
    }

    pub fn redo(&mut self, bitmap: &mut Bitmap) -> bool {
        self.seal(bitmap);
        let Some(step) = self.redo.pop() else { return false };
        self.undo.push(step.apply(bitmap));
        true
    }

    /// Quantos bytes de pixels o desfazer e o refazer guardam.
    pub fn bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Step::bytes).sum::<usize>() + self.pending.as_ref().map_or(0, |(b, _)| b.pixels.len())
    }
}
