//! TrayIcon: ícone na bandeja do sistema (perto do relógio). Ícone
//! parado ou animado, dica, indicador (ponto ou número, como os apps de mensagem) e um menu
//! próprio no clique direito, claro, escuro ou de qualquer cor. Antes do menu, o
//! `on_context` (com o ponto da tela): o erro do handler não abre o menu, e o handler que
//! adia a resposta (uma pergunta ao servidor) abre quando
//! aceitar. O `open_menu` abre por código.
//!
//! Sem `icons`, o ícone é o do app ([`Ui::app_icon`]: o da janela posto pelo app ou o do
//! projeto). O selo (`badge`) sai suavizado, no canto do `badge_position`, com o diâmetro do
//! `badge_size` (fração do lado do ícone). O `show_balloon` usa o aviso do sistema (`toast`) ou,
//! com `balloon_style = classic`, o balão antigo colado ao ícone (só no Windows).
//!
//! No Windows, a janela oculta do ícone libera a mensagem do clique e a `TaskbarCreated` pelo
//! UIPI (`ChangeWindowMessageFilterEx`, na cópia em `third_party/tray_icon`): com o app rodando
//! como administrador, o Explorer (sem elevação) não conseguia entregar os cliques. A conferência
//! é manual (rodar um app com `TrayIcon` elevado e clicar no ícone).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::sync::Arc;

pub use aylis_core::tray::BadgePosition;
use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, CursorShape, EventArgs, EventCtx, PaintCtx, PointF, PointerButton,
    PointerEvent, PropEnum, RectF, TextAlign, TrayEvent, TrayEventKind, TraySpec, Ui, WindowPlacement, properties,
};

use crate::leaf_control;

/// Como o `show_balloon` do `TrayIcon` mostra o balão.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BalloonStyle {
    /// O aviso do sistema (a notificação do Windows, do macOS, do Linux), como sempre.
    #[default]
    Toast,
    /// O balão antigo do ícone (o `NIF_INFO` do `Shell_NotifyIcon`), colado a ele. Só no
    /// Windows (o 10 e o 11 podem mostrá-lo como notificação, conforme a configuração do
    /// sistema); nas outras plataformas, cai no `toast`.
    Classic,
}

impl PropEnum for BalloonStyle {
    const NAMES: &'static [&'static str] = &["toast", "classic"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Toast, Self::Classic].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Ícone na bandeja. Não visual (fica no form, como o `Timer`).
pub struct TrayIcon {
    /// Arquivos dos quadros (PNG, ICO): um = parado; vários = animação.
    pub icons: Vec<String>,
    /// Tempo de cada quadro da animação (ms).
    pub interval: u32,
    /// A dica que aparece com o mouse parado em cima do ícone.
    pub hint: String,
    /// Indicador: vazio, `•` ou um texto curto (`3`, `9+`).
    pub badge: String,
    /// A cor do fundo do indicador (vazia: o `danger` do tema).
    pub badge_color: Option<Color>,
    /// O canto do selo (`top_right`, o de sempre).
    pub badge_position: BadgePosition,
    /// O diâmetro do selo em fração do lado do ícone (0,6 = 60%, o de sempre; de 0,2 a 1). Em
    /// fração, e não em pixels, para valer igual em qualquer escala da tela (o ícone tem de 16 a
    /// 32 pixels conforme a escala e o sistema).
    pub badge_size: f32,
    /// Como o `show_balloon` mostra o balão: `toast` (o aviso do sistema) ou `classic` (o
    /// balão antigo colado ao ícone, só no Windows).
    pub balloon_style: BalloonStyle,
    /// O ícone aparece na bandeja; desligado, sai dela.
    pub visible: bool,
    /// O menu do clique direito, em JSON (o registro [`TRAY_MENU_ITEM`]):
    /// `[{"text": "Abrir"}, {"separator": true}, {"text": "Sair"}]`. No Linux, quem mostra o
    /// menu é o painel (o StatusNotifierItem), com a aparência dele, e sem passar pelo
    /// `on_context`; o `menu_theme` e as medidas do estilo `PopupMenu` não valem lá.
    pub menu_items: String,
    /// `light`, `dark` ou uma cor (`#1E293B`).
    pub menu_theme: String,
    /// O menu do clique direito por um `PopupMenu`: os
    /// `MenuItem` dele, com `enabled`, `checked`, `header`, divisória e submenu (recuado).
    /// Escolher um item dispara o `on_click` dele (e o `on_item_click` do menu) e o `on_menu`
    /// daqui, com o texto. Vence o `menu_items`. O relatório do Tabernáculo, C26.
    pub popup_menu: Option<ComponentId>,
    /// O GUID fixo do ícone (`{0F8A1B2C-3D4E-5F60-7182-93A4B5C6D7E8}`); vazio = sem. O Windows
    /// lembra se o ícone fica na barra ou no "^" por ele, entre execuções e versões do app.
    /// Preso ao caminho do exe: se o exe mudar de pasta, o ícone não aparece até usar outro
    /// GUID (o exe assinado pelo mesmo editor não tem essa trava). Um por ícone. Só no Windows.
    pub guid: String,
    /// O número fixo do ícone no Windows (o `uID`); 0 = o que o Aylis escolher. Sem GUID, o
    /// Windows lembra o lugar do ícone pelo caminho do exe mais este número: o mesmo número do
    /// programa que o app substitui, no mesmo caminho, herda o lugar dele. Um por ícone. Só no
    /// Windows.
    pub tray_uid: u32,
    loaded: RefCell<(Vec<String>, Vec<Arc<Vec<u8>>>)>,
    menu: Cell<Option<ComponentId>>,
    /// O último balão clássico pedido (a plataforma mostra quando o `serial` muda).
    balloon: Option<aylis_core::tray::TrayBalloon>,
}

