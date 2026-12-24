//! O que mudou de um quadro da tela para o outro, para quem transmite mandar só isso. Compara com
//! o quadro anterior em blocos, na memória: vale igual em todos os sistemas (só o Windows 11
//! recente diz as regiões na captura de um monitor ou janela, e o portal do Linux não diz).

/// Um retângulo do quadro, em pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangedRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// O lado do bloco comparado: o dos codificadores de vídeo (64), pequeno para uma letra digitada
/// não levar a linha inteira e grande para a lista ficar curta.
const BLOCK: usize = 64;

/// Compara cada quadro (BGRA, sem sobra na linha) com o anterior.
#[derive(Default)]
pub struct ChangeTracker {
    previous: Vec<u8>,
    size: (u32, u32),
    regions: Vec<ChangedRegion>,
}

impl ChangeTracker {
    /// O que mudou desde o quadro anterior; o primeiro, e o de outro tamanho, mudou inteiro. Vazio:
    /// nada mudou (só o cursor à parte, por exemplo).
    pub fn update(&mut self, width: u32, height: u32, pixels: &[u8]) -> &[ChangedRegion] {
        self.regions.clear();
        let stride = width as usize * 4;
        if stride == 0 || pixels.len() < stride * height as usize {
            return &self.regions;
        }
        let pixels = &pixels[..stride * height as usize];
        if self.size != (width, height) || self.previous.len() != pixels.len() {
            self.size = (width, height);
            self.previous.clear();
            self.previous.extend_from_slice(pixels);
            self.regions.push(ChangedRegion { x: 0, y: 0, width, height });
            return &self.regions;
        }
        let mut changed = vec![false; (width as usize).div_ceil(BLOCK)];
        // As regiões da faixa de cima, que a de baixo pode continuar.
        let mut above = 0..0;
        for (band, (new, old)) in pixels.chunks(stride * BLOCK).zip(self.previous.chunks_mut(stride * BLOCK)).enumerate() {
            changed.fill(false);
            for (new, old) in new.chunks_exact(stride).zip(old.chunks_exact_mut(stride)) {
                // A linha inteira de uma vez: quase todas são iguais.
                if new == old {
                    continue;
                }
                for ((new, old), changed) in new.chunks(BLOCK * 4).zip(old.chunks_mut(BLOCK * 4)).zip(&mut changed) {
                    if new != old {
                        *changed = true;
                        old.copy_from_slice(new);
                    }
                }
            }
            let y = (band * BLOCK) as u32;
            let band_height = (BLOCK as u32).min(height - y);
            let first = self.regions.len();
            let mut kept = Vec::new();
            let mut column = 0;
            while column < changed.len() {
                if !changed[column] {
                    column += 1;
                    continue;
                }
                let start = column;
                while column < changed.len() && changed[column] {
                    column += 1;
                }
                let x = (start * BLOCK) as u32;
                let run = ChangedRegion { x, y, width: ((column * BLOCK) as u32).min(width) - x, height: band_height };
                match above.clone().find(|&i| (self.regions[i].x, self.regions[i].width, self.regions[i].y + self.regions[i].height) == (run.x, run.width, y)) {
                    Some(i) => {
                        // Continua a de cima: vai para o fim, para a próxima faixa a achar.
                        kept.push(i);
                        self.regions.push(ChangedRegion { height: self.regions[i].height + band_height, ..self.regions[i] });
                    }
                    None => self.regions.push(run),
                }
            }
            for i in kept.iter().rev() {
                self.regions.remove(*i);
            }
            above = first - kept.len()..self.regions.len();
        }
        &self.regions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(x: u32, y: u32, width: u32, height: u32) -> ChangedRegion {
        ChangedRegion { x, y, width, height }
    }

    fn put(pixels: &mut [u8], width: usize, x: usize, y: usize) {
        pixels[(y * width + x) * 4] ^= 0xff;
    }

    #[test]
    fn only_what_changed_comes_out() {
        let (w, h) = (300usize, 200usize);
        let mut screen = vec![7u8; w * h * 4];
        let mut t = ChangeTracker::default();
        assert_eq!(t.update(300, 200, &screen), [region(0, 0, 300, 200)], "o primeiro, inteiro");
        assert_eq!(t.update(300, 200, &screen), [], "parada");
        put(&mut screen, w, 70, 3);
        assert_eq!(t.update(300, 200, &screen), [region(64, 0, 64, 64)]);
        assert_eq!(t.update(300, 200, &screen), [], "a mudança já foi contada");
        // Duas colunas que descem juntas e um bloco cortado na borda.
        for y in [0, 64, 128] {
            put(&mut screen, w, 10, y);
        }
        put(&mut screen, w, 70, 130);
        put(&mut screen, w, 299, 199);
        assert_eq!(t.update(300, 200, &screen), [region(0, 0, 64, 128), region(0, 128, 128, 64), region(256, 192, 44, 8)]);
        for y in [0, 64, 128, 192] {
            put(&mut screen, w, 0, y);
            put(&mut screen, w, 200, y);
        }
        assert_eq!(t.update(300, 200, &screen), [region(0, 0, 64, 200), region(192, 0, 64, 200)]);
        let small = vec![7u8; 100 * 50 * 4];
        assert_eq!(t.update(100, 50, &small), [region(0, 0, 100, 50)], "outro tamanho");
    }

    /// Pintar só as regiões por cima do quadro anterior dá o quadro novo.
    #[test]
    fn the_regions_rebuild_the_frame() {
        let (w, h) = (517usize, 333usize);
        let mut seed = 1u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as usize
        };
        let mut screen = vec![0u8; w * h * 4];
        let mut copy = screen.clone();
        let mut t = ChangeTracker::default();
        t.update(w as u32, h as u32, &screen);
        for _ in 0..40 {
            for _ in 0..random() % 12 {
                put(&mut screen, w, random() % w, random() % h);
            }
            for r in t.update(w as u32, h as u32, &screen) {
                for y in r.y..r.y + r.height {
                    let from = (y as usize * w + r.x as usize) * 4;
                    let to = from + r.width as usize * 4;
                    copy[from..to].copy_from_slice(&screen[from..to]);
                }
            }
            assert!(copy == screen);
        }
    }

    /// `cargo test --release -p aylis-media --lib screen_changes -- --ignored --nocapture`
    #[test]
    #[ignore = "medição"]
    fn cost_in_4k() {
        let (w, h) = (3840usize, 2160usize);
        let mut screen: Vec<u8> = (0..w * h * 4).map(|i| (i * 31 >> 7) as u8).collect();
        let mut t = ChangeTracker::default();
        t.update(w as u32, h as u32, &screen);
        for (name, every) in [("parada", 0), ("um bloco", h * w), ("tudo", 16)] {
            let mut best = f64::MAX;
            for _ in 0..20 {
                if every > 0 {
                    (0..w * h).step_by(every).for_each(|i| screen[i * 4] ^= 0xff);
                }
                let start = std::time::Instant::now();
                std::hint::black_box(t.update(w as u32, h as u32, &screen));
                best = best.min(start.elapsed().as_secs_f64() * 1000.0);
            }
            println!("4K, {name}: {best:.2} ms");
        }
    }
}
