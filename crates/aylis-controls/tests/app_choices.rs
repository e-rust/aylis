//! As escolhas do app que nascem desligadas (ou como sempre foram): o `show_mnemonic` do Label, o
//! `close_to_tray` do Form e o `dialogs_in_window` do ApplicationEvents.

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::{Form, Label, confirm_with};
use aylis_core::{Align, ComponentId, Key, KeyEvent, Modifiers, PointF, PointerEvent, RectF, Ui, WindowCommand};

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("F", 400.0, 300.0));
    ui.set_main_form(form);
    ui.show(form).unwrap();
    (ui, form)
}

/// `R&D`: com o atalho, o `&` some e o Alt+D leva ao campo; sem ele, o texto é medido inteiro e o
/// Alt+D não faz nada.
#[test]
fn a_label_without_the_mnemonic_keeps_the_ampersand() {
    let (mut ui, form) = setup();
    let label = ui.add(Label::new("R&D"), form);
    ui.control_mut(label).unwrap().set_align(Align::Left).set_auto_size(true);
    let edit = ui.create("Edit", Some(form)).unwrap();
    ui.set_prop(label, "focus_control", edit).unwrap();
    ui.layout();
    let with = ui.bounds(label).unwrap().width;
    let press = |ui: &mut Ui| {
        ui.clear_focus(form);
        ui.key_down(form, KeyEvent { key: Key::Char('d'), modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() });
        ui.focused(form)
    };
    assert_eq!(press(&mut ui), Some(edit));

    ui.set_prop(label, "show_mnemonic", false).unwrap();
    ui.layout();
    assert!(ui.bounds(label).unwrap().width > with + 2.0, "o & ocupa espaço: {with} e {}", ui.bounds(label).unwrap().width);
    assert_eq!(press(&mut ui), None, "sem atalho");
}

/// Fechar o principal com `close_to_tray` só esconde a janela; sem o ícone à vista, sem bandeja na
/// plataforma ou sem a opção, encerra como sempre.
#[test]
fn the_main_form_goes_to_the_tray_only_when_there_is_a_way_back() {
    let run = |option: bool, icon: Option<bool>, available: bool| {
        let (mut ui, form) = setup();
        ui.set_tray_available(available);
        if let Some(visible) = icon {
            let tray = ui.create("TrayIcon", Some(form)).unwrap();
            ui.set_prop(tray, "visible", visible).unwrap();
        }
        ui.set_prop(form, "close_to_tray", option).unwrap();
        let asked = Rc::new(Cell::new(false));
        let seen = asked.clone();
        ui.on(form, "on_close_query", move |_, _, _| seen.set(true));
        let closed = ui.close(form);
        let hidden = ui.take_window_commands().iter().any(|(f, c)| *f == form && matches!(c, WindowCommand::Hide));
        assert_eq!(hidden, !closed);
        assert_eq!(asked.get(), closed, "a pergunta só vale para fechar de verdade");
        assert_eq!(ui.close_requested(), closed);
        assert_eq!(ui.is_open(form), hidden);
        // O "Sair" do menu encerra sempre.
        ui.request_close();
        assert!(ui.close_requested());
        hidden
    };
    assert!(run(true, Some(true), true));
    assert!(!run(false, Some(true), true), "desligado por padrão");
    assert!(!run(true, Some(false), true), "o ícone escondido");
    assert!(!run(true, None, true), "sem ícone");
    assert!(!run(true, Some(true), false), "a plataforma sem bandeja");
}

fn inside(ui: &Ui, class: &str, dialog: ComponentId) -> Vec<RectF> {
    let within = |c: ComponentId| std::iter::successors(Some(c), |&c| ui.parent(c)).any(|c| c == dialog);
    ui.components().filter(|&c| ui.class_name(c) == Some(class) && c != dialog && within(c)).filter_map(|c| ui.absolute_rect(c)).collect()
}

/// `dialogs_in_window`: a caixa é um cartão dentro da janela ativa, com o foco, o Esc e o resultado
/// de sempre; o clique no fundo não fecha nem passa para o que está atrás.
#[test]
fn the_message_box_can_open_inside_the_window() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("F", 800.0, 600.0));
    ui.set_main_form(form);
    ui.show(form).unwrap();
    let behind = ui.add(aylis_controls::Button::new("Atrás"), form);
    ui.control_mut(behind).unwrap().set_position(20.0, 20.0);
    let clicks = Rc::new(Cell::new(0));
    let seen = clicks.clone();
    ui.on_click(behind, move |_, _| seen.set(seen.get() + 1));
    let app = ui.create("ApplicationEvents", Some(form)).unwrap();
    let answer: Rc<Cell<Option<bool>>> = Rc::default();
    let ask = |ui: &mut Ui, text: &str| {
        let answer = answer.clone();
        confirm_with(ui, "Apagar", text, &["Apagar", "Manter"], true, move |_, yes| answer.set(Some(yes)))
    };

    let own = ask(&mut ui, "Apagar esta conversa?");
    assert!(ui.is_open(own) && ui.root_of(own) == own, "desligado por padrão: uma janela à parte");
    ui.close(own);

    ui.set_prop(app, "dialogs_in_window", true).unwrap();
    let dialog = ask(&mut ui, "Apagar esta conversa?");
    ui.layout();
    assert_eq!(ui.root_of(dialog), form);
    assert_eq!(ui.open_forms(), [form]);
    let card = inside(&ui, "Panel", dialog)[0];
    assert!((card.center().x - 400.0).abs() < 1.0 && (card.center().y - 300.0).abs() < 1.0, "{card:?}");
    assert!(card.height < 200.0 && card.width < 560.0, "{card:?}");
    let buttons = inside(&ui, "Button", dialog);
    assert!(buttons.len() == 2 && buttons.iter().all(|b| b.x >= card.x && b.right() <= card.right() && b.bottom() <= card.bottom()), "{buttons:?}");
    // Perigosa: o foco começa no "Manter".
    let focused = ui.focused(form).unwrap();
    assert_eq!(ui.get_prop(focused, "text").unwrap().to_str().unwrap(), "Manter");
    if let Some(dir) = std::env::var_os("AYLIS_SNAPSHOT") {
        let png = renderer.render_png(800, 600, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
        std::fs::write(std::path::Path::new(&dir).join("dialog.png"), png).unwrap();
    }
    answer.set(None);
    let at = PointerEvent { position: PointF::new(40.0, 30.0), ..Default::default() };
    ui.pointer_down(form, at);
    ui.pointer_up(form, at);
    assert_eq!((clicks.get(), answer.get()), (0, None), "o clique no fundo não fecha nem passa");
    ui.key_down(form, KeyEvent { key: Key::Escape, ..Default::default() });
    ui.advance(0.1);
    assert_eq!(answer.get(), Some(false), "o Esc mantém");
    assert!(!ui.contains(dialog));
    ui.pointer_down(form, at);
    ui.pointer_up(form, at);
    assert_eq!(clicks.get(), 1);

    // O texto comprido rola dentro do cartão, que cabe na janela.
    let long = "Uma linha de texto comprida para a mensagem.\n".repeat(60);
    let dialog = ask(&mut ui, &long);
    ui.layout();
    let card = inside(&ui, "Panel", dialog)[0];
    assert!(card.y >= 20.0 && card.bottom() <= 580.0, "{card:?}");
    ui.close(dialog);
    ui.advance(0.1);

    // A janela escondida (na bandeja) não mostra nada: a caixa volta a ser uma janela.
    ui.set_form_hidden(form, true);
    let own = ask(&mut ui, "Sair?");
    assert_eq!(ui.root_of(own), own);
}
