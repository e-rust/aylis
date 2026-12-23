//! As barras do sistema no celular (a de status e a de navegação), pedidas pelo componente
//! `SystemBars` (decidido em 14/11). O `Ui` guarda o pedido e a plataforma aplica: o Android
//! escolhe os ícones e esconde; o iOS escolhe a cor dos ícones e esconde (a cor da barra no iOS
//! é o que o app desenha por baixo dela: a faixa que o núcleo pinta, [`Ui::paints_status_strip`],
//! e a da barra de início, só com a cor de navegação pedida, [`Ui::set_home_strip`]);
//! no Android o núcleo pinta as duas faixas ([`Ui::set_navigation_strip`]: a superfície do app
//! cobre o fundo das barras, e o 15+ ainda ignora a cor delas); o navegador põe a cor na
//! `theme-color` da página. Sem pedido, a plataforma faz o de sempre (no Android, as barras com
//! o fundo do form principal).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::color::Color;
use crate::ui::Ui;

/// A cor dos ícones da barra (relógio, bateria).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarIcons {
    /// Pela claridade da cor da barra (escuros sobre fundo claro).
    #[default]
    Auto,
    /// Ícones claros (para barra escura).
    Light,
    /// Ícones escuros (para barra clara).
    Dark,
}

impl crate::prop::PropEnum for BarIcons {
    const NAMES: &'static [&'static str] = &["auto", "light", "dark"];
    fn from_index(i: usize) -> Option<Self> {
        [BarIcons::Auto, BarIcons::Light, BarIcons::Dark].get(i).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O que o app pede às barras (sem cor: a do fundo do form, como sem pedido).
#[derive(Clone, Debug, PartialEq)]
pub struct SystemBarsStyle {
    pub status_color: Option<Color>,
    /// Sem cor: a da barra de status.
    pub navigation_color: Option<Color>,
    pub icons: BarIcons,
    pub status_visible: bool,
    pub navigation_visible: bool,
}

impl Default for SystemBarsStyle {
    fn default() -> Self {
        Self { status_color: None, navigation_color: None, icons: BarIcons::Auto, status_visible: true, navigation_visible: true }
    }
}

impl SystemBarsStyle {
    /// Os ícones escuros (para uma barra de cor `background`)?
    pub fn dark_icons(&self, background: Color) -> bool {
        match self.icons {
            BarIcons::Dark => true,
            BarIcons::Light => false,
            BarIcons::Auto => 0.299 * background.r as f32 + 0.587 * background.g as f32 + 0.114 * background.b as f32 > 140.0,
        }
    }
}

/// A plataforma tem barras que o app escolhe (o Android, o iOS, o navegador).
static AVAILABLE: AtomicBool = AtomicBool::new(false);

/// A plataforma diz que aplica o pedido das barras (o `available` do `SystemBars`).
pub fn set_available(available: bool) {
    AVAILABLE.store(available, Ordering::Relaxed);
}

/// As barras do sistema aplicam o pedido nesta plataforma.
pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

impl Ui {
    /// O pedido das barras (o `SystemBars`; o último aplicado vale para o app todo).
    pub fn set_system_bars(&mut self, style: Option<SystemBarsStyle>) {
        if self.system_bars != style {
            self.system_bars = style;
            self.system_bars_version += 1;
            self.request_repaint();
        }
    }

    /// O pedido das barras, se houver.
    pub fn system_bars(&self) -> Option<&SystemBarsStyle> {
        self.system_bars.as_ref()
    }

    /// Muda a cada pedido novo: a plataforma aplica quando muda.
    pub fn system_bars_version(&self) -> u64 {
        self.system_bars_version
    }

    /// Onde a barra de status não tem cor própria (o iOS, o Android), o núcleo pinta a faixa
    /// dela (a área segura de cima de cada form da pilha) com a cor pedida.
    pub fn set_paints_status_strip(&mut self, paints: bool) {
        if self.paints_status_strip != paints {
            self.paints_status_strip = paints;
            self.request_repaint();
        }
    }

    pub fn paints_status_strip(&self) -> bool {
        self.paints_status_strip
    }

    /// Onde a barra de navegação não tem cor própria (o Android), a espessura dela em cada
    /// borda da tela (embaixo em pé; de um lado deitado, com os três botões): o núcleo
    /// pinta ali a cor pedida (sem cor de navegação, a de status). `None`: não pinta.
    pub fn set_navigation_strip(&mut self, edges: Option<crate::geometry::Bounds>) {
        if self.navigation_strip != edges {
            self.navigation_strip = edges;
            self.request_repaint();
        }
    }

    pub fn navigation_strip(&self) -> Option<crate::geometry::Bounds> {
        self.navigation_strip
    }

    /// iOS: a altura da área da barra de início, embaixo (0: não há), sem o teclado. Não é uma
    /// barra: o app a deixa com o fundo do form, e o núcleo só a pinta com a cor de navegação
    /// pedida (a de status não vale para ela).
    pub fn set_home_strip(&mut self, height: f32) {
        if self.home_strip != height {
            self.home_strip = height;
            self.request_repaint();
        }
    }

    pub fn home_strip(&self) -> f32 {
        self.home_strip
    }

    /// As faixas das barras a pintar por cima de `root` (nas coordenadas dele), com a cor: a
    /// de status em cima e a de navegação nas bordas dela. Cor sem alfa não pinta.
    pub(crate) fn bar_strips(&self, root: crate::component::ComponentId) -> Vec<(crate::geometry::RectF, Color)> {
        let mut out = Vec::new();
        if !self.paints_status_strip && self.navigation_strip.is_none() && self.home_strip <= 0.0 {
            return out;
        }
        // O principal e os forms empilhados por cima dele, cada um com a tela toda; o que não
        // chega às barras (sem área segura, como um diálogo) não tem faixa.
        // O que deixa ver o de baixo também não: a faixa é a do form de baixo.
        if self.is_overlay_form(root) {
            return out;
        }
        let main = self.main_form() == Some(root);
        if !main && !(self.is_open(root) && self.cb(root).is_some_and(|cb| cb.safe_area != crate::geometry::Bounds::default())) {
            return out;
        }
        let (Some(style), Some(cb)) = (self.system_bars.as_ref(), self.cb(root)) else { return out };
        let (width, height) = (cb.bounds().width, cb.bounds().height);
        let visible = |c: &Option<Color>| c.filter(|c| c.a > 0);
        let status = visible(&style.status_color).filter(|_| style.status_visible && self.paints_status_strip);
        let top = cb.safe_area.top;
        if let Some(color) = status.filter(|_| top > 0.0) {
            out.push((crate::geometry::RectF::new(0.0, 0.0, width, top), color));
        }
        if let Some(color) = visible(&style.navigation_color).filter(|_| style.navigation_visible && self.home_strip > 0.0) {
            out.push((crate::geometry::RectF::new(0.0, height - self.home_strip, width, self.home_strip), color));
        }
        let navigation = visible(&style.navigation_color.or(style.status_color)).filter(|_| style.navigation_visible);
        if let (Some(color), Some(e)) = (navigation, self.navigation_strip) {
            let below = if status.is_some() { top } else { 0.0 };
            let side = (height - below - e.bottom).max(0.0);
            for rect in [
                crate::geometry::RectF::new(0.0, height - e.bottom, width, e.bottom),
                crate::geometry::RectF::new(0.0, below, e.left, side),
                crate::geometry::RectF::new(width - e.right, below, e.right, side),
            ] {
                if rect.width > 0.0 && rect.height > 0.0 {
                    out.push((rect, color));
                }
            }
        }
        out
    }
}