impl Default for TrayIcon {
    fn default() -> Self {
        Self {
            icons: Vec::new(),
            interval: 250,
            hint: String::new(),
            badge: String::new(),
            badge_color: None,
            badge_position: BadgePosition::TopRight,
            badge_size: aylis_core::tray::TRAY_BADGE_SIZE,
            balloon_style: BalloonStyle::Toast,
            visible: true,
            menu_items: String::new(),
            menu_theme: "light".into(),
            popup_menu: None,
            guid: String::new(),
            tray_uid: 0,
            loaded: RefCell::default(),
            menu: Cell::new(None),
            balloon: None,
        }
    }
}

impl TrayIcon {
    fn files(&self) -> Vec<String> {
        self.icons.iter().map(String::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
    }

    /// Lê os quadros (do app ou do disco), se mudaram.
    fn load(&self, ui: Option<&Ui>) {
        if self.loaded.borrow().0 == self.icons {
            return;
        }
        let frames = self
            .files()
            .iter()
            .filter_map(|f| {
                ui.and_then(|ui| ui.services().resources.as_ref().and_then(|r| r.read(f))).or_else(|| std::fs::read(f).ok()).map(Arc::new)
            })
            .collect();
        *self.loaded.borrow_mut() = (self.icons.clone(), frames);
    }

    /// As cores do menu, sem nenhuma fixa no código:
    /// - o estilo `PopupMenu` do tema do app, quando ele tem um e o `menu_theme` é o padrão
    ///   (`light` ou vazio): o fundo, o texto, a borda, o raio, a fonte e o destaque (o estado
    ///   sob o mouse), como o `PopupMenu` dentro do app;
    /// - `light` e `dark`: os temas claro e escuro do Aylis;
    /// - uma cor: o fundo, com o texto do tema (claro ou escuro) que contrasta com ela.
    fn menu_colors(&self, theme: &aylis_core::Theme) -> MenuColors {
        let choice = self.menu_theme.trim();
        if matches!(choice, "" | "light") && theme.styles.contains_key("PopupMenu") {
            let normal = theme.resolve(&["PopupMenu"], "", aylis_core::ControlState::default());
            let hover = theme.resolve(&["PopupMenu"], "", aylis_core::ControlState { hover: true, ..Default::default() });
            let line = if normal.border_color.a > 0 { normal.border_color } else { theme.color("border") };
            let highlight = if hover.fill != normal.fill { hover.fill } else { normal.text.with_opacity(0.12) };
            return MenuColors { fill: normal.fill, text: normal.text, hover: highlight, hover_text: hover.text, border: line, separator: line, radius: normal.radius, font: Some(normal.font) };
        }
        let from = |t: &aylis_core::Theme, fill: Color| {
            let text = t.color("text");
            MenuColors { fill, text, hover: t.color("hover_overlay"), hover_text: text, border: text.with_opacity(0.15), separator: text.with_opacity(0.2), radius: 0.0, font: None }
        };
        match choice {
            "dark" => {
                let t = aylis_core::Theme::dark();
                from(&t, t.color("surface"))
            }
            "" | "light" => {
                let t = aylis_core::Theme::light();
                from(&t, t.color("surface"))
            }
            hex => {
                let bg = Color::from_hex(hex).unwrap_or_else(|| theme.color("surface"));
                let light = 0.299 * bg.r as f32 + 0.587 * bg.g as f32 + 0.114 * bg.b as f32 > 140.0;
                let t = if light { aylis_core::Theme::light() } else { aylis_core::Theme::dark() };
                let mut c = from(&t, bg);
                c.hover = c.text.with_opacity(0.12);
                c
            }
        }
    }

    /// Abre o menu do ícone `id` no ponto da tela `(x, y)` em pixels físicos (o canto de baixo
    /// à direita do menu fica ali, dentro da tela), por cima de tudo, sem passar pelo
    /// `on_context`: o app abre depois de decidir, ou noutro momento. `None`:
    /// no mouse ([`Ui::cursor_position`]; sem ele, no canto da tela). Fecha ao perder o foco ou
    /// ao escolher (`on_menu` com o item).
    pub fn open_menu(ui: &mut Ui, id: ComponentId, at: Option<(i32, i32)>) {
        let (x, y) = at.or_else(|| ui.cursor_position().map(|c| (c.x, c.y))).unwrap_or((0, 0));
        let scale = ui
            .monitors()
            .iter()
            .find(|m| x >= m.x && y >= m.y && x < m.x + m.width as i32 && y < m.y + m.height as i32)
            .map_or(1.0, |m| m.scale as f32);
        TrayIcon::show_menu(ui, id, PointF::new(x as f32, y as f32), scale);
    }

    /// O clique direito: o `on_context` decide (o erro não abre; a resposta adiada abre quando
    /// chegar, se aceitar) e o menu abre no ponto do clique.
    fn context(ui: &mut Ui, id: ComponentId, screen: PointF, scale: f32) {
        let args = EventArgs::Pointer(PointerEvent { position: screen, button: PointerButton::Secondary, ..Default::default() });
        match ui.ask(id, "on_context", &args) {
            aylis_core::Asked::Answered(aylis_core::Answer::Refused(_)) => {}
            aylis_core::Asked::Answered(_) => TrayIcon::show_menu(ui, id, screen, scale),
            aylis_core::Asked::Deferred(token) => ui.on_answer(token, move |ui, answer| {
                if !matches!(answer, aylis_core::Answer::Refused(_)) && ui.contains(id) {
                    TrayIcon::show_menu(ui, id, screen, scale);
                }
            }),
        }
    }

    /// Abre o menu no ponto `screen` (pixels físicos), por cima de tudo; fecha ao perder o
    /// foco ou ao escolher (`on_menu` com o item).
    fn show_menu(ui: &mut Ui, id: ComponentId, screen: PointF, scale: f32) {
        let items = TrayIcon::entries(ui, id);
        let Some(tray) = ui.get::<TrayIcon>(id) else { return };
        if items.is_empty() {
            return;
        }
        let colors = tray.menu_colors(ui.theme());
        if let Some(old) = tray.menu.get().filter(|&m| ui.contains(m)) {
            ui.close(old);
            ui.free(old);
        }
        // As medidas do estilo `PopupMenu` (`item_height`, `separator_height`, `width`); sem
        // elas, as de sempre, e a largura cresce para o texto mais longo caber.
        let metrics = ui.theme().menu_metrics();
        let sizes = MenuSizes { item: metrics.item_height.unwrap_or(MENU_ITEM), separator: metrics.separator_height.unwrap_or(MENU_SEPARATOR) };
        let height = items.iter().map(|i| sizes.of(i)).sum::<f32>() + MENU_PAD * 2.0;
        let width = metrics.width.unwrap_or_else(|| {
            // A fonte com que a lista pinta: a do estilo `PopupMenu` ou a do tema.
            let font = colors.font.clone().unwrap_or_else(|| ui.theme().resolve(&["TrayMenuList"], "", aylis_core::ControlState::default()).font);
            items.iter().filter(|i| !i.separator).fold(MENU_WIDTH, |w, i| {
                let mut style = aylis_core::TextStyle { font: font.clone(), ..Default::default() };
                if i.header {
                    style.font.weight = aylis_core::FontWeight::SemiBold;
                }
                let text = ui.measure_text(&i.text, &style).width;
                w.max((MENU_PAD + MENU_TEXT_X + i.depth as f32 * MENU_INDENT + text + MENU_TEXT_RIGHT + MENU_PAD).ceil())
            })
        });
        let form = ui.add_root(crate::Form::new("", width, height));
        for (name, value) in [("border_style", "none"), ("topmost", "true"), ("show_in_taskbar", "false")] {
            let _ = match value {
                "true" | "false" => ui.set_prop(form, name, value == "true"),
                v => ui.set_prop(form, name, aylis_core::PropValue::Enum(v.into())),
            };
        }
        // Sempre a 100%, como os menus da bandeja dos outros programas: com o zoom do app, o menu
        // crescia e a janela, medida sem ele, cortava os últimos itens.
        let _ = ui.set_prop(form, "zoom", f64::from(1.0 / ui.zoom()));
        let list = ui.add(MenuList { items, colors, sizes, ..Default::default() }, form);
        ui.control_mut(list).unwrap().set_align(aylis_core::Align::Client).set_can_focus(true);
        ui.set_focus(list);
        // Acima do clique (a barra de tarefas costuma estar embaixo), dentro da área útil do
        // monitor do clique (o da esquerda tem x negativo; sem monitor conhecido, a partir de 0).
        let (w, h) = ((width * scale) as i32, (height * scale) as i32);
        let (sx, sy) = (screen.x as i32, screen.y as i32);
        let area = ui
            .monitors()
            .iter()
            .find(|m| sx >= m.x && sy >= m.y && sx < m.x + m.width as i32 && sy < m.y + m.height as i32)
            .map(|m| (m.work_x, m.work_y, m.work_x + m.work_width as i32, m.work_y + m.work_height as i32));
        let (x, y) = match area {
            Some((left, top, right, bottom)) => ((sx - w).min(right - w).max(left), (sy - h).min(bottom - h).max(top)),
            None => ((sx - w).max(0), (sy - h).max(0)),
        };
        ui.set_window_placement(form, WindowPlacement { x, y, width: w as u32, height: h as u32, maximized: false, full_screen: false });
        ui.on(list, "on_select", move |ui, list, args| {
            ui.close(form);
            let EventArgs::Text(text) = args else { return };
            let chosen = ui.get::<MenuList>(list).and_then(|l| l.chosen.get());
            TrayIcon::choose(ui, id, chosen, text);
        });
        ui.on(form, "on_deactivate", move |ui, _, _| {
            ui.close(form);
        });
        if let Some(tray) = ui.get::<TrayIcon>(id) {
            tray.menu.set(Some(form));
        }
        let _ = ui.show(form);
    }
}

impl TrayIcon {
    /// Os itens do menu: os do `popup_menu` (com os submenus) ou os do `menu_items`.
    fn entries(ui: &Ui, id: ComponentId) -> Vec<Entry> {
        let Some(tray) = ui.get::<TrayIcon>(id) else { return Vec::new() };
        match tray.popup_menu.filter(|&m| ui.contains(m)) {
            Some(menu) => {
                let mut out = Vec::new();
                menu_entries(ui, menu, 0, &mut out);
                out
            }
            None => crate::records::parse_list::<TrayMenuItemRecord>(&tray.menu_items)
                .into_iter()
                .filter(|it| it.separator || !it.text.trim().is_empty())
                .map(|it| Entry { separator: it.separator, enabled: !it.disabled, checked: it.checked, text: it.text, ..Default::default() })
                .collect(),
        }
    }

