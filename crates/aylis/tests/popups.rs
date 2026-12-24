//! O serviço de popup do núcleo (`aylis_core::popup`) em todas as classes que abrem uma camada:
//! perto de cada borda do form a camada cabe (e a lista não cobre o campo), o clique fora e o Esc
//! fecham, liberar o dono fecha, e abrir passa pela pintura por parte igual à inteira.

use aylis::core::{ComponentId, Key, KeyEvent, PointF, PointerButton, PointerEvent, PropValue, RectF, Ui};
use aylis::headless::Headless;

const FORM_W: f32 = 480.0;
const FORM_H: f32 = 360.0;

/// Como abrir a camada de uma classe.
#[derive(Clone, Copy)]
enum Open {
    /// Foco no dono e F4 (os campos com lista ou seletor).
    F4,
    /// Clique no ponto do dono, a partir do canto de baixo à direita (`dx`, `dy` para dentro).
    ClickFromEnd(f32, f32),
    /// O método `popup(dono)` do componente `name` (o Popover).
    PopupOf(&'static str),
    /// O método `open()` do próprio dono (a CommandPalette).
    Method,
}

struct Case {
    class: &'static str,
    /// O JSON do dono (sem `left`/`top`/`width`/`height`).
    owner: &'static str,
    /// Os outros componentes do form (o menu, o Popover).
    extra: &'static str,
    size: (f32, f32),
    open: Open,
    /// Ancorada no dono (perto da borda, ela tem de caber sem cobri-lo).
    anchored: bool,
    /// Liberar o dono fecha (não vale quando o dono é a própria camada).
    freed: bool,
}

fn cases() -> Vec<Case> {
    let field = |class, owner| Case { class, owner, extra: "", size: (180.0, 32.0), open: Open::F4, anchored: true, freed: true };
    vec![
        field("DateEdit", r#""class": "DateEdit""#),
        field("TimeEdit", r#""class": "TimeEdit""#),
        field("DateTimeEdit", r#""class": "DateTimeEdit""#),
        field("ComboBox", r#""class": "ComboBox", "items": ["Um", "Dois", "Três", "Quatro", "Cinco", "Seis", "Sete", "Oito", "Nove", "Dez", "Onze", "Doze"]"#),
        field("ColorEdit", r#""class": "ColorEdit""#),
        Case { class: "SpeedDial", owner: r#""class": "SpeedDial""#, extra: "", size: (56.0, 56.0), open: Open::ClickFromEnd(28.0, 28.0), anchored: true, freed: true },
        Case {
            class: "SplitButton",
            owner: r#""class": "SplitButton", "text": "Salvar", "popup_menu": "pmAcoes""#,
            extra: r#"{"class": "PopupMenu", "name": "pmAcoes", "children": [
                {"class": "MenuItem", "name": "mnuUm", "text": "Salvar como"},
                {"class": "MenuItem", "name": "mnuDois", "text": "Salvar uma cópia"},
                {"class": "MenuItem", "name": "mnuTres", "text": "Exportar"}]},"#,
            size: (160.0, 34.0),
            open: Open::ClickFromEnd(10.0, 17.0),
            anchored: true,
            freed: true,
        },
        Case {
            class: "Popover",
            owner: r#""class": "Button", "text": "Ajuda""#,
            extra: r#"{"class": "Popover", "name": "popAjuda", "width": 220, "height": 120, "visible": false, "children": [
                {"class": "Label", "name": "lblAjuda", "text": "Dica", "align": "client"}]},"#,
            size: (100.0, 32.0),
            open: Open::PopupOf("popAjuda"),
            anchored: true,
            freed: true,
        },
        Case {
            class: "CommandPalette",
            owner: r#""class": "CommandPalette", "visible": false, "items": [{"id": "open", "name": "Abrir"}, {"id": "save", "name": "Salvar"}]"#,
            extra: "",
            size: (300.0, 220.0),
            open: Open::Method,
            anchored: false,
            freed: false,
        },
    ]
}

fn form(case: &Case, at: PointF) -> String {
    format!(
        r#"{{"aylis": 1, "root": {{"class": "Form", "name": "frmPopups", "width": {FORM_W}, "height": {FORM_H}, "children": [
            {}
            {{"name": "owner", "left": {}, "top": {}, "width": {}, "height": {}, {}}},
            {{"class": "Edit", "name": "edtOutro", "left": 200, "top": 160, "width": 80, "height": 28}}
        ]}}}}"#,
        case.extra, at.x, at.y, case.size.0, case.size.1, case.owner
    )
}

