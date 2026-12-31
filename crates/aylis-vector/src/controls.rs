//! Os componentes: `Lottie` (animação) e `Svg` (imagem vetorial).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use aylis_core::messages::tf;
use aylis_core::prop::PropType;
use aylis_core::{Canvas, Color, Component, ControlBase, ImageFit, PaintCtx, PropInfo, PropKind, PropValue, RectF, SizeF, Stroke, properties};

use crate::geom::Affine;
use crate::lottie::Animation;
use crate::svg::SvgImage;

/// `class_name`, `control` e `control_mut` de um controle com `base`.
macro_rules! leaf_control {
    ($name:literal) => {
        fn class_name(&self) -> &'static str {
            $name
        }

        fn control(&self) -> Option<&ControlBase> {
            Some(&self.base)
        }

        fn control_mut(&mut self) -> Option<&mut ControlBase> {
            Some(&mut self.base)
        }
    };
}

/// `"pacote:nome"` vira `assets/lottie/<pacote>/<nome>.json` (as animações que a IDE
/// copia para o projeto); o resto é um caminho dentro do projeto.
pub fn lottie_path(source: &str) -> String {
    match source.split_once(':') {
        Some((pack, name)) if !pack.is_empty() && !name.contains('/') && !source.contains('/') => {
            format!("assets/lottie/{pack}/{name}.json")
        }
        _ => source.to_string(),
    }
}

/// O retângulo (na tela) da área `content` encaixada em `r` com `fit`.
fn fit_rect(fit: ImageFit, content: SizeF, r: RectF) -> RectF {
    let (src, dest) = fit.place(content, r);
    let m = Affine::rect_to_rect(src, dest);
    let a = m.apply(aylis_core::PointF::new(0.0, 0.0));
    let b = m.apply(aylis_core::PointF::new(content.width, content.height));
    RectF::new(a.x, a.y, b.x - a.x, b.y - a.y)
}

fn placeholder(canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
    if ctx.design {
        let color = ctx.theme.color("text_muted").with_opacity(0.6);
        canvas.stroke_rect(ctx.rect.inflate(-0.5), 4.0, &Stroke::new(color, 1.0).dashed(vec![4.0, 3.0]));
    }
}

// ===========================================================================
// Lottie
// ===========================================================================

/// Animação Lottie (o JSON do After Effects/Bodymovin). Desenha
/// vetor: nítida em qualquer tamanho, em qualquer renderizador.
///
/// - `source`: `"noto:fogo"` (pacote de animações da IDE; o app leva só as citadas) ou um
///   caminho no projeto (`assets/lottie/carregando.json`);
/// - `playing`, `repeat`, `speed` (1 = normal) e `position` (segundos; onde fica parada);
///   desligar o `playing` deixa a animação onde estava (a `position` passa a ser esse ponto);
/// - sem `repeat`, no fim a animação para no último quadro: o `playing` desliga, a `position`
///   fica na duração e o `on_end` avisa;
/// - `on_error`: a `source` não existe no projeto, não é um Lottie ou não tem camadas (uma vez
///   por `source`; não sai no designer);
/// - pelo código: [`Lottie::set_animation`] com uma [`Animation`] lida de qualquer lugar.
pub struct Lottie {
    pub base: ControlBase,
    /// A animação: `"noto:fogo"` (do pacote de animações da IDE) ou um caminho no projeto
    /// (`assets/lottie/carregando.json`).
    pub source: String,
    /// A animação anda; desligado, fica parada na `position`.
    pub playing: bool,
    /// Recomeça ao chegar ao fim; desligado, toca uma vez e para no último quadro.
    pub repeat: bool,
    /// Velocidade (1 = normal, 2 = o dobro).
    pub speed: f32,
    /// O ponto da animação, em segundos: onde ela fica parada e de onde começa a tocar.
    pub position: f32,
    /// Como a animação ocupa o controle: caber inteira, cobrir, esticar...
    pub fit: ImageFit,
    animation: Option<Rc<Animation>>,
    loaded: RefCell<Option<(String, Option<Rc<Animation>>)>>,
    /// O instante (relógio da pintura) que corresponde ao começo da animação.
    started: Cell<Option<f64>>,
    /// O fim (sem `repeat`) já foi avisado à fila: o `on_end` sai uma vez.
    ending: Cell<bool>,
}