    /// O item escolhido, no menu desenhado ou no do sistema: o `on_click` do `MenuItem` (e o
    /// `auto_check`), como no menu do form, o `on_item_click` do menu e o `on_menu` daqui.
    fn choose(ui: &mut Ui, id: ComponentId, item: Option<ComponentId>, text: &str) {
        if let Some(item) = item.filter(|&i| ui.contains(i)) {
            if let Some(it) = ui.get_mut::<crate::MenuItem>(item).filter(|it| it.auto_check) {
                it.checked = !it.checked;
            }
            ui.click(item);
            if let Some(menu) = ui.get::<TrayIcon>(id).and_then(|t| t.popup_menu) {
                ui.queue_event(menu, "on_item_click", EventArgs::Value(aylis_core::PropValue::Component(Some(item))));
            }
        }
        ui.fire(id, "on_menu", &EventArgs::Text(text.to_string()));
    }

    /// O item `index` do menu que o sistema mostrou (o Linux).
    fn choose_native(ui: &mut Ui, id: ComponentId, index: usize) {
        let Some(entry) = TrayIcon::entries(ui, id).into_iter().nth(index) else { return };
        if entry.separator || entry.header || !entry.enabled {
            return;
        }
        TrayIcon::choose(ui, id, entry.item, &entry.text);
    }
}

impl Component for TrayIcon {
    fn class_name(&self) -> &'static str {
        "TrayIcon"
    }