/// Os quatro cantos, a 6 px da borda.
fn corners(case: &Case) -> Vec<(&'static str, PointF)> {
    let (w, h) = case.size;
    let (l, t, r, b) = (6.0, 6.0, FORM_W - w - 6.0, FORM_H - h - 6.0);
    vec![
        ("em cima à esquerda", PointF::new(l, t)),
        ("em cima à direita", PointF::new(r, t)),
        ("embaixo à esquerda", PointF::new(l, b)),
        ("embaixo à direita", PointF::new(r, b)),
    ]
}

fn key(ui: &mut Ui, root: ComponentId, key: Key) {
    ui.key_down(root, KeyEvent { key, ..Default::default() });
}

fn click(ui: &mut Ui, root: ComponentId, at: PointF) {
    let ev = PointerEvent { position: at, button: PointerButton::Primary, click_count: 1, ..Default::default() };
    ui.pointer_move(root, ev);
    ui.pointer_down(root, ev);
    ui.pointer_up(root, ev);
}

/// Abre a camada do dono (sem esperar o que vai pelo `post`).
fn open(ui: &mut Ui, owner: ComponentId, how: Open) {
    let root = ui.root_of(owner);
    match how {
        Open::F4 => {
            ui.set_focus(owner);
            key(ui, root, Key::F(4));
        }
        Open::ClickFromEnd(dx, dy) => {
            let r = ui.absolute_rect(owner).unwrap();
            click(ui, root, PointF::new(r.right() - dx, r.bottom() - dy));
        }
        Open::PopupOf(name) => {
            let pop = ui.find_in(root, name).unwrap();
            ui.invoke(pop, "popup", &[PropValue::Component(Some(owner))]).unwrap();
        }
        Open::Method => {
            ui.invoke(owner, "open", &[]).unwrap();
        }
    }
}

fn visible(ui: &Ui, id: ComponentId) -> bool {
    ui.control(id).is_some_and(|c| c.visible())
}

fn visible_layers(ui: &Ui, root: ComponentId) -> Vec<ComponentId> {
    ui.children(root).iter().copied().filter(|&c| visible(ui, c)).collect()
}

/// A área desenhada da camada: a dos painéis, no menu (a camada do menu cobre o form todo).
fn drawn_rect(ui: &Ui, layer: ComponentId) -> RectF {
    let rect = ui.absolute_rect(layer).unwrap();
    if ui.class_name(layer) != Some("MenuOverlay") {
        return rect;
    }
    let rows: Vec<RectF> = ui.access_items(layer).iter().filter_map(|i| i.rect).collect();
    assert!(!rows.is_empty(), "o menu abriu sem itens");
    rows.iter().skip(1).fold(rows[0], |a, r| a.union(*r))
}

fn inside(outer: RectF, inner: RectF) -> bool {
    inner.x >= outer.x - 0.5 && inner.y >= outer.y - 0.5 && inner.right() <= outer.right() + 0.5 && inner.bottom() <= outer.bottom() + 0.5
}

fn intersects(a: RectF, b: RectF) -> bool {
    a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5
}

/// Um ponto do form fora da camada e do dono.
fn outside(layer: RectF, owner: RectF) -> PointF {
    for y in [12.0, FORM_H / 2.0, FORM_H - 12.0] {
        for x in [12.0, FORM_W / 2.0, FORM_W - 12.0] {
            let p = PointF::new(x, y);
            if !layer.contains(p) && !owner.contains(p) {
                return p;
            }
        }
    }
    panic!("nenhum ponto fora de {layer:?} e {owner:?}");
}

