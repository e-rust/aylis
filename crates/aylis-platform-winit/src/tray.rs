//! Ícones na bandeja (os `TrayIcon` do app), pelo crate `tray-icon`: cria, troca o ícone
//! (quadros da animação, indicador desenhado por cima), a dica e a visibilidade; os cliques
//! voltam ao componente como [`TrayEvent`](aylis_core::TrayEvent).

use std::collections::HashMap;
use std::sync::Mutex;

use aylis_core::{ComponentId, PointF, TrayEvent, TrayEventKind, TraySpec, Ui};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use winit::event_loop::EventLoopProxy;

static EVENTS: Mutex<Vec<(u64, TrayEventKind, f64, f64)>> = Mutex::new(Vec::new());

struct Hosted {
    icon: TrayIcon,
    /// O que está na tela: (quadro, indicador, cor, primeiros bytes do quadro, tamanho em
    /// pixels, canto e tamanho do selo em milésimos) e a dica.
    shown: (usize, String, aylis_core::Color, usize, u32, aylis_core::tray::BadgePosition, u32),
    tooltip: String,
    visible: bool,
    /// O GUID e o `uID` com que o ícone foi registrado: mudou, o ícone é refeito (o Windows
    /// não troca a identidade de um ícone registrado).
    identity: (Option<u128>, u32),
    /// Linux: os itens do menu que o painel mostra (o dbusmenu); mudou, o menu é refeito.
    #[cfg(target_os = "linux")]
    menu: Vec<aylis_core::TrayMenuEntry>,
}

#[derive(Default)]
pub(crate) struct Trays {
    hosted: HashMap<ComponentId, Hosted>,
    /// O `serial` do último balão clássico mostrado de cada componente: o ícone refeito (outro
    /// GUID) não mostra de novo o balão antigo.
    balloons: HashMap<ComponentId, u32>,
    handler: bool,
}

/// O ícone padrão (sem arquivo): um círculo azul.
fn default_icon() -> (Vec<u8>, u32, u32) {
    let n = 32u32;
    let mut px = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if dx * dx + dy * dy <= 14.0 * 14.0 {
                let i = ((y * n + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[0x25, 0x63, 0xEB, 255]);
            }
        }
    }
    (px, n, n)
}

/// O tamanho do ícone da bandeja em pixels, na escala `scale` (o `SM_CXSMICON` do Windows: 16
/// a 100%, 24 a 150%; a barra do macOS e a do Linux usam 22).
fn tray_pixels(scale: f32) -> u32 {
    let base = if cfg!(windows) { 16.0 } else { 22.0 };
    (base * scale.max(1.0)).round() as u32
}

fn make_icon(spec: &TraySpec, frame: usize, scale: f32) -> Option<tray_icon::Icon> {
    // Um `.ico` com vários tamanhos: o quadro do tamanho da bandeja nesta escala (C41).
    let decode = |b: &std::sync::Arc<Vec<u8>>| match aylis_core::image::ico_frame_for_size(b, tray_pixels(scale)) {
        Some(one) => crate::decode_rgba(&one),
        None => crate::decode_rgba(b),
    };
    let (px, w, h) = spec.icons.get(frame).and_then(decode).unwrap_or_else(default_icon);
    // O quadrado do meio, como o ícone da janela e o `.ico`.
    let (mut px, side) = crate::window_icon::square(&px, w, h);
    aylis_core::tray::draw_badge(&mut px, side, side, &spec.badge, spec.badge_color, spec.badge_size, spec.badge_position);
    tray_icon::Icon::from_rgba(px, side, side).ok()
}