    properties! {
        icons: Vec<String> => "Appearance",
        interval: u32 as Duration => "Appearance",
        hint: String => "Behavior",
        badge: String => "Appearance",
        badge_color: Option<Color> => "Appearance",
        badge_position: BadgePosition => "Appearance",
        badge_size: f32 [min(0.2), max(1.0)] => "Appearance",
        balloon_style: BalloonStyle => "Appearance",
        visible: bool => "Behavior",
        menu_items: String as RecordList(&TRAY_MENU_ITEM) => "Behavior",
        menu_theme: String => "Appearance",
        popup_menu: Option<ComponentId> => "Behavior",
        guid: String => "Behavior",
        tray_uid: u32 => "Behavior";
        events: on_click: (), on_dbl_click: (), on_menu: String, on_context: PointerEvent
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("show_balloon", &[PropKind::String, PropKind::String], None).params(&["title", "text"]),
            MethodInfo::new("open_menu", &[PropKind::Int, PropKind::Int], None).params(&["x", "y"]),
        ];
        METHODS
    }

    /// `show_balloon(title, text)`: o balão do ícone, pelo
    /// serviço de notificações do sistema (C27 do Tabernáculo). `open_menu(x, y)`: o menu no
    /// ponto da tela em pixels físicos (o do `on_context`); negativos, no mouse.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        match method {
            "show_balloon" => {
                let text = |i: usize| match args.get(i) {
                    Some(aylis_core::PropValue::String(s)) => s.clone(),
                    _ => String::new(),
                };
                let (title, body, id) = (text(0), text(1), ctx.id);
                TrayIcon::show_balloon(ctx.ui, id, &title, &body)?;
                Ok(aylis_core::PropValue::Null)
            }
            "open_menu" => {
                let int = |i: usize| args.get(i).and_then(|v| v.to_i64().ok());
                let at = match (int(0), int(1)) {
                    (Some(x), Some(y)) if x >= 0 && y >= 0 => Some((x as i32, y as i32)),
                    _ => None,
                };
                let id = ctx.id;
                // Depois deste evento (o menu é um form novo).
                ctx.ui.poster().post(move |ui| TrayIcon::open_menu(ui, id, at));
                Ok(aylis_core::PropValue::Null)
            }
            _ => Err(format!("método desconhecido: {method}")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "icons" {
            self.load(Some(ctx.ui));
        }
    }

    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        let Some(e) = message.downcast_ref::<TrayEvent>() else { return };
        match e.kind {
            TrayEventKind::Click => ctx.fire("on_click", EventArgs::None),
            TrayEventKind::DoubleClick => ctx.fire("on_dbl_click", EventArgs::None),
            TrayEventKind::RightClick => {
                let (id, screen, scale) = (ctx.id, e.screen, e.scale);
                ctx.ui.poster().post(move |ui| TrayIcon::context(ui, id, screen, scale));
            }
            TrayEventKind::MenuItem(index) => {
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| TrayIcon::choose_native(ui, id, index));
            }
        }
    }
}

