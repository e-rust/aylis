//! TrayIcon: a descrição para a plataforma, os cliques e o menu próprio.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

#[test]
fn spec_clicks_and_menu() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("app", 400.0, 300.0));
    ui.show(form).unwrap();
    let mut tray = TrayIcon::default();
    tray.hint = "Meu app".into();
    tray.badge = "3".into();
    tray.menu_items = r#"[{"text":"Abrir"},{"separator":true},{"text":"Sair"}]"#.into();
    tray.menu_theme = "dark".into();
    let tray = ui.add(tray, form);

    let specs = ui.trays();
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0].1.tooltip, "Meu app");
    assert_eq!(specs[0].1.badge, "3");

    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_click", "on_menu"] {
        let log = log.clone();
        ui.on(tray, event, move |_, _, args| {
            log.borrow_mut().push(match args {
                EventArgs::Text(t) => format!("{event}:{t}"),
                _ => event.to_string(),
            })
        });
    }
    ui.send_message(tray, &TrayEvent { kind: TrayEventKind::Click, screen: PointF::new(1800.0, 1050.0), scale: 1.5 });
    ui.process_posted();
    assert_eq!(log.borrow().as_slice(), ["on_click"]);

    // Clique direito: o menu abre acima do ponto, por cima de tudo e fora da barra de tarefas.
    ui.send_message(tray, &TrayEvent { kind: TrayEventKind::RightClick, screen: PointF::new(1800.0, 1050.0), scale: 1.5 });
    ui.process_posted();
    let menu = *ui.open_forms().last().unwrap();
    assert_ne!(menu, form);
    assert_eq!(ui.get_prop(menu, "topmost").unwrap(), PropValue::Bool(true));
    assert_eq!(ui.get_prop(menu, "show_in_taskbar").unwrap(), PropValue::Bool(false));
    let p = ui.window_placement(menu).unwrap();
    assert!(p.y + p.height as i32 <= 1050 && p.x + p.width as i32 <= 1800, "{p:?}");

    // Escolher "Sair" (o terceiro item, depois da linha).
    ui.update_layout();
    let at = PointF::new(40.0, 4.0 + 32.0 + 9.0 + 16.0);
    let e = PointerEvent { position: at, button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(menu, e);
    ui.pointer_up(menu, e);
    ui.process_posted();
    assert_eq!(log.borrow().last().unwrap(), "on_menu:Sair");
    assert!(!ui.is_open(menu), "o menu fecha ao escolher");
}

/// Abre o menu de `items` no ponto (1800, 1050) com escala 1 e devolve o form do menu.
fn open_tray_menu(ui: &mut Ui, items: &str) -> ComponentId {
    let form = ui.add_root(Form::new("app", 400.0, 300.0));
    ui.show(form).unwrap();
    let mut tray = TrayIcon::default();
    tray.menu_items = items.into();
    let tray = ui.add(tray, form);
    ui.send_message(tray, &TrayEvent { kind: TrayEventKind::RightClick, screen: PointF::new(1800.0, 1050.0), scale: 1.0 });
    ui.process_posted();
    *ui.open_forms().last().unwrap()
}

const ITEMS: &str = r#"[{"text":"Abrir"},{"separator":true},{"text":"Sair"}]"#;

/// Sem medidas no tema, o menu de sempre: 220 de largura, item de 32 e divisória de 9.
#[test]
fn the_tray_menu_keeps_its_sizes_without_theme_tokens() {
    let mut ui = Ui::new();
    let menu = open_tray_menu(&mut ui, ITEMS);
    let p = ui.window_placement(menu).unwrap();
    assert_eq!((p.width, p.height), (220, 32 + 9 + 32 + 8));
}

