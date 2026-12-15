//! A linha reciclada da `VirtualList` com `measure_items` tem a altura do conteúdo novo
//! também quando o conteúdo está num filho solto (`auto_size`) de um `FlowLayout`: o
//! `content_height` media esse filho pela altura do último layout, que logo depois do
//! `on_bind` ainda era a do item anterior da linha.

use aylis_controls::*;
use aylis_core::*;

/// O texto do item `i`: um em cada sete é comprido (cerca de 1000 px na largura da lista).
fn text(i: usize) -> String {
    if i % 7 == 0 {
        "uma mensagem comprida que quebra em várias linhas ".repeat(40)
    } else {
        format!("oi {i}")
    }
}

/// A lista de 40 itens com `measure_items`. O modelo: um painel com o contêiner `lytContent`
/// em cima e, dentro dele, o painel `pnlText` (`auto_size`) com o rótulo `lblText` (`wrap`,
/// `auto_size`). Com `flow`, o `lytContent` é um `FlowLayout` e o `pnlText` fica solto nele;
/// sem, o `lytContent` é um `Panel` e o `pnlText` fica em cima.
fn scene(ui: &mut Ui, flow: bool) -> ComponentId {
    aylis_controls::register(ui);
    let form = ui.add_root(Form::new("frmChat", 400.0, 400.0));
    let list = ui.add(VirtualList::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 300.0, 300.0);
    let template = ui.add(Panel::new(300.0, 40.0), list);
    ui.set_prop(template, "padding", Bounds::all(0.0)).unwrap();
    let content = if flow { ui.add(FlowLayout::default(), template) } else { ui.add(Panel::new(300.0, 20.0), template) };
    ui.set_name(content, "lytContent").unwrap();
    ui.set_prop(content, "align", "top").unwrap();
    ui.set_prop(content, "auto_size", true).unwrap();
    ui.set_prop(content, "padding", Bounds::all(0.0)).unwrap();
    let panel = ui.add(Panel::new(280.0, 20.0), content);
    ui.set_name(panel, "pnlText").unwrap();
    ui.set_prop(panel, "auto_size", true).unwrap();
    ui.set_prop(panel, "padding", Bounds::all(0.0)).unwrap();
    if !flow {
        ui.set_prop(panel, "align", "top").unwrap();
    }
    let label = ui.add(Label::new(""), panel);
    ui.set_name(label, "lblText").unwrap();
    ui.set_prop(label, "align", "top").unwrap();
    ui.set_prop(label, "wrap", true).unwrap();
    ui.set_prop(label, "auto_size", true).unwrap();
    ui.set_prop(label, "margins", Bounds::all(0.0)).unwrap();
    ui.set_prop(list, "item_height", 40.0).unwrap();
    ui.set_prop(list, "measure_items", true).unwrap();
    ui.on(list, "on_bind", |ui, list, args| {
        let EventArgs::Value(PropValue::Int(i)) = args else { return };
        let label = VirtualList::part_named(ui, list, *i as usize, "lblText").unwrap();
        let _ = ui.set_prop(label, "text", text(*i as usize));
    });
    ui.set_prop(list, "item_count", 40i64).unwrap();
    frames(ui);
    list
}

fn frames(ui: &mut Ui) {
    for _ in 0..3 {
        ui.tick();
        ui.layout();
    }
}

/// Rola a lista do fim ao começo, um item por vez, e devolve as linhas à vista cuja altura
/// guardada (`item_span`) difere da do conteúdo (`content_height`).
fn scroll_and_check(ui: &mut Ui, list: ComponentId) -> Vec<String> {
    let mut errors = Vec::new();
    for target in (0..40).rev() {
        VirtualList::scroll_to_item(ui, list, target, ScrollAlign::Start, 0.0, false);
        frames(ui);
        for i in VirtualList::visible(ui, list) {
            let row = VirtualList::item(ui, list, i).unwrap();
            let width = ui.control(row).unwrap().bounds().width;
            let content = ui.content_height(row, width).unwrap();
            let span = VirtualList::item_span(ui, list, i).unwrap().1;
            if (span - content).abs() >= 1.0 {
                errors.push(format!("item {i} (rolando até {target}): guardado {span}, conteúdo {content}"));
            }
        }
    }
    errors
}

#[test]
fn without_flow_layout_the_row_has_the_content_height() {
    let mut ui = Ui::new();
    let list = scene(&mut ui, false);
    let errors = scroll_and_check(&mut ui, list);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn with_flow_layout_the_recycled_row_has_the_content_height() {
    let mut ui = Ui::new();
    let list = scene(&mut ui, true);
    let errors = scroll_and_check(&mut ui, list);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