/// Uma linha do menu da bandeja.
#[derive(Default)]
struct Entry {
    text: String,
    /// O `MenuItem` (com o `popup_menu`).
    item: Option<ComponentId>,
    enabled: bool,
    checked: bool,
    header: bool,
    separator: bool,
    /// O nível do submenu (recuado).
    depth: usize,
}

/// Um item do `menu_items` do `TrayIcon`: o texto, uma linha divisória no lugar
/// (`separator`), marcado (`checked`) ou desabilitado (`disabled`).
pub const TRAY_MENU_ITEM: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "TrayMenuItem",
    fields: &[
        ("text", aylis_core::PropKind::String),
        ("separator", aylis_core::PropKind::Bool),
        ("checked", aylis_core::PropKind::Bool),
        ("disabled", aylis_core::PropKind::Bool),
    ],
};

/// Um item no JSON do `menu_items` (o [`TRAY_MENU_ITEM`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct TrayMenuItemRecord {
    text: String,
    separator: bool,
    checked: bool,
    disabled: bool,
}

/// Os itens visíveis do menu `parent`, com os submenus logo abaixo de cada item, recuados.
fn menu_entries(ui: &Ui, parent: ComponentId, depth: usize, out: &mut Vec<Entry>) {
    for &child in ui.children(parent) {
        let Some(it) = ui.get::<crate::MenuItem>(child).filter(|it| it.visible) else { continue };
        let has_children = ui.children(child).iter().any(|&c| ui.get::<crate::MenuItem>(c).is_some());
        out.push(Entry {
            text: it.text.replace('&', ""),
            item: Some(child),
            enabled: it.enabled && !has_children,
            checked: it.checked,
            header: it.header || has_children,
            separator: it.is_separator(),
            depth,
        });
        if has_children {
            menu_entries(ui, child, depth + 1, out);
        }
    }
}