/// Abre num form novo e devolve (headless, dono, camada).
fn opened(case: &Case, at: PointF, place: &str) -> (Headless, ComponentId, ComponentId) {
    let mut h = Headless::new();
    h.load_form(&form(case, at)).unwrap();
    h.settle();
    let owner = h.find("owner").unwrap();
    let root = h.ui.root_of(owner);
    let before = visible_layers(&h.ui, root);
    open(&mut h.ui, owner, case.open);
    h.settle();
    let layer = visible_layers(&h.ui, root).into_iter().rfind(|c| !before.contains(c));
    let layer = layer.unwrap_or_else(|| panic!("{} {place}: não abriu nada", case.class));
    (h, owner, layer)
}

#[test]
fn every_popup_fits_near_each_edge_and_closes() {
    let mut failures = Vec::new();
    for case in cases() {
        let mut places = corners(&case);
        if !case.anchored {
            places.truncate(1);
        }
        for (place, at) in places {
            let what = format!("{} {place}", case.class);
            // Cabe no form e, ancorada, não cobre o dono.
            let (mut h, owner, layer) = opened(&case, at, place);
            let root = h.ui.root_of(owner);
            let area = h.ui.absolute_rect(root).unwrap();
            let owner_rect = h.ui.absolute_rect(owner).unwrap();
            let drawn = drawn_rect(&h.ui, layer);
            if !inside(area, drawn) {
                failures.push(format!("{what}: a camada {drawn:?} sai do form {area:?}"));
            }
            // O SpeedDial é só o botão: as ações ficam fora dele.
            let anchor = if case.class == "SpeedDial" { owner_rect } else { owner_rect.inflate(-1.0) };
            if case.anchored && intersects(drawn, anchor) {
                failures.push(format!("{what}: a camada {drawn:?} cobre o dono {owner_rect:?}"));
            }

            // O clique fora fecha.
            click(&mut h.ui, root, outside(drawn, owner_rect));
            h.settle();
            if visible(&h.ui, layer) {
                failures.push(format!("{what}: o clique fora não fechou"));
            }

            // O Esc fecha, e o foco não fica numa camada fechada.
            let (mut h, owner, layer) = opened(&case, at, place);
            let root = h.ui.root_of(owner);
            key(&mut h.ui, root, Key::Escape);
            h.settle();
            if visible(&h.ui, layer) {
                failures.push(format!("{what}: o Esc não fechou"));
            }
            if let Some(f) = h.ui.focused(root) {
                if !visible(&h.ui, f) || f == layer {
                    failures.push(format!("{what}: depois do Esc o foco ficou na camada fechada"));
                }
            }

            // Liberar o dono fecha (a camada some junto ou se esconde).
            if case.freed {
                let (mut h, owner, layer) = opened(&case, at, place);
                h.ui.free(owner);
                h.settle();
                if visible(&h.ui, layer) {
                    failures.push(format!("{what}: liberar o dono deixou a camada aberta"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Esconder ou desabilitar o dono também fecha.
#[test]
fn hiding_or_disabling_the_owner_closes() {
    for prop in ["visible", "enabled"] {
        for case in cases().into_iter().filter(|c| c.freed) {
            let at = corners(&case)[0].1;
            let (mut h, owner, layer) = opened(&case, at, "em cima à esquerda");
            h.ui.set_prop(owner, prop, false).unwrap();
            h.settle();
            assert!(!visible(&h.ui, layer), "{}: {prop} = false no dono deixou a camada aberta", case.class);
        }
    }
}

/// Fechada, a camada não pega clique: o que estava embaixo recebe.
#[test]
fn a_closed_layer_does_not_take_clicks() {
    for case in cases().into_iter().filter(|c| c.anchored) {
        let at = corners(&case)[0].1;
        let (mut h, owner, layer) = opened(&case, at, "em cima à esquerda");
        let root = h.ui.root_of(owner);
        let drawn = drawn_rect(&h.ui, layer);
        key(&mut h.ui, root, Key::Escape);
        h.settle();
        let center = drawn.center();
        let hit = h.ui.hit_test(root, center);
        assert!(hit.is_none_or(|c| c != layer && !h.ui.is_ancestor(layer, c)), "{}: a camada fechada ainda pega o clique em {center:?}", case.class);
    }
}

/// Abrir perto da borda de baixo à direita (onde a camada vira para cima ou para o lado): a
/// pintura por parte é igual à inteira.
#[test]
fn opening_passes_the_partial_paint_check() {
    for case in cases() {
        let at = corners(&case)[3].1;
        let mut h = Headless::new();
        h.load_form(&form(&case, at)).unwrap();
        let how = case.open;
        if let Err(e) = h.check_partial_paint("owner", |ui, id| open(ui, id, how)) {
            panic!("{}: {e}", case.class);
        }
    }
}

/// As camadas que ficam no form (a gaveta e as folhas) só fecham com o clique fora quando o app
/// liga o `light_dismiss`; o padrão é como era (não muda forms existentes).
#[test]
fn sheets_close_on_outside_click_only_with_light_dismiss() {
    for class in ["NavigationDrawer", "BottomSheet", "SideSheet"] {
        for light in [false, true] {
            let json = format!(
                r#"{{"aylis": 1, "root": {{"class": "Form", "name": "frmFolha", "width": {FORM_W}, "height": {FORM_H}, "children": [
                    {{"class": "Edit", "name": "edtOutro", "left": 200, "top": 10, "width": 80, "height": 28}},
                    {{"class": "{class}", "name": "sheet", "light_dismiss": {light}}}
                ]}}}}"#
            );
            let mut h = Headless::new();
            h.load_form(&json).unwrap();
            let sheet = h.find("sheet").unwrap();
            h.ui.set_prop(sheet, "open", true).unwrap();
            h.settle();
            let root = h.ui.root_of(sheet);
            let r = h.ui.absolute_rect(sheet).unwrap();
            let at = outside(r, RectF::new(0.0, 0.0, 0.0, 0.0));
            click(&mut h.ui, root, at);
            h.settle();
            let open = h.ui.get_prop(sheet, "open").unwrap() == PropValue::Bool(true);
            assert_eq!(open, !light, "{class} light_dismiss = {light}: clique fora em {at:?} (folha em {r:?})");
        }
    }
}


/// O menu mais alto que o form (a lista de 30 abas do TabStrip) cabe e rola.
#[test]
fn a_menu_taller_than_the_form_fits_and_scrolls() {
    let json = format!(
        r#"{{"aylis": 1, "root": {{"class": "Form", "name": "frmAbas", "width": {FORM_W}, "height": {FORM_H}, "children": [
            {{"class": "TabStrip", "name": "tbsAbas", "left": 0, "top": 0, "width": {FORM_W}, "height": 40, "show_list": true}}
        ]}}}}"#
    );
    let mut h = Headless::new();
    h.load_form(&json).unwrap();
    let strip = h.find("tbsAbas").unwrap();
    let tabs: Vec<String> = (0..30).map(|i| format!(r#"{{"title": "Documento comprido {i}"}}"#)).collect();
    h.ui.set_prop(strip, "tabs", format!("[{}]", tabs.join(","))).unwrap();
    h.settle();
    let root = h.ui.root_of(strip);
    // O ▾ (na ponta direita) é achado pela pintura.
    let _ = h.render_rgba();
    h.click_at(FORM_W - 10.0, 20.0);
    let overlay = *h.ui.children(root).iter().rfind(|&&c| h.ui.class_name(c) == Some("MenuOverlay")).expect("o ▾ abriu a lista");
    let area = h.ui.absolute_rect(root).unwrap();
    let drawn = drawn_rect(&h.ui, overlay);
    assert!(inside(area, drawn), "a lista {drawn:?} sai do form {area:?}");
    let first = h.ui.access_items(overlay)[0].rect;
    // A roda rola o painel: a primeira linha sai da vista.
    let at = drawn.center();
    for _ in 0..5 {
        h.ui.wheel(root, aylis::core::WheelEvent { position: at, delta: PointF::new(0.0, -120.0), lines: false, ..Default::default() });
    }
    h.settle();
    assert_ne!(h.ui.access_items(overlay)[0].rect, first, "a roda rolou a lista");
    assert!(inside(area, drawn_rect(&h.ui, overlay)));
}

/// O Esc no Popover aberto ao lado de um botão fecha e devolve o foco ao botão.
#[test]
fn escape_on_a_popover_returns_the_focus_to_the_anchor() {
    let case = cases().into_iter().find(|c| c.class == "Popover").unwrap();
    let (mut h, owner, layer) = opened(&case, PointF::new(40.0, 40.0), "perto do canto");
    let root = h.ui.root_of(owner);
    assert_eq!(h.ui.focused(root), Some(layer), "o Popover pega o foco ao abrir");
    key(&mut h.ui, root, Key::Escape);
    h.settle();
    assert!(!visible(&h.ui, layer));
    assert_eq!(h.ui.focused(root), Some(owner), "o foco volta ao botão");
}

/// O SplitButton pelo teclado e pela automação: Espaço e Enter clicam a parte principal, o
/// `ui.click` também; Alt+↓ e F4 abrem o menu pelo serviço; o clique na seta só abre o menu.
#[test]
fn split_button_works_by_keyboard() {
    let case = cases().into_iter().find(|c| c.class == "SplitButton").unwrap();
    let mut h = Headless::new();
    h.load_form(&form(&case, PointF::new(40.0, 40.0))).unwrap();
    h.settle();
    let owner = h.find("owner").unwrap();
    let root = h.ui.root_of(owner);
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let c = clicks.clone();
    h.ui.on(owner, "on_click", move |_, _, _| c.set(c.get() + 1));
    let menu_open = |ui: &Ui| ui.children(root).iter().any(|&c| ui.class_name(c) == Some("MenuOverlay"));

    h.focus("owner").unwrap();
    h.press(Key::Enter);
    assert_eq!(clicks.get(), 1, "Enter clica a parte principal");
    h.ui.key_down(root, KeyEvent { key: Key::Space, ..Default::default() });
    assert_eq!(clicks.get(), 1, "o Espaço clica ao soltar");
    h.ui.key_up(root, KeyEvent { key: Key::Space, ..Default::default() });
    assert_eq!(clicks.get(), 2, "Espaço clica");
    h.ui.click(owner);
    assert_eq!(clicks.get(), 3, "ui.click (automação, leitor de tela) clica");
    assert!(!menu_open(&h.ui));

    let mut alt = KeyEvent { key: Key::Down, ..Default::default() };
    alt.modifiers.alt = true;
    h.press_with(alt);
    assert!(menu_open(&h.ui), "Alt+↓ abre o menu");
    h.press(Key::Escape);
    assert!(!menu_open(&h.ui), "o Esc fecha o menu");
    assert_eq!(h.ui.focused(root), Some(owner), "o foco volta ao botão");
    h.press(Key::F(4));
    assert!(menu_open(&h.ui), "F4 abre o menu");
    h.press(Key::Escape);
    assert_eq!(clicks.get(), 3, "abrir o menu não clica");

    // O mouse: no texto clica uma vez; na seta só abre o menu.
    let r = h.ui.absolute_rect(owner).unwrap();
    h.click_at(r.x + 20.0, r.center().y);
    assert_eq!(clicks.get(), 4, "o clique no texto clica uma vez");
    h.click_at(r.right() - 10.0, r.center().y);
    assert!(menu_open(&h.ui), "o clique na seta abre o menu");
    assert_eq!(clicks.get(), 4, "o clique na seta não clica a parte principal");
}
