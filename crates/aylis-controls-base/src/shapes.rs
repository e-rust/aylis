//! Formas geométricas (elipse, círculo, linha, pizza, arco, caminho...),
//! com preenchimento, borda e clique/hover que acertam a figura, não o
//! retângulo em volta: um clique no canto de um círculo passa para o que está embaixo.
//!
//! Cada forma monta o seu [`Path`] no retângulo do controle; o mesmo caminho é pintado e
//! usado no teste de clique ([`Component::contains_point`]). A rotação do controle vale
//! para todas (`rotation`).

use aylis_core::{Brush, Canvas, Color, Component, PaintCtx, Path, PointF, PropEnum, RectF, SizeF, Stroke, properties};

use crate::leaf_control;

/// Folga do clique em formas só de traço (linha, arco), em pixels.
const TOUCH: f32 = 4.0;

/// Pinta o caminho com o preenchimento (se `closed`) e a borda da forma.
fn paint_shape(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, path: &Path, closed: bool, fill: Option<Color>, stroke: Option<Color>, width: f32) {
    if closed {
        let fill = fill.unwrap_or_else(|| ctx.theme.color("primary"));
        if !fill.is_transparent() {
            canvas.fill_path(path, &Brush::Solid(fill));
        }
    }
    // Sem preenchimento (linha, arco), o traço usa a cor do texto do tema por padrão.
    let stroke = if closed { stroke } else { Some(stroke.unwrap_or_else(|| ctx.theme.color("text"))) };
    if let Some(color) = stroke.filter(|c| !c.is_transparent()) {
        if width > 0.0 {
            canvas.stroke_path(path, &Stroke::new(color, width));
        }
    }
}

/// O ponto acerta a figura: dentro do preenchimento (se fechada) ou perto do traço.
fn hit_shape(path: &Path, p: PointF, closed: bool, width: f32) -> bool {
    (closed && path.contains(p)) || path.distance_to(p) <= width / 2.0 + if closed { 0.5 } else { TOUCH }
}

fn local(size: SizeF) -> RectF {
    RectF::new(0.0, 0.0, size.width, size.height)
}

/// Ponto da elipse inscrita em `r` no ângulo `deg` (0 = em cima, sentido horário).
fn on_ellipse(r: RectF, deg: f32) -> PointF {
    let a = (deg - 90.0).to_radians();
    let c = r.center();
    PointF::new(c.x + r.width / 2.0 * a.cos(), c.y + r.height / 2.0 * a.sin())
}

/// As propriedades e o comportamento comuns: preenchimento, borda e o teste de clique.
macro_rules! shape {
    ($ty:ident, $name:literal, closed: $closed:expr, { $( $field:ident : $fty:ty $( as $kind:ident )? $( [ $( $lim:tt )* ] )? => $cat:literal ),* $(,)? }) => {
        shape!(@class $ty, $name, $closed, {
            fill: Option<Color> => "Appearance",
            stroke: Option<Color> => "Appearance",
            stroke_width: f32 [min(0.0), max(1000.0)] => "Appearance",
            $( $field: $fty $( as $kind )? $( [ $( $lim )* ] )? => $cat ),*
        });
    };
    // A forma aberta (a linha, o arco) não tem o que preencher: o `fill` sai do Object Inspector e
    // do JSON gravado, e o form ou o código que o tem continua abrindo (sem efeito, como antes).
    ($ty:ident, $name:literal, open, { $( $field:ident : $fty:ty $( as $kind:ident )? $( [ $( $lim:tt )* ] )? => $cat:literal ),* $(,)? }) => {
        shape!(@class $ty, $name, |_: &$ty| false, {
            stroke: Option<Color> => "Appearance",
            stroke_width: f32 [min(0.0), max(1000.0)] => "Appearance",
            $( $field: $fty $( as $kind )? $( [ $( $lim )* ] )? => $cat ),*;
            computed: fill: Option<Color> => unused_fill / set_unused_fill
        });

        impl $ty {
            fn unused_fill(&self) -> Option<Color> {
                self.fill
            }

            fn set_unused_fill(&mut self, fill: Option<Color>) {
                self.fill = fill;
            }
        }
    };
    (@class $ty:ident, $name:literal, $closed:expr, { $( $props:tt )* }) => {
        impl Component for $ty {
            leaf_control!($name);

            properties! { $( $props )* }

            fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
                let closed: bool = $closed(self);
                paint_shape(canvas, ctx, &self.path(ctx.rect), closed, self.fill, self.stroke, self.stroke_width);
            }

            fn contains_point(&self, p: PointF, size: SizeF) -> bool {
                let closed: bool = $closed(self);
                hit_shape(&self.path(local(size)), p, closed, self.stroke_width)
            }
        }
    };
}

// ---------------------------------------------------------------------------
// Ellipse / Circle