impl TrayIcon {
    /// O balão do ícone: título e texto pelo serviço de notificações (sem ele, um aviso na
    /// tela, como a `Notification`).
    pub fn show_balloon(ui: &mut Ui, id: ComponentId, title: &str, text: &str) -> Result<(), String> {
        // O balão clássico: a plataforma mostra no próximo sincronismo do ícone (só no Windows).
        if cfg!(windows) {
            if let Some(tray) = ui.get_mut::<TrayIcon>(id).filter(|t| t.balloon_style == BalloonStyle::Classic) {
                let serial = tray.balloon.as_ref().map_or(1, |b| b.serial.wrapping_add(1).max(1));
                tray.balloon = Some(aylis_core::tray::TrayBalloon { serial, title: title.to_string(), text: text.to_string() });
                ui.request_repaint();
                return Ok(());
            }
        }
        let app_name = ui
            .main_form()
            .and_then(|f| match ui.get_prop(f, "caption") {
                Ok(aylis_core::PropValue::String(c)) if !c.is_empty() => Some(c),
                _ => None,
            })
            .unwrap_or_else(|| "aylis".into());
        // O mesmo remetente da `Notification` (o AppUserModelID do projeto): o app não aparece
        // duas vezes nas configurações de notificação do sistema.
        let app_id = aylis_core::platform::notification_app_id("", &app_name);
        let message = aylis_core::platform::SystemNotification {
            app_id,
            app_name,
            title: title.to_string(),
            body: text.to_string(),
            id: 0x7A1,
            component: Some(id),
            ..Default::default()
        };
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.notify(&message),
            None => {
                let shown = if text.is_empty() { title.to_string() } else { format!("{title}: {text}") };
                crate::system::toast(ui, &shown);
                Ok(())
            }
        }
    }
}

/// As cores e a forma do menu da bandeja ([`TrayIcon::menu_colors`]).
#[derive(Clone, Default)]
struct MenuColors {
    fill: Color,
    text: Color,
    /// O fundo do item sob o mouse.
    hover: Color,
    hover_text: Color,
    border: Color,
    separator: Color,
    radius: f32,
    /// A fonte do estilo `PopupMenu` (sem ela, a do tema).
    font: Option<aylis_core::FontSpec>,
}