impl Default for Lottie {
    fn default() -> Self {
        let mut base = ControlBase::new(96.0, 96.0);
        base.set_hit_test(false);
        Self {
            base,
            source: String::new(),
            playing: true,
            repeat: true,
            speed: 1.0,
            position: 0.0,
            fit: ImageFit::Contain,
            animation: None,
            loaded: RefCell::new(None),
            started: Cell::new(None),
            ending: Cell::new(false),
        }
    }
}

impl Lottie {
    pub fn new(source: impl Into<String>) -> Self {
        Self { source: source.into(), ..Default::default() }
    }

    /// Usa uma animação lida pelo código (vale mais que `source`).
    pub fn set_animation(&mut self, animation: Option<Animation>) {
        self.animation = animation.map(Rc::new);
        self.started.set(None);
        self.ending.set(false);
    }

    /// Lê o JSON e usa a animação.
    pub fn load_json(&mut self, json: &[u8]) -> Result<(), String> {
        self.set_animation(Some(Animation::parse(json)?));
        Ok(())
    }

    pub fn play(&mut self) {
        self.playing = true;
        self.started.set(None);
        self.ending.set(false);
    }

    /// Para onde está (continua dali com `play`).
    pub fn pause(&mut self, now: f64) {
        if let Some(start) = self.started.get() {
            self.position = ((now - start) as f32) * self.speed;
        }
        self.playing = false;
        self.started.set(None);
    }

    /// Para e volta ao começo.
    pub fn stop(&mut self) {
        self.playing = false;
        self.position = 0.0;
        self.started.set(None);
    }

    fn sync(&mut self, name: &str) {
        // O `playing` fica para o `property_changed`, que sabe a hora (para parar onde está).
        if matches!(name, "position" | "speed" | "source") {
            self.started.set(None);
            self.ending.set(false);
        }
    }

    /// A duração da animação já lida (0 sem animação).
    fn known_duration(&self) -> f32 {
        let loaded = self.loaded.borrow();
        self.animation.as_ref().or_else(|| loaded.as_ref().and_then(|(_, a)| a.as_ref())).map_or(0.0, |a| a.duration())
    }

    fn current(&self, ctx: &PaintCtx<'_>) -> Option<Rc<Animation>> {
        if let Some(a) = &self.animation {
            return Some(a.clone());
        }
        if self.source.is_empty() {
            return None;
        }
        let mut loaded = self.loaded.borrow_mut();
        if loaded.as_ref().is_none_or(|(s, _)| *s != self.source) {
            let path = lottie_path(&self.source);
            let read = match ctx.resource(&path) {
                Some(data) => Animation::parse(&data).map_err(|_| tf("{0}: não é uma animação Lottie", &[&path])),
                None => Err(tf("arquivo não encontrado: {0}", &[&path])),
            };
            let anim = match read {
                Ok(a) => Some(Rc::new(a)),
                Err(error) => {
                    if !ctx.design {
                        let id = ctx.id;
                        ctx.ui.poster().post(move |ui| {
                            ui.fire(id, "on_error", &aylis_core::EventArgs::Text(error));
                        });
                    }
                    None
                }
            };
            *loaded = Some((self.source.clone(), anim));
        }
        loaded.as_ref().and_then(|(_, a)| a.clone())
    }
}

impl Component for Lottie {
    leaf_control!("Lottie");

    properties! {
        source: String => "Appearance",
        playing: bool => "Behavior",
        repeat: bool => "Behavior",
        speed: f32 => "Behavior",
        position: f32 => "Behavior",
        fit: ImageFit => "Appearance";
        events: on_end: (), on_error: String;
        on_set: sync
    }