/// Elipse que ocupa o controle.
pub struct Ellipse {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor da borda; vazio: sem borda.
    pub stroke: Option<Color>,
    /// A espessura da borda, em pontos; 0: sem borda.
    pub stroke_width: f32,
}

impl Default for Ellipse {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(120.0, 80.0), fill: None, stroke: None, stroke_width: 1.0 }
    }
}

impl Ellipse {
    fn path(&self, r: RectF) -> Path {
        let mut p = Path::new();
        p.ellipse(r);
        p
    }
}

shape!(Ellipse, "Ellipse", closed: |_: &Ellipse| true, {});

/// Círculo: o maior que cabe, no centro do controle.
pub struct Circle {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor da borda; vazio: sem borda.
    pub stroke: Option<Color>,
    /// A espessura da borda, em pontos; 0: sem borda.
    pub stroke_width: f32,
}

impl Default for Circle {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(80.0, 80.0), fill: None, stroke: None, stroke_width: 1.0 }
    }
}

impl Circle {
    fn path(&self, r: RectF) -> Path {
        let side = r.width.min(r.height);
        let c = r.center();
        let mut p = Path::new();
        p.ellipse(RectF::new(c.x - side / 2.0, c.y - side / 2.0, side, side));
        p
    }
}

shape!(Circle, "Circle", closed: |_: &Circle| true, {});

// ---------------------------------------------------------------------------
// Line

/// Para onde a linha vai dentro do controle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineDirection {
    /// Do canto de cima à esquerda ao de baixo à direita.
    #[default]
    Down,
    /// Do canto de baixo à esquerda ao de cima à direita.
    Up,
    /// No meio, na horizontal.
    Horizontal,
    /// No meio, na vertical.
    Vertical,
}

impl PropEnum for LineDirection {
    const NAMES: &'static [&'static str] = &["down", "up", "horizontal", "vertical"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Down, Self::Up, Self::Horizontal, Self::Vertical].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Uma linha reta; o clique acerta perto dela (`stroke_width` mais uma folga).
pub struct Line {
    pub base: aylis_core::ControlBase,
    /// Sem efeito: a linha não tem o que preencher (a cor dela é o `stroke`).
    pub fill: Option<Color>,
    /// A cor da linha; vazio: a cor do texto do tema.
    pub stroke: Option<Color>,
    /// A espessura da linha, em pontos.
    pub stroke_width: f32,
    /// Para onde a linha vai no controle: `down` e `up` nas diagonais, `horizontal` e
    /// `vertical` pelo meio.
    pub direction: LineDirection,
}

impl Default for Line {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(120.0, 40.0), fill: None, stroke: None, stroke_width: 2.0, direction: LineDirection::Down }
    }
}

impl Line {
    fn path(&self, r: RectF) -> Path {
        let (a, b) = match self.direction {
            LineDirection::Down => (PointF::new(r.x, r.y), PointF::new(r.right(), r.bottom())),
            LineDirection::Up => (PointF::new(r.x, r.bottom()), PointF::new(r.right(), r.y)),
            LineDirection::Horizontal => (PointF::new(r.x, r.center().y), PointF::new(r.right(), r.center().y)),
            LineDirection::Vertical => (PointF::new(r.center().x, r.y), PointF::new(r.center().x, r.bottom())),
        };
        let mut p = Path::new();
        p.move_to(a.x, a.y).line_to(b.x, b.y);
        p
    }
}

shape!(Line, "Line", open, { direction: LineDirection => "Appearance" });

// ---------------------------------------------------------------------------
// Polygon / Star

/// Polígono regular de `sides` lados, ou os pontos de `points` (`"0.5,0 1,1 0,1"`, de 0 a 1
/// na largura e na altura do controle).
pub struct Polygon {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor da borda; vazio: sem borda.
    pub stroke: Option<Color>,
    /// A espessura da borda, em pontos; 0: sem borda.
    pub stroke_width: f32,
    /// Quantos lados tem o polígono regular (no mínimo 3); vale sem `points`.
    pub sides: u32,
    /// Os pontos da figura (`"0.5,0 1,1 0,1"`, de 0 a 1 na largura e na altura); vazio ou
    /// menos de três: o polígono regular de `sides` lados.
    pub points: String,
}

impl Default for Polygon {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(100.0, 100.0), fill: None, stroke: None, stroke_width: 1.0, sides: 6, points: String::new() }
    }
}

impl Polygon {
    /// Os pontos de `points`, se houver pelo menos três válidos.
    fn custom(&self, r: RectF) -> Option<Vec<PointF>> {
        let pts: Vec<PointF> = self
            .points
            .split_whitespace()
            .filter_map(|pair| {
                let (x, y) = pair.split_once(',')?;
                Some(PointF::new(r.x + x.trim().parse::<f32>().ok()? * r.width, r.y + y.trim().parse::<f32>().ok()? * r.height))
            })
            .collect();
        (pts.len() >= 3).then_some(pts)
    }