/// As medidas de sempre do menu da bandeja (sem `width`, `item_height` e `separator_height`
/// no estilo `PopupMenu`): a largura mínima, o item, a divisória, a margem em volta, onde
/// começa o texto, o recuo de cada nível e o espaço depois do texto.
const MENU_WIDTH: f32 = 220.0;
const MENU_ITEM: f32 = 32.0;
const MENU_SEPARATOR: f32 = 9.0;
const MENU_PAD: f32 = 4.0;
const MENU_TEXT_X: f32 = 30.0;
const MENU_INDENT: f32 = 14.0;
const MENU_TEXT_RIGHT: f32 = 16.0;

/// A altura do item e a da divisória do menu da bandeja.
#[derive(Clone, Copy)]
struct MenuSizes {
    item: f32,
    separator: f32,
}

impl Default for MenuSizes {
    fn default() -> Self {
        Self { item: MENU_ITEM, separator: MENU_SEPARATOR }
    }
}

impl MenuSizes {
    fn of(&self, entry: &Entry) -> f32 {
        if entry.separator { self.separator } else { self.item }
    }
}

/// A lista do menu da bandeja (as cores do `menu_theme` ou do estilo `PopupMenu`).
#[derive(Default)]
struct MenuList {
    base: ControlBase,
    items: Vec<Entry>,
    colors: MenuColors,
    sizes: MenuSizes,
    hover: Cell<Option<usize>>,
    /// O item escolhido (o `MenuItem`, com o `popup_menu`).
    chosen: Cell<Option<ComponentId>>,
}

impl MenuList {
    fn rows(&self) -> Vec<(usize, RectF)> {
        let mut y = MENU_PAD;
        let w = self.base.bounds().width;
        self.items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let h = self.sizes.of(item);
                let r = RectF::new(MENU_PAD, y, w - MENU_PAD * 2.0, h);
                y += h;
                (i, r)
            })
            .collect()
    }

    fn at(&self, p: PointF) -> Option<usize> {
        self.rows().into_iter().find(|(i, r)| r.contains(p) && self.choosable(*i)).map(|(i, _)| i)
    }

    /// O item `i` pode ser escolhido (não é divisória, título nem desligado).
    fn choosable(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|e| e.enabled && !e.separator && !e.header)
    }

    /// O próximo item escolhível a partir de `from` (no sentido `step`), dando a volta.
    fn step(&self, from: Option<usize>, forward: bool) -> Option<usize> {
        let n = self.items.len();
        if n == 0 {
            return None;
        }
        let mut i = from.unwrap_or(if forward { n - 1 } else { 0 });
        for _ in 0..n {
            i = if forward { (i + 1) % n } else { (i + n - 1) % n };
            if self.choosable(i) {
                return Some(i);
            }
        }
        None
    }

    /// Escolhe o item `i`: o `on_select` com o texto dele (o `TrayIcon` fecha o menu).
    fn choose(&self, ctx: &mut EventCtx<'_>, i: usize) {
        if self.choosable(i) {
            self.chosen.set(self.items[i].item);
            ctx.fire("on_select", EventArgs::Text(self.items[i].text.clone()));
        }
    }
}

impl aylis_core::AccessibleItems for MenuList {
    fn access_items(&self, _: &Ui, _: ComponentId) -> Vec<aylis_core::automation::AccessItem> {
        use aylis_core::automation::{AccessItem, ItemRole};
        self.rows()
            .into_iter()
            .filter(|(i, _)| !self.items[*i].separator)
            .map(|(i, r)| {
                let e = &self.items[i];
                let role = if e.checked { ItemRole::MenuItemCheck } else { ItemRole::MenuItem };
                let mut a = AccessItem::new(role, e.text.clone()).disabled(!e.enabled || e.header).selected(self.hover.get() == Some(i)).rect(r);
                if e.checked {
                    a = a.checked(true);
                }
                a
            })
            .collect()
    }

    fn access_action(&mut self, ctx: &mut EventCtx<'_>, index: usize, _: aylis_core::automation::ItemAction) -> bool {
        let Some(i) = (0..self.items.len()).filter(|&i| !self.items[i].separator).nth(index) else { return false };
        let ok = self.choosable(i);
        self.choose(ctx, i);
        ok
    }
}

impl Component for MenuList {
    leaf_control!("TrayMenuList");