    /// O `playing` desligado para onde a animação está (como o [`Lottie::pause`]); ligado,
    /// ela anda a partir da `position`.
    fn property_changed(&mut self, ctx: &mut aylis_core::EventCtx<'_>, name: &str) {
        if name != "playing" {
            return;
        }
        if !self.playing {
            if let Some(start) = self.started.get() {
                let mut at = ((ctx.ui.time() - start) as f32) * self.speed;
                let duration = self.known_duration();
                if duration > 0.0 && at.is_finite() {
                    at = if self.repeat { at.rem_euclid(duration) } else { at.clamp(0.0, duration) };
                }
                if at.is_finite() {
                    self.position = at;
                }
            }
        }
        self.started.set(None);
        self.ending.set(false);
        ctx.repaint();
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let Some(anim) = self.current(ctx) else {
            placeholder(canvas, ctx);
            return;
        };
        // Movimento reduzido (o do sistema, ou o que o app forçou): parada na `position`.
        let playing = self.playing && !ctx.ui.reduced_motion();
        let seconds = if playing && self.speed != 0.0 {
            let start = self.started.get().unwrap_or_else(|| {
                let s = ctx.time - (self.position / self.speed) as f64;
                self.started.set(Some(s));
                s
            });
            ((ctx.time - start) as f32) * self.speed
        } else {
            self.position
        };
        let (w, h) = anim.size();
        let dest = fit_rect(self.fit, SizeF::new(w, h), ctx.rect);
        canvas.save();
        canvas.clip_rect(ctx.rect);
        anim.render(canvas, anim.frame_at(seconds, self.repeat), dest);
        canvas.restore();
        // Sem duração, nada anda: nada de quadros (parado não gasta).
        let duration = anim.duration();
        if playing && duration > 0.0 && (self.repeat || seconds < duration) {
            ctx.request_frame();
        } else if playing && !self.repeat && duration > 0.0 && seconds >= duration && !self.ending.replace(true) {
            // O fim: parada no último quadro, o `playing` desligado e o `on_end` (uma vez).
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| {
                if let Some(l) = ui.get_mut::<Lottie>(id) {
                    if !l.playing || !l.ending.get() {
                        return;
                    }
                    l.playing = false;
                    l.position = duration;
                    l.started.set(None);
                }
                ui.fire(id, "on_end", &aylis_core::EventArgs::None);
            });
        }
    }
}

// ===========================================================================
// Svg
// ===========================================================================

/// Imagem SVG desenhada como vetor. `source` é o
/// arquivo no projeto (`assets/images/logo.svg`); `color` é o `currentColor` (sem ela,
/// a cor de texto do tema: ícones em SVG acompanham o tema claro e o escuro).
///
/// Para mapas: `highlight` pinta os elementos com esses `id` com
/// `highlight_color` (sem ela, a cor de destaque do tema) e `zoom_to` mostra só a área do
/// elemento com esse `id` (o município dentro do mapa do estado).
pub struct Svg {
    pub base: ControlBase,
    /// O arquivo SVG no projeto (`assets/images/logo.svg`).
    pub source: String,
    /// A cor do `currentColor` do SVG; sem cor, a cor de texto do tema.
    pub color: Option<Color>,
    /// Como a imagem ocupa o controle: caber inteira, cobrir, esticar...
    pub fit: ImageFit,
    /// Os `id` dos elementos pintados com `highlight_color`; vazio: nenhum.
    pub highlight: Vec<String>,
    /// A cor dos elementos do `highlight`; sem cor, a cor de destaque do tema.
    pub highlight_color: Option<Color>,
    /// O `id` do elemento cuja área é mostrada (o município dentro do mapa); vazio: o SVG inteiro.
    pub zoom_to: String,
    image: Option<Rc<SvgImage>>,
    loaded: RefCell<Option<(String, Option<Rc<SvgImage>>)>>,
}

/// O que o [`shared_svg`] lê: a imagem, ou por que não abriu.
type ReadSvg = Result<Rc<SvgImage>, String>;