    fn path(&self, r: RectF) -> Path {
        let pts = self.custom(r).unwrap_or_else(|| {
            // Teto de lados: acima de mil, o polígono já é um círculo na tela (5 milhões
            // levavam meio segundo e centenas de MB por pintura).
            let n = self.sides.clamp(3, MAX_CORNERS);
            (0..n).map(|i| on_ellipse(r, 360.0 * i as f32 / n as f32)).collect()
        });
        let mut p = Path::new();
        p.polygon(&pts, true);
        p
    }
}

/// O máximo de lados do [`Polygon`] e de pontas da [`Star`].
const MAX_CORNERS: u32 = 1000;

shape!(Polygon, "Polygon", closed: |_: &Polygon| true, { sides: u32 [min(3.0), max(1000.0)] => "Appearance", points: String as PointList => "Appearance" });

/// Estrela de `points` pontas; `inner` é o raio de dentro em relação ao de fora (0 a 1).
pub struct Star {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor da borda; vazio: sem borda.
    pub stroke: Option<Color>,
    /// A espessura da borda, em pontos; 0: sem borda.
    pub stroke_width: f32,
    /// Quantas pontas tem a estrela (no mínimo 2).
    pub points: u32,
    /// O raio de dentro em relação ao de fora, de 0 a 1: menor, pontas mais finas.
    pub inner: f32,
}

impl Default for Star {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(100.0, 100.0), fill: None, stroke: None, stroke_width: 1.0, points: 5, inner: 0.45 }
    }
}

impl Star {
    fn path(&self, r: RectF) -> Path {
        let n = self.points.clamp(2, MAX_CORNERS / 2);
        let c = r.center();
        let inner = RectF::new(
            c.x - r.width / 2.0 * self.inner.clamp(0.05, 1.0),
            c.y - r.height / 2.0 * self.inner.clamp(0.05, 1.0),
            r.width * self.inner.clamp(0.05, 1.0),
            r.height * self.inner.clamp(0.05, 1.0),
        );
        let step = 180.0 / n as f32;
        let pts: Vec<PointF> = (0..n * 2).map(|i| on_ellipse(if i % 2 == 0 { r } else { inner }, step * i as f32)).collect();
        let mut p = Path::new();
        p.polygon(&pts, true);
        p
    }
}

shape!(Star, "Star", closed: |_: &Star| true, { points: u32 [min(2.0), max(500.0)] => "Appearance", inner: f32 [min(0.0), max(1.0)] => "Appearance" });

// ---------------------------------------------------------------------------
// Pie / Arc

/// Fatia de pizza da elipse do controle, de `start_angle` a `end_angle` (graus; 0 = em
/// cima, sentido horário, como num relógio).
pub struct Pie {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor da borda; vazio: sem borda.
    pub stroke: Option<Color>,
    /// A espessura da borda, em pontos; 0: sem borda.
    pub stroke_width: f32,
    /// Onde a fatia começa, em graus (0 = em cima, sentido horário).
    pub start_angle: f32,
    /// Onde a fatia termina, em graus (0 = em cima, sentido horário).
    pub end_angle: f32,
}

impl Default for Pie {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(100.0, 100.0), fill: None, stroke: None, stroke_width: 1.0, start_angle: 0.0, end_angle: 270.0 }
    }
}

/// O arco da elipse de `r` entre os ângulos (0 = em cima, horário).
fn arc_path(path: &mut Path, r: RectF, start: f32, end: f32) {
    let sweep = if end >= start { end - start } else { 360.0 - (start - end) };
    path.arc(r.center(), r.width / 2.0, r.height / 2.0, start - 90.0, sweep.min(360.0));
}

impl Pie {
    fn path(&self, r: RectF) -> Path {
        let c = r.center();
        let mut p = Path::new();
        p.move_to(c.x, c.y);
        arc_path(&mut p, r, self.start_angle, self.end_angle);
        p.close();
        p
    }
}

shape!(Pie, "Pie", closed: |_: &Pie| true, { start_angle: f32 as Angle [min(-3600.0), max(3600.0)] => "Appearance", end_angle: f32 as Angle [min(-3600.0), max(3600.0)] => "Appearance" });

/// Arco (só o traço) da elipse do controle, de `start_angle` a `end_angle`.
pub struct Arc {
    pub base: aylis_core::ControlBase,
    /// Sem efeito: o arco é só o traço (a cor dele é o `stroke`; a fatia cheia é o `Pie`).
    pub fill: Option<Color>,
    /// A cor do arco; vazio: a cor do texto do tema.
    pub stroke: Option<Color>,
    /// A espessura do arco, em pontos (o traço fica todo dentro do controle).
    pub stroke_width: f32,
    /// Onde o arco começa, em graus (0 = em cima, sentido horário).
    pub start_angle: f32,
    /// Onde o arco termina, em graus (0 = em cima, sentido horário).
    pub end_angle: f32,
}