    fn props(&self) -> &'static [aylis_core::PropInfo] {
        const PROPS: &[aylis_core::PropInfo] = &[aylis_core::PropInfo::new("on_select", aylis_core::PropKind::Event, "Events")];
        PROPS
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        let hit = self.at(event.position);
        if hit != self.hover.get() {
            self.hover.set(hit);
            ctx.repaint();
        }
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button == PointerButton::Primary {
            if let Some(i) = self.at(event.position) {
                self.choose(ctx, i);
            }
        }
    }

    fn accessible_items(&self) -> Option<&dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    fn accessible_items_mut(&mut self) -> Option<&mut dyn aylis_core::AccessibleItems> {
        Some(self)
    }

    /// As setas (e Home/End) andam pelos itens, Enter e Espaço escolhem e o Esc fecha o menu,
    /// como no menu de bandeja do sistema.
    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &aylis_core::KeyEvent) {
        use aylis_core::Key;
        let next = match event.key {
            Key::Down => self.step(self.hover.get(), true),
            Key::Up => self.step(self.hover.get(), false),
            Key::Home => self.step(None, true),
            Key::End => self.step(None, false),
            Key::Enter | Key::Space => {
                if let Some(i) = self.hover.get() {
                    self.choose(ctx, i);
                }
                ctx.set_handled();
                return;
            }
            Key::Escape => {
                let form = ctx.ui.root_of(ctx.id);
                ctx.ui.poster().post(move |ui| {
                    ui.close(form);
                });
                ctx.set_handled();
                return;
            }
            _ => return,
        };
        ctx.set_handled();
        if next.is_some() && next != self.hover.get() {
            self.hover.set(next);
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let c = &self.colors;
        let fg = c.text;
        let r = ctx.rect;
        canvas.fill_rect(r, c.radius, &Brush::Solid(c.fill));
        canvas.stroke_rect(r.inflate(-0.5), c.radius, &aylis_core::Stroke::new(c.border, 1.0));
        let mut t = ctx.text_style();
        if let Some(font) = &c.font {
            t.font = font.clone();
        }
        t.color = fg;
        t.h_align = TextAlign::Leading;
        for (i, row) in self.rows() {
            let row = row.offset(r.x, r.y);
            let entry = &self.items[i];
            if entry.separator {
                let y = row.y + row.height / 2.0;
                canvas.draw_line(PointF::new(row.x + 8.0, y), PointF::new(row.right() - 8.0, y), &aylis_core::Stroke::new(c.separator, 1.0));
                continue;
            }
            let mut s = t.clone();
            if self.hover.get() == Some(i) {
                canvas.fill_rect(row, 4.0, &Brush::Solid(c.hover));
                s.color = c.hover_text;
            }
            if entry.header || !entry.enabled {
                s.color = fg.with_opacity(0.55);
            }
            if entry.header {
                s.font.weight = aylis_core::FontWeight::SemiBold;
            }
            let left = row.x + MENU_TEXT_X + entry.depth as f32 * MENU_INDENT;
            if entry.checked {
                canvas.draw_text("✓", RectF::new(row.x + 10.0, row.y, 18.0, row.height), &s);
            }
            canvas.draw_text(&entry.text, RectF::new(left, row.y, row.right() - left - 4.0, row.height), &s);
        }
        let _ = CursorShape::Default;
    }
}

impl aylis_core::PlatformHooks for TrayIcon {
    fn tray(&self) -> Option<TraySpec> {
        self.load(None);
        Some(TraySpec {
            icons: self.loaded.borrow().1.clone(),
            interval_ms: self.interval,
            tooltip: self.hint.clone(),
            badge: self.badge.clone(),
            // Sem cor, o `Ui::taskbars`/`trays` põe o `danger` do tema.
            badge_color: self.badge_color.unwrap_or(Color::TRANSPARENT),
            badge_position: self.badge_position,
            badge_size: self.badge_size.clamp(0.2, 1.0),
            balloon: self.balloon.clone(),
            visible: self.visible,
            guid: aylis_core::parse_guid(&self.guid),
            uid: self.tray_uid,
        })
    }

    fn tray_menu(&self, ui: &Ui, id: ComponentId) -> Vec<aylis_core::TrayMenuEntry> {
        TrayIcon::entries(ui, id)
            .into_iter()
            .map(|e| aylis_core::TrayMenuEntry { text: e.text, enabled: e.enabled, checked: e.checked, separator: e.separator, header: e.header, depth: e.depth })
            .collect()
    }
}
