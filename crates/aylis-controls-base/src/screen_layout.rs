//! [`ScreenLayout`]: as telas (monitores e câmeras) na posição real, para escolher o que
//! entra numa gravação ou transmissão.

use std::cell::Cell;

use aylis_core::{
    Brush, Canvas, Color, Component, ControlBase, CursorShape, EventArgs, EventCtx, FontWeight, Image, ImageFit, Key, KeyEvent,
    MethodInfo, PaintCtx, PointF, PointerEvent, PropKind, PropValue, RectF, Stroke, TextAlign, properties,
};

use crate::leaf_control;
use crate::records::is_default;

/// O registro de uma tela na propriedade `screens` (no acesso tipado e no JSON):
/// `[{"id": "1", "name": "Monitor 1", "width": 1920, "height": 1080, "enabled": true}]`.
pub const SCREEN_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ScreenRecord",
    fields: &[
        ("id", PropKind::String),
        ("name", PropKind::String),
        ("x", PropKind::Int),
        ("y", PropKind::Int),
        ("width", PropKind::Int),
        ("height", PropKind::Int),
        ("enabled", PropKind::Bool),
        ("camera", PropKind::Bool),
    ],
};

/// Uma tela no JSON da propriedade `screens` (a [`ScreenItem`] sem a prévia).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct ScreenRecord {
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(skip_serializing_if = "is_default")]
    x: i32,
    #[serde(skip_serializing_if = "is_default")]
    y: i32,
    width: i32,
    height: i32,
    #[serde(skip_serializing_if = "is_default")]
    enabled: bool,
    #[serde(skip_serializing_if = "is_default")]
    camera: bool,
}

/// Uma tela do [`ScreenLayout`], em pixels da área de trabalho.
#[derive(Clone, Debug, Default)]
pub struct ScreenItem {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub enabled: bool,
    /// Câmera (fundo azul e o ícone, o nome no canto) em vez de monitor.
    pub camera: bool,
    /// A prévia ao vivo (cobre o retângulo).
    pub image: Option<Image>,
}

/// As telas na posição real (como o "Configurações de vídeo" do sistema), escaladas para
/// caber na caixa, cada uma com a prévia e a marca no canto: o clique marca ou desmarca
/// e dispara `on_change` com o `id` da tela ([`ScreenLayout::is_enabled`] diz o novo
/// estado). `locked` não deixa mudar (durante a gravação).
///
/// As telas vêm da propriedade `screens` (a lista de [`SCREEN_RECORD`] em JSON, a mesma no form,
/// pelo nome e no Rust por [`ScreenLayout::set_screens`]); as prévias, pelos métodos
/// `set_image_bytes(id, data)` (PNG ou JPEG em base64), `set_image_file(id, path)` ou, no
/// Rust, [`ScreenLayout::set_image`]. Com o foco, ← e → passam de uma tela a outra e Espaço
/// marca ou desmarca a destacada.
pub struct ScreenLayout {
    pub base: ControlBase,
    /// Travado: o clique não marca nem desmarca as telas (durante a gravação).
    pub locked: bool,
    /// As telas, em JSON: `[{"id", "name", "x", "y", "width", "height", "enabled", "camera"}]`
    /// (pixels da área de trabalho). Marcar uma tela com o mouse atualiza o `enabled` daqui.
    pub screens: String,
    items: Vec<ScreenItem>,
    hovered: Cell<Option<usize>>,
    /// A tela destacada pelo teclado.
    current: usize,
}

impl Default for ScreenLayout {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 250.0);
        base.set_cursor(CursorShape::Pointer).set_can_focus(true);
        Self { base, locked: false, screens: String::new(), items: Vec::new(), hovered: Cell::new(None), current: 0 }
    }
}

/// Folga em volta das telas, dentro da caixa.
const PAD: f32 = 8.0;

impl ScreenLayout {
    pub fn screens(&self) -> &[ScreenItem] {
        &self.items
    }

    /// Troca as telas (as prévias das que continuam ficam) e a propriedade `screens`.
    pub fn set_screens(&mut self, screens: Vec<ScreenItem>) {
        self.take_items(screens);
        self.write_screens();
    }

    fn take_items(&mut self, mut screens: Vec<ScreenItem>) {
        for s in screens.iter_mut().filter(|s| s.image.is_none()) {
            s.image = self.items.iter().find(|o| o.id == s.id).and_then(|o| o.image.clone());
        }
        self.items = screens;
        self.current = self.current.min(self.items.len().saturating_sub(1));
    }

    /// O JSON da propriedade `screens`, a partir das telas.
    fn write_screens(&mut self) {
        let records: Vec<ScreenRecord> = self
            .items
            .iter()
            .map(|s| ScreenRecord { id: s.id.clone(), name: s.name.clone(), x: s.x, y: s.y, width: s.width, height: s.height, enabled: s.enabled, camera: s.camera })
            .collect();
        self.screens = crate::records::to_json(&records);
    }