/// O estilo `PopupMenu` dá a largura, a altura do item e a da divisória; os cliques seguem as
/// linhas novas.
#[test]
fn the_tray_menu_sizes_come_from_the_popup_menu_style() {
    let mut ui = Ui::new();
    let mut theme = ui.theme().clone();
    let props = StyleProps { width: Some(300.0), item_height: Some(40.0), separator_height: Some(13.0), ..Default::default() };
    theme.styles.insert("PopupMenu".into(), Style::new(props));
    ui.set_theme(theme);
    let menu = open_tray_menu(&mut ui, ITEMS);
    let p = ui.window_placement(menu).unwrap();
    assert_eq!((p.width, p.height), (300, 40 + 13 + 40 + 8));
    assert_eq!(ui.theme().menu_metrics().item_height, Some(40.0));

    let chosen: Rc<RefCell<Vec<String>>> = Rc::default();
    let tray = *ui.children(ui.open_forms()[0]).last().unwrap();
    let log = chosen.clone();
    ui.on(tray, "on_menu", move |_, _, args| {
        if let EventArgs::Text(t) = args {
            log.borrow_mut().push(t.clone());
        }
    });
    ui.update_layout();
    // No item de 32 de antes já é a divisória (4 + 40 + 13): "Sair" começa em 57.
    let e = PointerEvent { position: PointF::new(40.0, 4.0 + 40.0 + 13.0 + 20.0), button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(menu, e);
    ui.pointer_up(menu, e);
    ui.process_posted();
    assert_eq!(chosen.borrow().as_slice(), ["Sair"]);
}

/// Sem largura no estilo, o texto mais longo alarga o menu (e o curto não o estreita).
#[test]
fn the_tray_menu_grows_for_the_longest_text() {
    let mut ui = Ui::new();
    let long = "Abrir a janela principal do aplicativo com todas as opções";
    let menu = open_tray_menu(&mut ui, &format!(r#"[{{"text":"{long}"}},{{"text":"Sair"}}]"#));
    let width = ui.window_placement(menu).unwrap().width as f32;
    let font = ui.theme().resolve(&["TrayMenuList"], "", ControlState::default()).font;
    let text = ui.measure_text(long, &TextStyle { font, ..Default::default() }).width;
    assert!(width > 220.0 && width >= 4.0 + 30.0 + text + 4.0, "o texto não cabe: {width} para {text}");
}

/// Um ícone de 32 × 32 transparente com o selo `badge` no canto `position`.
fn badge_pixels(badge: &str, position: aylis_core::tray::BadgePosition, size: f32) -> Vec<u8> {
    let mut px = vec![0u8; 32 * 32 * 4];
    aylis_core::tray::draw_badge(&mut px, 32, 32, badge, Color::rgb(200, 30, 30), size, position);
    px
}

fn alpha(px: &[u8], x: usize, y: usize) -> u8 {
    px[(y * 32 + x) * 4 + 3]
}

/// O selo sai suavizado (a borda tem pixels de alfa intermediário) e no canto pedido.
#[test]
fn the_badge_is_antialiased_and_goes_to_the_chosen_corner() {
    use aylis_core::tray::BadgePosition;
    let px = badge_pixels("•", BadgePosition::TopRight, 0.6);
    let partial = px.chunks_exact(4).filter(|p| p[3] > 0 && p[3] < 255).count();
    assert!(partial >= 8, "a borda suavizada tem pixels de alfa intermediário ({partial})");
    // Canto de cima à direita: cheio ali, vazio nos outros três.
    assert_eq!(alpha(&px, 31 - 9, 9), 255);
    assert_eq!(alpha(&px, 3, 3), 0);
    assert_eq!(alpha(&px, 3, 28), 0);
    assert_eq!(alpha(&px, 28, 28), 0);
    for (position, (x, y)) in [
        (BadgePosition::TopLeft, (9, 9)),
        (BadgePosition::BottomLeft, (9, 22)),
        (BadgePosition::BottomRight, (22, 22)),
    ] {
        let px = badge_pixels("3", position, 0.6);
        assert_eq!(alpha(&px, x, y), 255, "{position:?}");
        // O canto oposto fica vazio.
        assert_eq!(alpha(&px, 31 - x, 31 - y), 0, "{position:?}");
    }
    // O `badge_size` maior cobre mais pixels.
    let count = |px: &[u8]| px.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert!(count(&badge_pixels("•", BadgePosition::TopRight, 1.0)) > count(&px));
    // Sem selo, nada.
    assert!(badge_pixels("", BadgePosition::TopRight, 0.6).iter().all(|&b| b == 0));
}

/// O canto, o tamanho e o estilo do balão vão ao registro como enums e à descrição da plataforma.
#[test]
fn the_badge_position_size_and_balloon_style_are_properties() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("app", 400.0, 300.0));
    let tray = ui.add(TrayIcon::default(), form);
    let kind = |name: &str| ui.prop_info(tray, name).unwrap().kind;
    assert_eq!(kind("badge_position"), PropKind::Enum(&["top_right", "top_left", "bottom_right", "bottom_left"]));
    assert_eq!(kind("balloon_style"), PropKind::Enum(&["toast", "classic"]));
    assert_eq!(ui.get_prop(tray, "badge_position").unwrap(), PropValue::Enum("top_right".into()));
    assert_eq!(ui.get_prop(tray, "balloon_style").unwrap(), PropValue::Enum("toast".into()));
    assert_eq!(ui.get_prop(tray, "badge_size").unwrap(), PropValue::Float(0.6f32 as f64));

    ui.set_prop(tray, "badge_position", PropValue::Enum("bottom_left".into())).unwrap();
    ui.set_prop(tray, "badge_size", 0.8).unwrap();
    let spec = &ui.trays()[0].1;
    assert_eq!(spec.badge_position, aylis_core::tray::BadgePosition::BottomLeft);
    assert!((spec.badge_size - 0.8).abs() < 1e-6);
    // Fora da faixa, cortado.
    ui.set_prop(tray, "badge_size", 5.0).unwrap();
    assert!(ui.trays()[0].1.badge_size <= 1.0);
}

/// Sem `icons`, o ícone entregue à plataforma é o do app.
#[test]
fn without_icons_the_tray_uses_the_app_icon() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("app", 400.0, 300.0));
    ui.add(TrayIcon::default(), form);
    assert!(ui.trays()[0].1.icons.is_empty(), "sem ícone do app, a plataforma usa o dela");
    let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
    ui.set_app_icon(Some(png.clone()));
    assert_eq!(ui.trays()[0].1.icons.iter().map(|b| b.as_slice()).collect::<Vec<_>>(), [png.as_slice()]);
    // O trocado pelo app (`set_window_icon`) vence o do projeto.
    let other = vec![9, 9, 9];
    ui.set_window_icon(Some(other.clone()));
    assert_eq!(ui.trays()[0].1.icons[0].as_slice(), other.as_slice());
}

