//! O `Badge` solto do tamanho do conteúdo: `auto_width` (a largura) e `auto_size` (as duas
//! medidas), com o texto, o ícone, a bolinha e o padding do estilo.

use aylis_controls::{Badge, Form, Panel};
use aylis_core::{Align, ComponentId, TextStyle, Ui};

const SHORT: &str = "ok";
const LONG: &str = "um texto bem mais comprido";

fn ui() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(aylis_skia::SkiaRenderer::new().text_service()));
    let form = ui.add_root(Form::new("frm", 600.0, 300.0));
    (ui, form)
}

fn badge(ui: &mut Ui, form: ComponentId, text: &str, align: Align, prop: &str) -> ComponentId {
    let id = ui.add(Badge::new(text), form);
    ui.control_mut(id).unwrap().set_align(align);
    if !prop.is_empty() {
        ui.set_prop(id, prop, true).unwrap();
    }
    ui.layout();
    id
}

fn width(ui: &Ui, id: ComponentId) -> f32 {
    ui.control(id).unwrap().width()
}

/// O texto e o padding do estilo, sem mais nada.
fn content(ui: &Ui, id: ComponentId, text: &str) -> f32 {
    let style = TextStyle { font: ui.font_of(id), ..Default::default() };
    ui.measure_text(text, &style).width + ui.style_padding(id).horizontal()
}

#[test]
fn the_width_follows_the_text() {
    for align in [Align::Left, Align::Right, Align::None] {
        for prop in ["auto_width", "auto_size"] {
            let (mut ui, form) = ui();
            let id = badge(&mut ui, form, SHORT, align, prop);
            for text in [SHORT, LONG, SHORT] {
                // Só o `update_layout`, como no app: trocar o texto já pede o layout.
                ui.set_prop(id, "text", text).unwrap();
                ui.update_layout();
                let (w, c) = (width(&ui, id), content(&ui, id, text));
                assert!(w >= c && w <= c + 2.5, "{align:?} {prop} {text:?}: {w}, e o conteúdo {c}");
            }
        }
    }
    // Sem as propriedades, a largura do form, como sempre.
    let (mut ui, form) = ui();
    let id = badge(&mut ui, form, LONG, Align::Left, "");
    assert_eq!((width(&ui, id), ui.control(id).unwrap().height()), (72.0, 22.0));
}

#[test]
fn the_dot_the_icon_and_the_font_count() {
    let (mut ui, form) = ui();
    let id = badge(&mut ui, form, LONG, Align::None, "auto_size");
    let (plain, height) = (width(&ui, id), ui.control(id).unwrap().height());
    let measure = |ui: &mut Ui, prop: &str, value: aylis_core::PropValue| {
        ui.set_prop(id, prop, value).unwrap();
        ui.update_layout();
        width(ui, id)
    };
    let dot = measure(&mut ui, "dot", true.into());
    assert!((dot - plain - 13.0).abs() <= 1.0, "a bolinha e o vão: {plain} -> {dot}");
    let icon = measure(&mut ui, "icon", "check".into());
    let side = (ui.font_of(id).size * 1.1).round();
    assert!((icon - dot - side - 4.0).abs() <= 1.0, "o ícone e o vão: {dot} -> {icon}");
    let big = measure(&mut ui, "font_size", 30.0.into());
    assert!(big > icon * 1.5, "a fonte maior: {icon} -> {big}");
    assert!(ui.control(id).unwrap().height() > height, "e a altura, com o auto_size");
    assert!(measure(&mut ui, "text", "".into()) < icon, "sem texto, só a bolinha e o ícone");
}

/// O `auto_width` não mexe na altura, e o `max_width` vale.
#[test]
fn the_height_and_the_limits_are_kept() {
    let (mut ui, form) = ui();
    let id = badge(&mut ui, form, LONG, Align::None, "auto_width");
    assert_eq!(ui.control(id).unwrap().height(), 22.0);
    ui.set_prop(id, "max_width", 60.0).unwrap();
    ui.update_layout();
    assert_eq!(width(&ui, id), 60.0);
}

/// Preso a um `target`, o tamanho continua o de antes, com ou sem as propriedades.
#[test]
fn an_attached_badge_keeps_its_own_size() {
    let (mut ui, form) = ui();
    let target = ui.add(Panel::new(80.0, 40.0), form);
    let mut sizes = Vec::new();
    for prop in ["", "auto_width", "auto_size"] {
        let id = badge(&mut ui, form, "", Align::None, prop);
        ui.set_prop(id, "target", target).unwrap();
        ui.set_prop(id, "text", "99+").unwrap();
        ui.update_layout();
        let cb = ui.control(id).unwrap();
        sizes.push((cb.width(), cb.height()));
    }
    assert!(sizes.iter().all(|s| *s == sizes[0]), "{sizes:?}");
}