impl Default for Svg {
    fn default() -> Self {
        let mut base = ControlBase::new(64.0, 64.0);
        base.set_hit_test(false);
        Self {
            base,
            source: String::new(),
            color: None,
            fit: ImageFit::Contain,
            highlight: Vec::new(),
            highlight_color: None,
            zoom_to: String::new(),
            image: None,
            loaded: RefCell::new(None),
        }
    }
}

impl Svg {
    pub fn new(source: impl Into<String>) -> Self {
        Self { source: source.into(), ..Default::default() }
    }

    /// Usa um SVG dado pelo código (texto), no lugar de `source`.
    pub fn set_svg(&mut self, text: &str) -> Result<(), String> {
        self.image = Some(Rc::new(SvgImage::parse(text)?));
        Ok(())
    }

    fn current(&self, ctx: &PaintCtx<'_>) -> Option<Rc<SvgImage>> {
        if let Some(i) = &self.image {
            return Some(i.clone());
        }
        if self.source.is_empty() {
            return None;
        }
        let mut loaded = self.loaded.borrow_mut();
        if loaded.as_ref().is_none_or(|(s, _)| *s != self.source) {
            let image = match ctx.resource(&self.source) {
                Some(data) => shared_svg(&data).map_err(|e| format!("{}: {e}", self.source)),
                None => Err(tf("arquivo não encontrado: {0}", &[&self.source])),
            };
            // O motivo vai ao app uma vez por arquivo; no designer, só o quadro vazio.
            if let Err(error) = &image
                && !ctx.design
            {
                let (id, error) = (ctx.id, error.clone());
                ctx.ui.poster().post(move |ui| {
                    ui.fire(id, "on_error", &aylis_core::EventArgs::Text(error));
                });
            }
            *loaded = Some((self.source.clone(), image.ok()));
        }
        loaded.as_ref().and_then(|(_, i)| i.clone())
    }

    /// Há uma imagem para mostrar: a do `set_svg` ou o arquivo do `source`, que já abriu. O
    /// arquivo é lido na primeira vez que o controle aparece: antes disso, `false`.
    pub fn loaded(&self) -> bool {
        self.image.is_some() || self.loaded.borrow().as_ref().is_some_and(|(s, i)| *s == self.source && i.is_some())
    }
}