/// O balão `classic` vai à plataforma com o ícone (só no Windows); o `toast`, ao aviso.
#[test]
fn the_classic_balloon_goes_with_the_tray_spec() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("app", 400.0, 300.0));
    let tray = ui.add(TrayIcon::default(), form);
    TrayIcon::show_balloon(&mut ui, tray, "Título", "Texto").unwrap();
    assert!(ui.trays()[0].1.balloon.is_none(), "o toast não passa pelo ícone");
    ui.set_prop(tray, "balloon_style", PropValue::Enum("classic".into())).unwrap();
    TrayIcon::show_balloon(&mut ui, tray, "Título", "Texto").unwrap();
    let balloon = ui.trays()[0].1.balloon.clone();
    if cfg!(windows) {
        let b = balloon.expect("o balão clássico");
        assert_eq!((b.title.as_str(), b.text.as_str()), ("Título", "Texto"));
        TrayIcon::show_balloon(&mut ui, tray, "Outro", "").unwrap();
        assert_ne!(ui.trays()[0].1.balloon.clone().unwrap().serial, b.serial, "cada pedido muda o serial");
    } else {
        assert!(balloon.is_none(), "fora do Windows, cai no toast");
    }
}

/// Com zoom no app, o menu da bandeja fica a 100% e inteiro na janela dele (a janela saía com o
/// tamanho de 100% e o conteúdo ampliado: os últimos itens sumiam).
#[test]
fn the_menu_ignores_the_app_zoom() {
    for (zoom, scale) in [(1.0, 1.0), (1.5, 1.0), (2.0, 1.5), (0.75, 1.0)] {
        let mut ui = Ui::new();
        let form = ui.add_root(Form::new("app", 400.0, 300.0));
        ui.show(form).unwrap();
        ui.set_zoom(zoom);
        let mut tray = TrayIcon::default();
        tray.menu_items = r#"[{"text":"Abrir"},{"separator":true},{"text":"Sair"}]"#.into();
        let tray = ui.add(tray, form);
        ui.send_message(tray, &TrayEvent { kind: TrayEventKind::RightClick, screen: PointF::new(1800.0, 1050.0), scale });
        ui.process_posted();
        let menu = *ui.open_forms().last().unwrap();
        assert!((ui.form_zoom(menu) - 1.0).abs() < 0.001, "zoom {zoom}: {}", ui.form_zoom(menu));
        let p = ui.window_placement(menu).unwrap();
        assert_eq!((p.width, p.height), ((220.0 * scale) as u32, (81.0 * scale) as u32), "zoom {zoom}");
    }
}