impl Trays {
    /// Cria, atualiza e tira os ícones conforme os componentes; entrega os cliques. Devolve
    /// quando a animação precisa do próximo quadro (segundos desde o início).
    pub(crate) fn sync(&mut self, ui: &mut Ui, proxy: &EventLoopProxy<()>, now: f64, scale: f32) -> Option<f64> {
        if !self.handler {
            self.handler = true;
            #[cfg(target_os = "linux")]
            linux_menu::listen(proxy.clone());
            let proxy = std::sync::Mutex::new(proxy.clone());
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                let (id, kind, p) = match event {
                    TrayIconEvent::Click { id, position, button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => (id, TrayEventKind::Click, position),
                    TrayIconEvent::Click { id, position, button: MouseButton::Right, button_state: MouseButtonState::Up, .. } => {
                        (id, TrayEventKind::RightClick, position)
                    }
                    TrayIconEvent::DoubleClick { id, position, button: MouseButton::Left, .. } => (id, TrayEventKind::DoubleClick, position),
                    _ => return,
                };
                let Ok(id) = id.0.parse::<u64>() else { return };
                if let Ok(mut q) = EVENTS.lock() {
                    q.push((id, kind, p.x, p.y));
                }
                if let Ok(p) = proxy.lock() {
                    let _ = p.send_event(());
                }
            }));
        }
        let specs = ui.trays();
        let mut next: Option<f64> = None;
        // Um GUID por ícone: o Windows recusa o segundo com o mesmo (e o mesmo `uID` em dois
        // ícones mistura o lugar lembrado dos dois).
        for (i, (_, a)) in specs.iter().enumerate() {
            if specs[..i].iter().any(|(_, b)| (a.guid.is_some() && a.guid == b.guid) || (a.uid != 0 && a.uid == b.uid)) {
                aylis_core::stderr_line!("aylis: TrayIcon: dois ícones com o mesmo guid ou tray_uid");
            }
        }
        for (id, spec) in &specs {
            let frames = spec.icons.len().max(1);
            let interval = (spec.interval_ms.max(16) as f64) / 1000.0;
            let frame = if frames > 1 { ((now / interval) as usize) % frames } else { 0 };
            if frames > 1 && spec.visible {
                let at = ((now / interval).floor() + 1.0) * interval;
                next = Some(next.map_or(at, |n: f64| n.min(at)));
            }
            let key = (
                frame,
                spec.badge.clone(),
                spec.badge_color,
                spec.icons.get(frame).map_or(0, |b| b.len()),
                tray_pixels(scale),
                spec.badge_position,
                (spec.badge_size * 1000.0) as u32,
            );
            let balloon = spec.balloon.as_ref().map_or(0, |b| b.serial);
            if self.hosted.get(id).is_some_and(|h| h.identity != (spec.guid, spec.uid)) {
                // Sai antes de registrar o novo: o mesmo GUID não pode estar em dois ícones.
                self.hosted.remove(id);
            }
            match self.hosted.get_mut(id) {
                Some(h) => {
                    if h.shown != key {
                        let _ = h.icon.set_icon(make_icon(spec, frame, scale));
                        h.shown = key;
                    }
                    if h.tooltip != spec.tooltip {
                        let _ = h.icon.set_tooltip(Some(&spec.tooltip));
                        h.tooltip = spec.tooltip.clone();
                    }
                    if h.visible != spec.visible {
                        let _ = h.icon.set_visible(spec.visible);
                        h.visible = spec.visible;
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let entries = ui.tray_menu(*id);
                        if h.menu != entries {
                            linux_menu::set(&h.icon, *id, &entries);
                            h.menu = entries;
                        }
                    }

                }
                None => {
                    let mut builder = TrayIconBuilder::new().with_id(id.to_u64().to_string());
                    if let Some(icon) = make_icon(spec, frame, scale) {
                        builder = builder.with_icon(icon);
                    }
                    if !spec.tooltip.is_empty() {
                        builder = builder.with_tooltip(&spec.tooltip);
                    }
                    // A identidade fixa (o lugar na barra ou no "^" que o Windows lembra); o
                    // macOS ignora as duas.
                    if let Some(guid) = spec.guid {
                        builder = builder.with_guid(guid);
                    }
                    if spec.uid != 0 {
                        builder = builder.with_uid(spec.uid);
                    }
                    match builder.build() {
                        Ok(icon) => {
                            let _ = icon.set_visible(spec.visible);
                            #[cfg(target_os = "linux")]
                            let menu = {
                                let entries = ui.tray_menu(*id);
                                linux_menu::set(&icon, *id, &entries);
                                entries
                            };
                            self.hosted.insert(
                                *id,
                                Hosted {
                                    icon,
                                    shown: key,
                                    tooltip: spec.tooltip.clone(),
                                    visible: spec.visible,
                                    identity: (spec.guid, spec.uid),
                                    #[cfg(target_os = "linux")]
                                    menu,
                                },
                            );
                        }
                        Err(e) => aylis_core::stderr_line!("aylis: TrayIcon: {e}"),
                    }
                }
            }
            // O balão pedido (também antes de o ícone existir) aparece uma vez.
            if let (Some(b), Some(h)) = (&spec.balloon, self.hosted.get(id)) {
                if self.balloons.get(id) != Some(&balloon) {
                    self.balloons.insert(*id, balloon);
                    show_balloon(&h.icon, &b.title, &b.text);
                }
            }
        }
        self.hosted.retain(|id, _| specs.iter().any(|(s, _)| s == id));
        self.balloons.retain(|id, _| self.hosted.contains_key(id));
        let events = EVENTS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        for (id, kind, x, y) in events {
            let id = ComponentId::from_u64(id);
            ui.send_message(id, &TrayEvent { kind, screen: PointF::new(x as f32, y as f32), scale });
        }
        next
    }
}

/// O balão clássico (`NIF_INFO`) colado ao ícone. Só no Windows: nas outras, o `TrayIcon` nem
/// pede (cai no aviso do sistema).
fn show_balloon(icon: &TrayIcon, title: &str, text: &str) {
    #[cfg(windows)]
    if let Err(e) = icon.show_balloon(title, text) {
        aylis_core::stderr_line!("aylis: TrayIcon: balão: {e}");
    }
    #[cfg(not(windows))]
    let _ = (icon, title, text);
}