impl Default for Arc {
    fn default() -> Self {
        Self { base: aylis_core::ControlBase::new(100.0, 100.0), fill: None, stroke: None, stroke_width: 4.0, start_angle: 0.0, end_angle: 270.0 }
    }
}

impl Arc {
    fn path(&self, r: RectF) -> Path {
        // O traço fica todo dentro do controle.
        let half = self.stroke_width / 2.0;
        let mut p = Path::new();
        arc_path(&mut p, RectF::new(r.x + half, r.y + half, (r.width - self.stroke_width).max(0.0), (r.height - self.stroke_width).max(0.0)), self.start_angle, self.end_angle);
        p
    }
}

shape!(Arc, "Arc", open, { start_angle: f32 as Angle [min(-3600.0), max(3600.0)] => "Appearance", end_angle: f32 as Angle [min(-3600.0), max(3600.0)] => "Appearance" });

// ---------------------------------------------------------------------------
// Path

/// O texto de um caminho SVG (o atributo `d`), conferido ao gravar: o `set_prop` recusa o que
/// não é um caminho (antes era aceito e não desenhava nada, sem aviso).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SvgPathData(pub String);

impl aylis_core::prop::PropType for SvgPathData {
    const KIND: aylis_core::PropKind = aylis_core::PropKind::String;
    fn to_value(&self) -> aylis_core::PropValue {
        aylis_core::PropValue::String(self.0.clone())
    }
    fn from_value(value: aylis_core::PropValue) -> aylis_core::Result<Self> {
        let text = value.to_str()?.to_string();
        if !text.trim().is_empty() && Path::from_svg(&text).is_none() {
            return Err(aylis_core::Error::InvalidValue { property: String::new(), message: aylis_core::messages::t("use um caminho SVG (o atributo d: M10 10 L90 10 Z)") });
        }
        Ok(Self(text))
    }
}

impl From<&str> for SvgPathData {
    fn from(text: &str) -> Self {
        Self(text.to_string())
    }
}

/// Um caminho SVG qualquer (`data`, o atributo `d`), esticado para o controle
/// (`keep_aspect`: sem distorcer, centralizado). Figuras abertas só levam o traço.
pub struct PathShape {
    pub base: aylis_core::ControlBase,
    pub fill: Option<Color>,
    /// A cor do traço; vazio: sem traço nas figuras fechadas e a cor do texto do tema nas
    /// abertas.
    pub stroke: Option<Color>,
    /// A espessura do traço, em pontos; 0: sem traço.
    pub stroke_width: f32,
    /// O caminho no formato SVG (o atributo `d`: `M12 21 C... Z`), esticado para o controle;
    /// com `Z` a figura é fechada e leva preenchimento. O que não é caminho é recusado.
    pub data: SvgPathData,
    /// Estica sem distorcer, centralizado; desligado, ocupa a largura e a altura do controle.
    pub keep_aspect: bool,
}

impl Default for PathShape {
    fn default() -> Self {
        Self {
            base: aylis_core::ControlBase::new(100.0, 100.0),
            fill: None,
            stroke: None,
            stroke_width: 1.0,
            // Um coração.
            data: "M12 21 C12 21 3 14 3 8.5 A4.5 4.5 0 0 1 12 6 A4.5 4.5 0 0 1 21 8.5 C21 14 12 21 12 21 Z".into(),
            keep_aspect: true,
        }
    }
}

impl PathShape {
    fn path(&self, r: RectF) -> Path {
        let Some(source) = Path::from_svg(&self.data.0) else { return Path::new() };
        let b = source.bounds();
        if b.width <= 0.0 && b.height <= 0.0 {
            return source;
        }
        let (mut sx, mut sy) = (r.width / b.width.max(f32::EPSILON), r.height / b.height.max(f32::EPSILON));
        if self.keep_aspect {
            let s = sx.min(sy);
            (sx, sy) = (s, s);
        }
        let (w, h) = (b.width * sx, b.height * sy);
        let (ox, oy) = (r.x + (r.width - w) / 2.0, r.y + (r.height - h) / 2.0);
        source.map_points(|p| PointF::new(ox + (p.x - b.x) * sx, oy + (p.y - b.y) * sy))
    }

    /// Fechada se alguma figura do caminho fecha (`Z`).
    fn closed(&self) -> bool {
        self.data.0.contains(['Z', 'z'])
    }
}

shape!(PathShape, "Path", closed: |s: &PathShape| s.closed(), { data: SvgPathData => "Appearance", keep_aspect: bool => "Appearance" });