    /// A propriedade `screens` mudou pelo nome (o form, o Inspetor): as telas são lidas dela.
    fn after_set(&mut self, name: &str) {
        if name == "screens" {
            let records: Vec<ScreenRecord> = crate::records::parse_list(&self.screens);
            let items = records
                .into_iter()
                .map(|r| ScreenItem { id: r.id, name: r.name, x: r.x, y: r.y, width: r.width.max(0), height: r.height.max(0), enabled: r.enabled, camera: r.camera, image: None })
                .collect();
            self.take_items(items);
        }
    }

    pub fn set_image(&mut self, id: &str, image: Option<Image>) {
        if let Some(s) = self.items.iter_mut().find(|s| s.id == id) {
            s.image = image;
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.items.iter().any(|s| s.id == id && s.enabled)
    }

    /// Marca ou desmarca a tela `i` e avisa `on_change` com o `id` dela.
    fn toggle(&mut self, ctx: &mut EventCtx<'_>, i: usize) {
        let Some(screen) = self.items.get_mut(i) else { return };
        screen.enabled = !screen.enabled;
        let id = screen.id.clone();
        self.current = i;
        self.write_screens();
        ctx.fire("on_change", EventArgs::Text(id));
        ctx.repaint();
    }

    /// O retângulo de cada tela na caixa `r` (escala única, centralizado).
    fn rects(&self, r: RectF) -> Vec<RectF> {
        if self.items.is_empty() {
            return Vec::new();
        }
        let min_x = self.items.iter().map(|s| s.x).min().unwrap_or(0) as f32;
        let min_y = self.items.iter().map(|s| s.y).min().unwrap_or(0) as f32;
        let max_x = self.items.iter().map(|s| s.x + s.width).max().unwrap_or(1) as f32;
        let max_y = self.items.iter().map(|s| s.y + s.height).max().unwrap_or(1) as f32;
        let (tw, th) = ((max_x - min_x).max(1.0), (max_y - min_y).max(1.0));
        let (aw, ah) = ((r.width - 2.0 * PAD).max(1.0), (r.height - 2.0 * PAD).max(1.0));
        let scale = (aw / tw).min(ah / th);
        let (ox, oy) = (r.x + PAD + (aw - tw * scale) / 2.0, r.y + PAD + (ah - th * scale) / 2.0);
        self.items
            .iter()
            .map(|s| RectF::new(ox + (s.x as f32 - min_x) * scale, oy + (s.y as f32 - min_y) * scale, s.width as f32 * scale, s.height as f32 * scale))
            .collect()
    }

    fn screen_at(&self, p: PointF) -> Option<usize> {
        let size = self.base.bounds();
        self.rects(RectF::new(0.0, 0.0, size.width, size.height)).iter().position(|r| r.contains(p))
    }
}

impl Component for ScreenLayout {
    fn layout_hooks(&self) -> Option<&dyn aylis_core::LayoutHooks> {
        Some(self)
    }

    leaf_control!("ScreenLayout");

    properties! {
        locked: bool => "Behavior",
        screens: String as RecordList(&SCREEN_RECORD) => "Data";
        events: on_change: String;
        on_set: after_set
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("set_image_bytes", &[PropKind::String, PropKind::String], None).params(&["id", "data"]),
            MethodInfo::new("set_image_file", &[PropKind::String, PropKind::String], None).params(&["id", "path"]),
        ];
        METHODS
    }