/// Linux: o painel (o StatusNotifierItem) mostra o menu ele mesmo, pelo dbusmenu, e o Wayland
/// não deixa o app pôr uma janela no ponto do clique. Os itens do `TrayIcon` viram o menu do
/// painel, e o escolhido volta ao componente como `TrayEventKind::MenuItem` com a posição dele.
/// O `on_context` não é perguntado: quem abre o menu é o painel.
#[cfg(target_os = "linux")]
mod linux_menu {
    use aylis_core::{ComponentId, TrayEventKind, TrayMenuEntry};
    use tray_icon::TrayIcon;
    use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use winit::event_loop::EventLoopProxy;

    /// O id de cada item: `<componente>:<posição>`.
    fn item_id(tray: ComponentId, index: usize) -> String {
        format!("{}:{index}", tray.to_u64())
    }

    /// O item escolhido no menu do painel volta pela mesma fila dos cliques.
    pub(super) fn listen(proxy: EventLoopProxy<()>) {
        let proxy = std::sync::Mutex::new(proxy);
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let Some((tray, index)) = event.id.0.split_once(':') else { return };
            let (Ok(tray), Ok(index)) = (tray.parse::<u64>(), index.parse::<usize>()) else { return };
            if let Ok(mut q) = super::EVENTS.lock() {
                q.push((tray, TrayEventKind::MenuItem(index), 0.0, 0.0));
            }
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(());
            }
        })));
    }

    /// Põe os itens como o menu do ícone (sem itens, nenhum menu).
    pub(super) fn set(icon: &TrayIcon, tray: ComponentId, entries: &[TrayMenuEntry]) {
        if entries.is_empty() {
            icon.set_menu(None);
            return;
        }
        let menu = Menu::new();
        let mut i = 0;
        build(entries, &mut i, 0, tray, &|item| {
            let _ = menu.append(item);
        });
        icon.set_menu(Some(Box::new(menu)));
    }

    /// Os itens do nível `depth` a partir de `i`; o item seguido de outros mais fundos abre um
    /// submenu com eles.
    fn build(entries: &[TrayMenuEntry], i: &mut usize, depth: usize, tray: ComponentId, append: &dyn Fn(&dyn IsMenuItem)) {
        while let Some(e) = entries.get(*i).filter(|e| e.depth == depth) {
            let index = *i;
            *i += 1;
            if e.separator {
                append(&PredefinedMenuItem::separator());
            } else if entries.get(index + 1).is_some_and(|next| next.depth > depth) {
                let sub = Submenu::with_id(item_id(tray, index), &e.text, true);
                build(entries, i, depth + 1, tray, &|item| {
                    let _ = sub.append(item);
                });
                append(&sub);
            } else if e.checked {
                append(&CheckMenuItem::with_id(item_id(tray, index), &e.text, e.enabled && !e.header, true, None));
            } else {
                append(&MenuItem::with_id(item_id(tray, index), &e.text, e.enabled && !e.header, None));
            }
        }
        // Um nível mais fundo sem item que o abra (a lista começa recuada): os itens soltos.
        while entries.get(*i).is_some_and(|e| e.depth > depth) {
            build(entries, i, entries[*i].depth, tray, append);
        }
    }

    /// O menu do painel com um submenu, um item marcado e uma divisória, e os ids pela posição
    /// na lista (a mesma do `Ui::tray_menu`).
    #[test]
    fn the_entries_become_the_panel_menu_with_submenus() {
        use tray_icon::menu::MenuItemKind;
        let entry = |text: &str, depth: usize| TrayMenuEntry { text: text.into(), enabled: true, depth, ..Default::default() };
        let entries = vec![
            entry("Abrir", 0),
            TrayMenuEntry { separator: true, ..Default::default() },
            TrayMenuEntry { header: true, enabled: false, ..entry("Gravar", 0) },
            entry("Tela", 1),
            TrayMenuEntry { checked: true, ..entry("Janela", 1) },
            entry("Sair", 0),
        ];
        let tray = ComponentId::from_u64(7);
        let menu = Menu::new();
        let mut i = 0;
        build(&entries, &mut i, 0, tray, &|item| {
            let _ = menu.append(item);
        });
        let items = menu.items();
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[1], MenuItemKind::Predefined(_)));
        let MenuItemKind::Submenu(sub) = &items[2] else { panic!("o submenu") };
        assert_eq!(sub.text(), "Gravar");
        let inner = sub.items();
        assert_eq!(inner.len(), 2);
        assert_eq!(inner[0].id().0, "7:3");
        let MenuItemKind::Check(check) = &inner[1] else { panic!("o marcado") };
        assert!(check.is_checked());
        assert_eq!(items[3].id().0, "7:5");
    }
}