/// O SVG lido de um arquivo, dividido entre os `Svg` que mostram o mesmo conteúdo (o mapa
/// do estado aparece inteiro e com zoom no município): lido uma vez só.
fn shared_svg(data: &[u8]) -> ReadSvg {
    use std::hash::{Hash, Hasher};
    thread_local! {
        static LOADED: RefCell<Vec<(u64, std::rc::Weak<SvgImage>)>> = const { RefCell::new(Vec::new()) };
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    let key = h.finish();
    LOADED.with(|l| {
        let mut l = l.borrow_mut();
        l.retain(|(_, w)| w.strong_count() > 0);
        if let Some(image) = l.iter().find(|(k, _)| *k == key).and_then(|(_, w)| w.upgrade()) {
            return Ok(image);
        }
        let text = std::str::from_utf8(data).map_err(|e| format!("SVG inválido: {e}"))?;
        let image = Rc::new(SvgImage::parse(text)?);
        l.push((key, Rc::downgrade(&image)));
        Ok(image)
    })
}

impl Component for Svg {
    leaf_control!("Svg");

    // À mão (não pelo `properties!`): `loaded` é só de leitura.
    fn props(&self) -> &'static [PropInfo] {
        const PROPS: &[PropInfo] = &[
            PropInfo::new("source", <String as PropType>::KIND, "Appearance").rust_type("String"),
            PropInfo::new("color", <Option<Color> as PropType>::KIND, "Appearance").rust_type("Option<Color>"),
            PropInfo::new("fit", <ImageFit as PropType>::KIND, "Appearance").rust_type("ImageFit"),
            PropInfo::new("highlight", <Vec<String> as PropType>::KIND, "Appearance").rust_type("Vec<String>"),
            PropInfo::new("highlight_color", <Option<Color> as PropType>::KIND, "Appearance").rust_type("Option<Color>"),
            PropInfo::new("zoom_to", <String as PropType>::KIND, "Appearance").rust_type("String"),
            PropInfo::new("on_error", PropKind::Event, "Events").event_arg(<String as aylis_core::EventValue>::ARG).rust_type("String"),
            PropInfo::new("loaded", PropKind::Bool, "Runtime").read_only().runtime().rust_type("bool"),
        ];
        PROPS
    }

    fn get_prop(&self, name: &str) -> Option<PropValue> {
        Some(match name {
            "source" => self.source.to_value(),
            "color" => self.color.to_value(),
            "fit" => self.fit.to_value(),
            "highlight" => self.highlight.to_value(),
            "highlight_color" => self.highlight_color.to_value(),
            "zoom_to" => self.zoom_to.to_value(),
            "loaded" => self.loaded().to_value(),
            _ => return None,
        })
    }

    fn set_prop(&mut self, name: &str, value: PropValue) -> aylis_core::Result<()> {
        match name {
            "source" => self.source = PropType::from_value(value)?,
            "color" => self.color = PropType::from_value(value)?,
            "fit" => self.fit = PropType::from_value(value)?,
            "highlight" => self.highlight = PropType::from_value(value)?,
            "highlight_color" => self.highlight_color = PropType::from_value(value)?,
            "zoom_to" => self.zoom_to = PropType::from_value(value)?,
            "loaded" => return Err(aylis_core::Error::ReadOnly(name.into())),
            _ => return Err(aylis_core::Error::UnknownProperty(name.into())),
        }
        Ok(())
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        const METHODS: &[aylis_core::MethodInfo] = &[aylis_core::MethodInfo::new("set_svg", &[PropKind::String], None).params(&["text"])];
        METHODS
    }

    /// `set_svg(texto)`: mostra um SVG dado em texto, no lugar do `source`; o erro diz por que
    /// não abriu.
    fn invoke(&mut self, ctx: &mut aylis_core::EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "set_svg" => {
                self.set_svg(args.first().and_then(|v| v.to_str().ok()).unwrap_or_default())?;
                ctx.repaint();
                Ok(PropValue::Null)
            }
            _ => Err(format!("Svg não tem o método '{method}'")),
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let Some(image) = self.current(ctx) else {
            placeholder(canvas, ctx);
            return;
        };
        // zoom_to: a área do elemento com uma folga (a de um ponto ganha um tamanho mínimo).
        let view = match image.bounds_of(self.zoom_to.trim()).filter(|_| !self.zoom_to.trim().is_empty()) {
            Some(b) => {
                let full = image.view_box();
                let pad = (b.width.max(b.height) * 0.08).max(full.width.max(full.height) * 0.005);
                RectF::new(b.x - pad, b.y - pad, b.width + 2.0 * pad, b.height + 2.0 * pad)
            }
            None => image.view_box(),
        };
        let dest = fit_rect(self.fit, SizeF::new(view.width, view.height), ctx.rect);
        let color = self.color.unwrap_or(ctx.style.text);
        let highlight: Vec<&str> = self.highlight.iter().map(String::as_str).map(str::trim).filter(|s| !s.is_empty()).collect();
        let highlight_color = self.highlight_color.unwrap_or_else(|| ctx.theme.color("primary"));
        canvas.save();
        canvas.clip_rect(ctx.rect);
        // Guardado como imagem: um mapa com centenas de áreas só é redesenhado quando o
        // tamanho, a área, o destaque ou as cores mudam (repintar a tela não o refaz).
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (image.uid(), color, highlight_color, &highlight).hash(&mut h);
            for v in [view.x, view.y, view.width, view.height, dest.x - ctx.rect.x, dest.y - ctx.rect.y, dest.width, dest.height] {
                v.to_bits().hash(&mut h);
            }
            h.finish()
        };
        if !canvas.begin_cached(key, ctx.rect) {
            image.render_visible(canvas, view, dest, Some(ctx.rect), color, &highlight, highlight_color);
            canvas.end_cached();
        }
        canvas.restore();
    }
}