    /// A prévia de uma tela: os bytes em base64 (o JSON só leva texto) ou o caminho; vazio
    /// tira a prévia.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "set_image_bytes" | "set_image_file" => {
                let id = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let image = crate::media_card::image_arg(method, args, 1)?;
                if !self.items.iter().any(|s| s.id == id) {
                    return Err(format!("o ScreenLayout não tem a tela '{id}'"));
                }
                self.set_image(&id, image);
            }
            _ => return Err(format!("ScreenLayout não tem o método '{method}'")),
        }
        ctx.repaint();
        Ok(PropValue::Null)
    }

    /// ← e → (↑ e ↓) passam de tela, Home e End vão às pontas e Espaço marca ou desmarca.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let n = self.items.len();
        if n == 0 {
            return;
        }
        let i = self.current.min(n - 1);
        let to = match event.key {
            Key::Left | Key::Up => i.saturating_sub(1),
            Key::Right | Key::Down => (i + 1).min(n - 1),
            Key::Home => 0,
            Key::End => n - 1,
            Key::Space if !event.repeat => {
                if !self.locked {
                    self.toggle(ctx, i);
                }
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        if to != self.current {
            self.current = to;
            ctx.repaint();
        }
        ctx.set_handled();
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let at = self.screen_at(event.position);
        if at != self.hovered.get() {
            self.hovered.set(at);
            ctx.repaint();
        }
    }

    fn pointer_leave(&mut self, ctx: &mut EventCtx<'_>) {
        self.hovered.set(None);
        ctx.repaint();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.locked {
            return;
        }
        let Some(i) = self.screen_at(event.position) else { return };
        self.toggle(ctx, i);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        let t = ctx.theme;
        let border2 = t.colors.get("border_2").copied().unwrap_or(t.color("border"));
        canvas.fill_rect(r, 8.0, &Brush::Solid(t.color("surface_2")));
        canvas.stroke_rect(r.inflate(-0.5), 8.0, &Stroke::new(t.color("border"), 1.0));
        canvas.save();
        canvas.clip_round_rect(r, 8.0);
        if self.locked {
            canvas.save_layer(0.6);
        }
        let success = t.color("success");
        for (i, (s, rect)) in self.items.iter().zip(self.rects(r)).enumerate() {
            let hover = self.hovered.get() == Some(i) && !self.locked;
            canvas.save();
            if !s.enabled && !hover {
                canvas.save_layer(0.5);
            }
            if s.enabled {
                canvas.stroke_rect(rect.inflate(1.0), 5.0, &Stroke::new(success, 1.0));
            }
            canvas.save();
            canvas.clip_round_rect(rect, 4.0);
            let fill = if s.camera {
                // O fundo da câmera; o tema troca com `camera_placeholder` e `camera_placeholder_end`.
                let part = |token: &str, real: Color| ctx.theme.color_if_any(token).unwrap_or(real);
                aylis_controls_gradient(rect, part("camera_placeholder", Color::rgb(0x1E, 0x3A, 0x5F)), part("camera_placeholder_end", Color::rgb(0x0F, 0x22, 0x40)))
            } else {
                aylis_controls_gradient(rect, t.color("surface_3").with_opacity(1.0), t.color("background"))
            };
            canvas.fill_rect(rect, 0.0, &fill);
            let has_image = !s.camera && s.image.is_some();
            if let (false, Some(image)) = (s.camera, &s.image) {
                if let Some(size) = image.known_size().or_else(|| canvas.image_size(image)) {
                    let (src, dest) = ImageFit::Cover.place(size, rect);
                    canvas.draw_image(image, src, dest, 1.0);
                }
            }
            if s.camera {
                let side = 28.0f32.min(rect.width * 0.4).min(rect.height * 0.4);
                let icon = RectF::new(rect.x + (rect.width - side) / 2.0, rect.y + (rect.height - side) / 2.0, side, side);
                ctx.draw_icon(canvas, "camera", icon, Color::WHITE.with_opacity(0.7));
            }
            // O nome (sem prévia; na câmera, no canto de baixo).
            if s.camera || !has_image {
                let mut style = ctx.text_style();
                style.font.size = 10.0;
                style.font.weight = FontWeight::SemiBold;
                style.color = Color::WHITE.with_opacity(0.92);
                style.h_align = TextAlign::Center;
                style.v_align = TextAlign::Center;
                let w = canvas.measure_text(&s.name, &style).width.min(rect.width - 8.0) + 12.0;
                let h = 18.0;
                let label = if s.camera {
                    RectF::new(rect.x + 4.0, rect.bottom() - h - 4.0, w, h)
                } else {
                    RectF::new(rect.x + (rect.width - w) / 2.0, rect.y + (rect.height - h) / 2.0, w, h)
                };
                canvas.fill_rect(label, 3.0, &Brush::Solid(Color::rgb(0, 0, 0).with_opacity(0.6)));
                canvas.draw_text(&s.name, label, &style);
            }
            // A marca do canto.
            let check = RectF::new(rect.right() - 20.0, rect.y + 4.0, 16.0, 16.0);
            if rect.width > 28.0 && rect.height > 24.0 {
                let (fill, edge) = if s.enabled { (success, success) } else { (Color::rgb(0, 0, 0).with_opacity(0.55), Color::WHITE.with_opacity(0.75)) };
                canvas.fill_rect(check, 3.0, &Brush::Solid(fill));
                canvas.stroke_rect(check.inflate(-0.75), 3.0, &Stroke::new(edge, 1.5));
                if s.enabled {
                    ctx.draw_icon(canvas, "check", check.inflate(-3.0), Color::WHITE);
                }
            }
            canvas.restore();
            canvas.stroke_rect(rect.inflate(-0.75), 4.0, &Stroke::new(if s.enabled { success } else { border2 }, 1.5));
            // A tela destacada pelo teclado (com o foco).
            if ctx.state.focused && i == self.current.min(self.items.len().saturating_sub(1)) {
                canvas.stroke_rect(rect.inflate(2.5), 6.0, &Stroke::new(t.color("focus_ring"), 2.0));
            }
            if !s.enabled && !hover {
                canvas.restore();
            }
            canvas.restore();
        }
        if self.locked {
            canvas.restore();
        }
        canvas.restore();
    }
}

/// Degradê de 135° (do canto de cima à esquerda ao de baixo à direita).
fn aylis_controls_gradient(r: RectF, from: Color, to: Color) -> Brush {
    crate::basic::linear_gradient(r, 135.0, from, to)
}

/// Um controle folha (desenha as telas, não guarda filhos): com `auto_size`, fica no tamanho
/// que tem, em vez de medir 0 como um contêiner vazio.
impl aylis_core::LayoutHooks for ScreenLayout {
    fn holds_children(&self) -> bool {
        false
    }
}
