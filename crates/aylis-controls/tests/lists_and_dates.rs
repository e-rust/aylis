//! Listas e datas: o teclado do Calendar (o destaque e o Enter), os campos de data e hora
//! (digitação, valor inválido, segundos), o clique nas listas (ListView, TreeView,
//! VirtualList), a CommandPalette, o EventCalendar, os campos de arquivo e a acessibilidade.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use aylis_controls::*;
use aylis_core::automation::ItemAction;
use aylis_core::platform::{FileDialogOptions, FileDialogService};
use aylis_core::*;

#[derive(Default)]
struct Probe {
    texts: Vec<String>,
}

impl Canvas for Probe {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, _: RectF, _: &TextStyle) {
        self.texts.push(text.to_string());
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

fn setup(w: f32, h: f32) -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", w, h));
    let _ = ui.show(f);
    (ui, f)
}

fn place(ui: &mut Ui, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
}

fn pump(ui: &mut Ui) {
    ui.process_posted();
    ui.process_events();
    ui.layout();
}

fn paint(ui: &mut Ui, f: ComponentId) -> Probe {
    let mut p = Probe::default();
    ui.layout();
    ui.invalidate();
    ui.paint(f, &mut p);
    p
}

fn press(ui: &mut Ui, f: ComponentId, x: f32, y: f32, n: u8) {
    let e = PointerEvent { position: PointF::new(x, y), click_count: n, ..Default::default() };
    ui.pointer_move(f, e);
    ui.pointer_down(f, e);
}

fn release(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    let e = PointerEvent { position: PointF::new(x, y), ..Default::default() };
    ui.pointer_move(f, e);
    ui.pointer_up(f, e);
    pump(ui);
}

fn click_n(ui: &mut Ui, f: ComponentId, x: f32, y: f32, n: u8) {
    press(ui, f, x, y, n);
    let e = PointerEvent { position: PointF::new(x, y), click_count: n, ..Default::default() };
    ui.pointer_up(f, e);
    pump(ui);
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    click_n(ui, f, x, y, 1);
}

fn key_m(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
    pump(ui);
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    key_m(ui, f, key, Modifiers::default());
}

fn ctrl(ui: &mut Ui, f: ComponentId, key: Key) {
    key_m(ui, f, key, Modifiers { ctrl: true, ..Default::default() });
}

fn wheel(ui: &mut Ui, f: ComponentId, x: f32, y: f32, dy: f32) {
    ui.wheel(f, WheelEvent { position: PointF::new(x, y), delta: PointF::new(0.0, dy), ..Default::default() });
    pump(ui);
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        })
    });
    l
}

fn popup<T: Component + 'static>(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.get::<T>(c).is_some())
}

fn prop_s(ui: &Ui, id: ComponentId, name: &str) -> String {
    match ui.get_prop(id, name) {
        Ok(PropValue::String(s)) => s,
        Ok(PropValue::List(items)) => items.join(";"),
        other => format!("{other:?}"),
    }
}

// ===========================================================================
// Calendar
// ===========================================================================

fn calendar(date: &str) -> (Ui, ComponentId, ComponentId) {
    let (mut ui, f) = setup(800.0, 600.0);
    let cal = ui.add(Calendar::new(date), f);
    place(&mut ui, cal, 20.0, 20.0, 280.0, 290.0);
    ui.layout();
    ui.set_focus(cal);
    (ui, f, cal)
}

/// As setas só andam o destaque; Enter (ou Espaço) escolhe e dispara um `on_change`.
#[test]
fn calendar_arrows_move_the_highlight_and_enter_chooses() {
    let (mut ui, f, cal) = calendar("2026-10-14");
    let changes = log(&mut ui, cal, "on_change");
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Down);
    assert_eq!(prop_s(&ui, cal, "date"), "2026-10-14", "as setas escolheram");
    assert!(changes.borrow().is_empty());
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), "2026-10-22");
    key(&mut ui, f, Key::PageDown);
    key(&mut ui, f, Key::Space);
    assert_eq!(prop_s(&ui, cal, "date"), "2026-11-22");
    // Enter de novo no mesmo dia: nada mudou, nada dispara.
    key(&mut ui, f, Key::Enter);
    assert_eq!(*changes.borrow(), vec!["2026-10-22".to_string(), "2026-11-22".to_string()]);
}

/// No modo intervalo, as setas não fecham a faixa a cada tecla: só o Enter escolhe.
#[test]
fn calendar_range_arrows_do_not_choose() {
    let (mut ui, f, cal) = calendar("");
    ui.set_prop(cal, "range", true).unwrap();
    ui.set_prop(cal, "date", "2026-10-10").unwrap();
    let changes = log(&mut ui, cal, "on_change");
    for _ in 0..3 {
        key(&mut ui, f, Key::Right);
    }
    assert!(changes.borrow().is_empty(), "as setas escolheram: {:?}", changes.borrow());
    key(&mut ui, f, Key::Enter);
    assert_eq!(*changes.borrow(), vec!["2026-10-10;2026-10-13".to_string()]);
}

/// Home e End vão ao começo e ao fim da semana do idioma; Ctrl+Home, a hoje.
#[test]
fn calendar_home_end_and_ctrl_home() {
    let (mut ui, f, cal) = calendar("2026-10-14");
    let first = ui.locale().first_day_of_week as i64;
    let day = Day::parse_iso("2026-10-14").unwrap();
    let back = (day.weekday() as i64 - first).rem_euclid(7);
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), day.add_days(6 - back).iso());
    key(&mut ui, f, Key::Home);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), day.add_days(-back).iso());
    ctrl(&mut ui, f, Key::Home);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), Day::today().iso());
}

/// No modo mês, ←/→ andam um mês, ↑/↓ três e PageUp/PageDown um ano, sempre no dia 1.
#[test]
fn calendar_month_mode_keys_move_by_months() {
    let (mut ui, f, cal) = calendar("2026-03-01");
    ui.set_prop(cal, "month_mode", true).unwrap();
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), "2026-04-01");
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), "2026-07-01");
    key(&mut ui, f, Key::PageDown);
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, cal, "date"), "2027-07-01");
}

/// No modo mês, um dente da roda anda um ano (a página mostrada).
#[test]
fn calendar_month_mode_wheel_moves_a_year() {
    let (mut ui, f, cal) = calendar("2026-10-01");
    ui.set_prop(cal, "month_mode", true).unwrap();
    wheel(&mut ui, f, 100.0, 150.0, -1.0);
    let texts = paint(&mut ui, f).texts;
    assert!(texts.iter().any(|t| t == "2027"), "a roda no modo mês não trocou o ano: {texts:?}");
}

/// A data inválida pelo código não fica gravada.
#[test]
fn calendar_invalid_date_by_code_is_dropped() {
    let (mut ui, _f, cal) = calendar("2026-10-14");
    ui.set_prop(cal, "date", "2026-02-30").unwrap();
    assert_eq!(prop_s(&ui, cal, "date"), "");
}

/// Aberto por um DateEdit: as setas andam no calendário e o campo só muda no Enter.
#[test]
fn date_edit_open_calendar_changes_the_field_on_enter() {
    let (mut ui, f) = setup(800.0, 600.0);
    let de = ui.add(DateEdit::new("2026-10-24"), f);
    place(&mut ui, de, 20.0, 20.0, 150.0, 30.0);
    ui.layout();
    ui.set_focus(de);
    let changes = log(&mut ui, de, "on_change");
    key(&mut ui, f, Key::F(4));
    assert!(popup::<Calendar>(&ui, f).is_some());
    key(&mut ui, f, Key::Right);
    assert_eq!(prop_s(&ui, de, "date"), "2026-10-24");
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, de, "date"), "2026-10-25");
    assert_eq!(changes.borrow().len(), 1);
    assert!(popup::<Calendar>(&ui, f).is_none(), "o Enter não fechou o calendário");
}

// ===========================================================================
// DateEdit, TimeEdit, DateTimeEdit, TimePicker
// ===========================================================================

/// O ano com 2 dígitos é o mais perto de hoje (±50 anos), a data sem o ano é do ano atual e o
/// ISO vale em qualquer idioma.
#[test]
fn day_parse_short_year_missing_year_and_iso() {
    let now = Day::today().year as i64;
    let two = |y: i64| format!("{:02}", y.rem_euclid(100));
    let near = Day::parse(&format!("24/10/{}", two(now + 10)), "dd/mm/yyyy").unwrap();
    assert_eq!(near.year as i64, now + 10);
    let far = Day::parse(&format!("24/10/{}", two(now + 60)), "dd/mm/yyyy").unwrap();
    assert_eq!(far.year as i64, now - 40);
    let no_year = Day::parse("24/10", "dd/mm/yyyy").unwrap();
    assert_eq!((no_year.year as i64, no_year.month, no_year.day), (now, 10, 24));
    assert_eq!(Day::parse("2026-10-24", "dd/mm/yyyy").map(|d| d.iso()), Some("2026-10-24".to_string()));
    // O ano de 4 dígitos fica como foi escrito.
    assert_eq!(Day::parse("24/10/0099", "dd/mm/yyyy").map(|d| d.year), Some(99));
}

/// O texto que não é data fica no campo, marcado como erro; a data não muda. Corrigido, o erro
/// sai.
#[test]
fn date_edit_keeps_invalid_text_marked() {
    let (mut ui, f) = setup(800.0, 600.0);
    let de = ui.add(DateEdit::new("2026-10-24"), f);
    place(&mut ui, de, 20.0, 20.0, 150.0, 30.0);
    ui.layout();
    ui.set_focus(de);
    ui.get_mut::<DateEdit>(de).unwrap().edit.text = "2026-13-45".into();
    key(&mut ui, f, Key::Enter);
    let field = ui.get::<DateEdit>(de).unwrap();
    assert_eq!(field.date, "2026-10-24");
    assert_eq!(field.edit.text, "2026-13-45", "o texto digitado sumiu");
    assert!(!field.edit.error.is_empty(), "o campo não ficou marcado");
    ui.get_mut::<DateEdit>(de).unwrap().edit.text = "2026-11-02".into();
    key(&mut ui, f, Key::Enter);
    let field = ui.get::<DateEdit>(de).unwrap();
    assert_eq!(field.date, "2026-11-02");
    assert!(field.edit.error.is_empty());
}

/// Valor inválido pelo código não fica gravado em nenhum campo de data ou hora.
#[test]
fn date_and_time_fields_drop_invalid_values_by_code() {
    let (mut ui, f) = setup(800.0, 600.0);
    let de = ui.add(DateEdit::new("2026-10-24"), f);
    let te = ui.add(TimeEdit::new("10:00"), f);
    let dt = ui.add(DateTimeEdit::new("2026-10-24T10:00"), f);
    let tp = ui.add(TimePicker::new("10:00"), f);
    ui.set_prop(de, "date", "2026-02-30").unwrap();
    ui.set_prop(te, "time", "25:00").unwrap();
    ui.set_prop(dt, "date_time", "lixo").unwrap();
    ui.set_prop(tp, "time", "99:99").unwrap();
    assert_eq!(prop_s(&ui, de, "date"), "");
    assert_eq!(prop_s(&ui, te, "time"), "");
    assert_eq!(prop_s(&ui, dt, "date_time"), "");
    assert_eq!(prop_s(&ui, tp, "time"), "00:00");
}

/// O Enter com o campo de hora vazio apaga a hora (como sair do campo).
#[test]
fn time_edit_enter_on_empty_clears() {
    let (mut ui, f) = setup(800.0, 600.0);
    let te = ui.add(TimeEdit::new("08:00"), f);
    place(&mut ui, te, 20.0, 20.0, 110.0, 30.0);
    ui.layout();
    ui.set_focus(te);
    let changes = log(&mut ui, te, "on_change");
    ui.get_mut::<TimeEdit>(te).unwrap().edit.text.clear();
    key(&mut ui, f, Key::Enter);
    assert_eq!(prop_s(&ui, te, "time"), "");
    assert_eq!(*changes.borrow(), vec![String::new()]);
}

/// Com segundos: `143015` é 14:30:15, e o relógio troca hora e minuto sem apagar os segundos.
#[test]
fn time_edit_keeps_seconds_typed_and_from_the_clock() {
    assert_eq!(TimeEdit::parse("143015"), Some(14 * 3600 + 30 * 60 + 15));
    assert_eq!(TimeEdit::parse("1430"), Some(14 * 3600 + 30 * 60));
    let (mut ui, f) = setup(800.0, 600.0);
    let te = ui.add(TimeEdit::default(), f);
    ui.set_prop(te, "seconds", true).unwrap();
    ui.set_prop(te, "time", "10:20:30").unwrap();
    place(&mut ui, te, 20.0, 20.0, 110.0, 30.0);
    ui.layout();
    ui.set_focus(te);
    key(&mut ui, f, Key::F(4));
    assert!(popup::<TimePicker>(&ui, f).is_some());
    // ↑ no relógio aberto (nas horas): 11:20, com os segundos de antes.
    key(&mut ui, f, Key::Up);
    assert_eq!(prop_s(&ui, te, "time"), "11:20:30");
}

/// PageUp/PageDown andam uma hora; Home/End vão a 00 e 23 (ou 59 nos minutos).
#[test]
fn time_picker_page_home_and_end_keys() {
    let (mut ui, f) = setup(800.0, 600.0);
    let tp = ui.add(TimePicker::new("10:20"), f);
    place(&mut ui, tp, 20.0, 20.0, 280.0, 340.0);
    ui.layout();
    ui.set_focus(tp);
    key(&mut ui, f, Key::PageUp);
    assert_eq!(prop_s(&ui, tp, "time"), "11:20");
    key(&mut ui, f, Key::End);
    assert_eq!(prop_s(&ui, tp, "time"), "23:20");
    key(&mut ui, f, Key::Right); // os minutos
    key(&mut ui, f, Key::Home);
    assert_eq!(prop_s(&ui, tp, "time"), "23:00");
    key(&mut ui, f, Key::PageDown);
    assert_eq!(prop_s(&ui, tp, "time"), "22:00");
}

// ===========================================================================
// WheelPicker, Pagination, ImageList
// ===========================================================================

/// O `on_change` pelo código traz o texto da opção, como o do usuário.
#[test]
fn wheel_picker_change_by_code_sends_the_text() {
    let (mut ui, f) = setup(800.0, 600.0);
    let wp = ui.add(WheelPicker::default(), f);
    ui.set_prop(wp, "items", ["A", "B", "C"]).unwrap();
    ui.set_prop(wp, "item_index", 2i64).unwrap();
    pump(&mut ui);
    let changes = log(&mut ui, wp, "on_change");
    ui.set_prop(wp, "item_index", 0i64).unwrap();
    ui.set_prop(wp, "item_index", 1i64).unwrap();
    pump(&mut ui);
    assert_eq!(*changes.borrow(), vec!["A".to_string(), "B".to_string()]);
}

/// Apertar num botão e soltar noutro não troca a página.
#[test]
fn pagination_press_and_release_elsewhere_does_nothing() {
    let (mut ui, f) = setup(800.0, 600.0);
    let pg = ui.add(Pagination::default(), f);
    place(&mut ui, pg, 0.0, 0.0, 360.0, 36.0);
    ui.layout();
    paint(&mut ui, f);
    let items = ui.access_items(pg);
    let two = items.iter().find(|i| i.name == "2").and_then(|i| i.rect).unwrap();
    let three = items.iter().find(|i| i.name == "3").and_then(|i| i.rect).unwrap();
    press(&mut ui, f, two.center().x, two.center().y, 1);
    release(&mut ui, f, three.center().x, three.center().y);
    assert_eq!(ui.get_prop(pg, "page").unwrap(), PropValue::Int(1));
    click(&mut ui, f, three.center().x, three.center().y);
    assert_eq!(ui.get_prop(pg, "page").unwrap(), PropValue::Int(3));
}

/// O nome igual ganha da posição: um item chamado `1` é ele, não o da posição 1.
#[test]
fn image_list_exact_name_before_position() {
    let (mut ui, f) = setup(800.0, 600.0);
    let il = ui.add(ImageList::default(), f);
    ui.set_prop(il, "items", r#"[{"name":"1","icon":"close"},{"name":"0","icon":"search"}]"#).unwrap();
    let by_name = ImageList::picture(&ui, il, "1");
    let by_pos = ImageList::picture(&ui, il, "0");
    let close = ui.icon("close").cloned().map(Picture::Icon);
    let search = ui.icon("search").cloned().map(Picture::Icon);
    assert_eq!(by_name.is_some(), close.is_some());
    assert_eq!(format!("{by_name:?}"), format!("{close:?}"), "o nome \"1\" deu o item da posição 1");
    assert_eq!(format!("{by_pos:?}"), format!("{search:?}"));
}

// ===========================================================================
// ListView, TreeView, VirtualList
// ===========================================================================

fn list_view(n: usize) -> (Ui, ComponentId, ComponentId) {
    let (mut ui, f) = setup(800.0, 600.0);
    let lv = ui.add(ListView::default(), f);
    place(&mut ui, lv, 20.0, 20.0, 280.0, 300.0);
    ui.get_mut::<ListView>(lv).unwrap().set_items((0..n).map(|i| ListItem::new(format!("Item {i}"), "")).collect());
    ui.layout();
    (ui, f, lv)
}

/// A área vazia embaixo dos itens e a barra de rolagem não são item: não dão `on_item_click`.
#[test]
fn list_view_item_click_only_on_items() {
    let (mut ui, f, lv) = list_view(2);
    let clicks = log(&mut ui, lv, "on_item_click");
    click(&mut ui, f, 100.0, 40.0);
    click(&mut ui, f, 100.0, 280.0);
    assert_eq!(*clicks.borrow(), vec!["Int(0)".to_string()], "o clique na área vazia disparou");
    let (mut ui, f, lv) = list_view(100);
    paint(&mut ui, f);
    ui.set_prop(lv, "item_index", 0i64).unwrap();
    let clicks = log(&mut ui, lv, "on_item_click");
    click(&mut ui, f, 20.0 + 280.0 - 4.0, 200.0);
    assert!(clicks.borrow().is_empty(), "o clique na barra disparou: {:?}", clicks.borrow());
    // Apertar num item e soltar noutro.
    press(&mut ui, f, 100.0, 40.0, 1);
    release(&mut ui, f, 100.0, 160.0);
    assert!(clicks.borrow().is_empty(), "soltar noutro item disparou: {:?}", clicks.borrow());
}

/// O item escolhido pelo código aparece.
#[test]
fn list_view_item_index_by_code_scrolls_to_it() {
    let (mut ui, f, lv) = list_view(1000);
    paint(&mut ui, f);
    ui.set_prop(lv, "item_index", 900i64).unwrap();
    let texts = paint(&mut ui, f).texts;
    assert!(texts.iter().any(|t| t == "Item 900"), "o item ficou fora da vista");
}

fn tree() -> (Ui, ComponentId, ComponentId) {
    let (mut ui, f) = setup(800.0, 600.0);
    let tv = ui.add(TreeView::default(), f);
    place(&mut ui, tv, 20.0, 20.0, 240.0, 300.0);
    ui.get_mut::<TreeView>(tv).unwrap().set_nodes(vec![
        TreeNode::new("A").with_children(vec![TreeNode::new("A1").with_children(vec![TreeNode::new("A1a")]), TreeNode::new("A2")]),
        TreeNode::new("B"),
    ]);
    ui.layout();
    ui.set_focus(tv);
    (ui, f, tv)
}

/// → num nó aberto vai ao primeiro filho, sem outro `on_expand`; ← num nó fechado da raiz não
/// dispara `on_collapse` de novo.
#[test]
fn tree_view_expand_and_collapse_fire_only_on_change() {
    let (mut ui, f, tv) = tree();
    let expands = log(&mut ui, tv, "on_expand");
    let collapses = log(&mut ui, tv, "on_collapse");
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Right);
    assert_eq!(ui.get::<TreeView>(tv).unwrap().selected_path(), "A/A1");
    key(&mut ui, f, Key::Home);
    key(&mut ui, f, Key::Left);
    key(&mut ui, f, Key::Left);
    assert_eq!(expands.borrow().len(), 1);
    assert_eq!(collapses.borrow().len(), 1);
}

/// O escolhido escondido num nó fechado: ↓ continua do nó visível que o esconde.
#[test]
fn tree_view_keys_continue_from_the_hidden_selection() {
    let (mut ui, f, tv) = tree();
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Right);
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Down); // A2
    let _ = ui.invoke(tv, "full_collapse", &[]);
    pump(&mut ui);
    key(&mut ui, f, Key::Down);
    assert_eq!(ui.get::<TreeView>(tv).unwrap().selected_path(), "B");
}

/// O clique no texto dá um `on_click`; o duplo clique abre o nó só quando ninguém ouve o
/// `on_dbl_click`.
#[test]
fn tree_view_click_and_double_click() {
    let (mut ui, f, tv) = tree();
    let clicks = log(&mut ui, tv, "on_click");
    click(&mut ui, f, 20.0 + 60.0, 20.0 + 10.0);
    assert_eq!(*clicks.borrow(), vec!["A".to_string()], "on_click repetido ou sem o caminho");
    click_n(&mut ui, f, 20.0 + 60.0, 20.0 + 10.0, 2);
    assert!(ui.get::<TreeView>(tv).unwrap().nodes()[0].expanded, "sem quem ouça, o duplo clique abre");
    let (mut ui, f, tv) = tree();
    let dbl = log(&mut ui, tv, "on_dbl_click");
    click(&mut ui, f, 20.0 + 60.0, 20.0 + 10.0);
    click_n(&mut ui, f, 20.0 + 60.0, 20.0 + 10.0, 2);
    assert_eq!(dbl.borrow().len(), 1);
    assert!(!ui.get::<TreeView>(tv).unwrap().nodes()[0].expanded, "com quem ouça, o duplo clique não abre");
}

/// O custo de uma tecla não cresce com o tamanho da árvore (as linhas visíveis ficam guardadas).
#[test]
fn tree_view_key_cost_does_not_grow_with_the_tree() {
    let mut costs = Vec::new();
    for n in [100usize, 100_000] {
        let (mut ui, f) = setup(800.0, 600.0);
        let tv = ui.add(TreeView::default(), f);
        place(&mut ui, tv, 20.0, 20.0, 240.0, 300.0);
        ui.get_mut::<TreeView>(tv).unwrap().set_nodes((0..n).map(|i| TreeNode::new(format!("Nó {i}"))).collect());
        ui.layout();
        ui.set_focus(tv);
        paint(&mut ui, f);
        key(&mut ui, f, Key::Down);
        let t = Instant::now();
        for y in 0..20 {
            key(&mut ui, f, Key::Down);
            ui.pointer_move(f, PointerEvent { position: PointF::new(100.0, 25.0 + y as f32 * 5.0), ..Default::default() });
        }
        costs.push(t.elapsed());
    }
    assert!(costs[1] < costs[0] * 20 + std::time::Duration::from_millis(20), "100 mil nós: {costs:?}");
}

fn virtual_list(n: i64, columns: i64, horizontal: bool) -> (Ui, ComponentId, ComponentId) {
    let (mut ui, f) = setup(800.0, 600.0);
    let vl = ui.add(VirtualList::default(), f);
    place(&mut ui, vl, 20.0, 20.0, 300.0, 300.0);
    let tpl = ui.add(Label::new("x"), vl);
    place(&mut ui, tpl, 0.0, 0.0, 100.0, 30.0);
    ui.set_prop(vl, "item_height", 30.0).unwrap();
    ui.set_prop(vl, "item_width", 100.0).unwrap();
    ui.set_prop(vl, "columns", columns).unwrap();
    if horizontal {
        ui.set_prop(vl, "orientation", PropValue::Enum("horizontal".into())).unwrap();
    }
    ui.set_prop(vl, "selection", PropValue::Enum("single".into())).unwrap();
    ui.set_prop(vl, "item_count", n).unwrap();
    pump(&mut ui);
    paint(&mut ui, f);
    (ui, f, vl)
}

/// Na grade, ←/→ andam um item e ↑/↓ uma linha; na horizontal, ←/→ andam.
#[test]
fn virtual_list_left_and_right_in_grid_and_horizontal() {
    let (mut ui, f, vl) = virtual_list(30, 3, false);
    ui.set_focus(vl);
    ui.set_prop(vl, "item_index", 4i64).unwrap();
    key(&mut ui, f, Key::Right);
    assert_eq!(ui.get_prop(vl, "item_index").unwrap(), PropValue::Int(5));
    key(&mut ui, f, Key::Down);
    assert_eq!(ui.get_prop(vl, "item_index").unwrap(), PropValue::Int(8));
    let (mut ui, f, vl) = virtual_list(30, 1, true);
    ui.set_focus(vl);
    ui.set_prop(vl, "item_index", 4i64).unwrap();
    key(&mut ui, f, Key::Right);
    assert_eq!(ui.get_prop(vl, "item_index").unwrap(), PropValue::Int(5));
    key(&mut ui, f, Key::Left);
    assert_eq!(ui.get_prop(vl, "item_index").unwrap(), PropValue::Int(4));
}

/// O modelo que não pega o mouse (um Label): o clique na linha escolhe e dá `on_item_click`.
#[test]
fn virtual_list_click_with_a_label_template() {
    let (mut ui, f, vl) = virtual_list(20, 1, false);
    let changes = log(&mut ui, vl, "on_change");
    let clicks = log(&mut ui, vl, "on_item_click");
    click(&mut ui, f, 60.0, 20.0 + 30.0 * 2.0 + 10.0);
    assert_eq!(ui.get_prop(vl, "item_index").unwrap(), PropValue::Int(2));
    assert_eq!(changes.borrow().len(), 1);
    assert_eq!(clicks.borrow().len(), 1);
}

// ===========================================================================
// EventCalendar
// ===========================================================================

/// O evento de vários dias aparece em cada um; o texto sobre ele segue o contraste; os botões
/// do título só andam se soltar neles.
#[test]
fn event_calendar_multi_day_events_and_buttons() {
    let events = aylis_controls::parse_events(r#"[{"start":"2026-10-14T23:00","end":"2026-10-15T01:00","title":"Virada"},{"start":"2026-10-20","end":"2026-10-22","all_day":true,"title":"Congresso"}]"#);
    let days = |t: &str| events.iter().filter(|e| e.title == t).map(|e| (e.date.clone(), e.time)).collect::<Vec<_>>();
    assert_eq!(days("Virada"), vec![("2026-10-14".to_string(), Some((23 * 60, 24 * 60))), ("2026-10-15".to_string(), Some((0, 60)))]);
    assert_eq!(days("Congresso").len(), 3);
    let (mut ui, f) = setup(800.0, 600.0);
    let ec = ui.add(EventCalendar::default(), f);
    place(&mut ui, ec, 0.0, 0.0, 560.0, 420.0);
    ui.set_prop(ec, "date", "2026-10-14").unwrap();
    paint(&mut ui, f);
    // Aperta no ‹ e solta no ›: nada.
    press(&mut ui, f, 20.0, 20.0, 1);
    release(&mut ui, f, 540.0, 20.0);
    assert_eq!(prop_s(&ui, ec, "date"), "2026-10-14");
    click(&mut ui, f, 540.0, 20.0);
    assert_eq!(prop_s(&ui, ec, "date"), "2026-11-14");
    ui.set_prop(ec, "date", "lixo").unwrap();
    assert_eq!(prop_s(&ui, ec, "date"), "");
}

// ===========================================================================
// FileInput, FileDropZone
// ===========================================================================

struct Count(Rc<RefCell<usize>>);
// SAFETY de teste: o serviço só é usado nesta thread.
unsafe impl Send for Count {}

impl FileDialogService for Count {
    fn show(&mut self, _options: FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        *self.0.borrow_mut() += 1;
        done(vec!["C:/x/a.png".into()]);
    }
}

/// Com o foco, Enter e Espaço abrem o diálogo (no FileInput e na FileDropZone, que agora
/// recebe o foco).
#[test]
fn file_fields_open_the_dialog_from_the_keyboard() {
    let (mut ui, f) = setup(800.0, 600.0);
    let calls = Rc::new(RefCell::new(0));
    ui.services_mut().file_dialogs = Some(Box::new(Count(calls.clone())));
    let fi = ui.add(FileInput::default(), f);
    place(&mut ui, fi, 20.0, 20.0, 260.0, 34.0);
    let z = ui.add(FileDropZone::default(), f);
    place(&mut ui, z, 20.0, 100.0, 360.0, 200.0);
    ui.layout();
    assert!(ui.set_focus(fi));
    key(&mut ui, f, Key::Enter);
    key(&mut ui, f, Key::Space);
    assert_eq!(*calls.borrow(), 2);
    assert!(ui.set_focus(z), "a FileDropZone não recebe o foco");
    key(&mut ui, f, Key::Enter);
    assert_eq!(*calls.borrow(), 3);
}

/// Com o foco num controle de dentro da FileDropZone, o Enter e o Espaço que ele não usou sobem
/// até ela e não abrem o diálogo.
#[test]
fn file_drop_zone_ignores_the_keys_of_a_control_inside_it() {
    let (mut ui, f) = setup(800.0, 600.0);
    let calls = Rc::new(RefCell::new(0));
    ui.services_mut().file_dialogs = Some(Box::new(Count(calls.clone())));
    let z = ui.add(FileDropZone::default(), f);
    place(&mut ui, z, 20.0, 20.0, 360.0, 200.0);
    let e = ui.add(Edit::default(), z);
    place(&mut ui, e, 10.0, 10.0, 200.0, 30.0);
    ui.layout();
    assert!(ui.set_focus(e));
    key(&mut ui, f, Key::Space);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*calls.borrow(), 0, "a tecla do campo de dentro abriu o diálogo");
    assert!(ui.set_focus(z));
    key(&mut ui, f, Key::Space);
    assert_eq!(*calls.borrow(), 1, "com o foco nela, o Espaço abre");
}

/// O filtro só com os padrões (`*.png`) filtra; os arquivos que não cabem viram "+N arquivos".
#[test]
fn file_drop_zone_filter_without_description_and_many_files() {
    let (mut ui, f) = setup(800.0, 600.0);
    let z = ui.add(FileDropZone::default(), f);
    place(&mut ui, z, 0.0, 0.0, 360.0, 200.0);
    ui.layout();
    ui.set_prop(z, "filter", "*.png").unwrap();
    let rejects = log(&mut ui, z, "on_reject");
    ui.drop_files(f, PointF::new(50.0, 50.0), vec!["/a/foto.png".into(), "/a/nota.txt".into()]);
    pump(&mut ui);
    assert_eq!(prop_s(&ui, z, "files"), "/a/foto.png");
    assert_eq!(rejects.borrow().len(), 1);
    ui.set_prop(z, "filter", "").unwrap();
    ui.set_prop(z, "files", Vec::new()).unwrap();
    ui.drop_files(f, PointF::new(50.0, 50.0), (0..10).map(|i| format!("/a/arq{i}.txt")).collect());
    pump(&mut ui);
    let texts = paint(&mut ui, f).texts;
    let shown = texts.iter().filter(|t| t.starts_with("arq")).count();
    let more = texts.iter().find(|t| t.starts_with('+')).cloned().unwrap_or_default();
    assert!(shown < 10, "todos couberam: o teste não confere nada");
    assert_eq!(more, format!("+{} arquivos", 10 - shown));
}

// ===========================================================================
// CommandPalette
// ===========================================================================

fn palette(n: usize) -> (Ui, ComponentId, ComponentId) {
    let (mut ui, f) = setup(800.0, 600.0);
    let cp = ui.add(CommandPalette::default(), f);
    place(&mut ui, cp, 20.0, 20.0, 480.0, 320.0);
    let items: Vec<String> = (0..n).map(|i| format!(r#"{{"id":"c{i}","name":"Comando {i}"}}"#)).collect();
    ui.set_prop(cp, "items", format!("[{}]", items.join(","))).unwrap();
    ui.layout();
    ui.set_focus(cp);
    (ui, f, cp)
}

/// A roda rola a lista (a pintura não volta para a linha ativa).
#[test]
fn command_palette_wheel_scrolls_the_list() {
    let (mut ui, f, _cp) = palette(40);
    paint(&mut ui, f);
    for _ in 0..5 {
        wheel(&mut ui, f, 200.0, 200.0, -120.0);
        paint(&mut ui, f);
    }
    let after = paint(&mut ui, f).texts;
    assert!(!after.iter().any(|t| t == "Comando 0"), "a roda não rolou a lista");
    // A seta traz a linha ativa de volta.
    key(&mut ui, f, Key::Up);
    assert!(paint(&mut ui, f).texts.iter().any(|t| t == "Comando 0"));
}

/// A busca tem cursor: ←/→, Home/End, Delete, Backspace no cursor, Ctrl+A.
#[test]
fn command_palette_search_has_a_caret() {
    let (mut ui, f, cp) = palette(5);
    ui.text_input(f, "abc");
    pump(&mut ui);
    key(&mut ui, f, Key::Left);
    ui.text_input(f, "X");
    pump(&mut ui);
    assert_eq!(prop_s(&ui, cp, "query"), "abXc");
    key(&mut ui, f, Key::Home);
    key(&mut ui, f, Key::Delete);
    assert_eq!(prop_s(&ui, cp, "query"), "bXc");
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Backspace);
    assert_eq!(prop_s(&ui, cp, "query"), "bX");
    ctrl(&mut ui, f, Key::Char('a'));
    ui.text_input(f, "z");
    pump(&mut ui);
    assert_eq!(prop_s(&ui, cp, "query"), "z");
}

/// PageDown/PageUp andam uma página; Ctrl+End e Ctrl+Home vão ao último e ao primeiro.
#[test]
fn command_palette_page_and_ctrl_home_end() {
    let (mut ui, f, cp) = palette(40);
    let active = |ui: &Ui| ui.access_items(cp).iter().position(|i| i.selected);
    key(&mut ui, f, Key::PageDown);
    let page = active(&ui).unwrap();
    assert!(page > 1, "o PageDown andou {page}");
    ctrl(&mut ui, f, Key::End);
    assert_eq!(active(&ui), Some(39));
    key(&mut ui, f, Key::PageUp);
    assert_eq!(active(&ui), Some(39 - page));
    ctrl(&mut ui, f, Key::Home);
    assert_eq!(active(&ui), Some(0));
}

// ===========================================================================
// Acessibilidade
// ===========================================================================

/// Os controles do lote que desenham as próprias partes dão itens com nome.
#[test]
fn lists_and_dates_expose_accessible_items() {
    let (mut ui, f) = setup(900.0, 900.0);
    let pg = ui.add(Pagination::default(), f);
    place(&mut ui, pg, 0.0, 0.0, 360.0, 36.0);
    let wp = ui.add(WheelPicker::default(), f);
    ui.set_prop(wp, "items", ["A", "B", "C"]).unwrap();
    place(&mut ui, wp, 0.0, 40.0, 200.0, 180.0);
    let tp = ui.add(TimePicker::new("10:20"), f);
    place(&mut ui, tp, 200.0, 40.0, 280.0, 340.0);
    let cp = ui.add(CommandPalette::default(), f);
    ui.set_prop(cp, "items", r#"[{"id":"open","name":"Abrir"}]"#).unwrap();
    place(&mut ui, cp, 0.0, 400.0, 480.0, 320.0);
    let ec = ui.add(EventCalendar::default(), f);
    place(&mut ui, ec, 480.0, 400.0, 400.0, 400.0);
    let z = ui.add(FileDropZone::default(), f);
    place(&mut ui, z, 500.0, 0.0, 360.0, 200.0);
    ui.set_prop(z, "files", r#"["/a/um.txt"]"#).unwrap();
    paint(&mut ui, f);
    for (id, class) in [(pg, "Pagination"), (wp, "WheelPicker"), (tp, "TimePicker"), (cp, "CommandPalette"), (ec, "EventCalendar"), (z, "FileDropZone")] {
        let items = ui.access_items(id);
        assert!(!items.is_empty(), "{class} sem itens");
        assert!(items.iter().all(|i| !i.name.is_empty()), "{class} com item sem nome: {items:?}");
    }
    // Clicar pela automação: a página 2.
    let two = ui.access_items(pg).iter().position(|i| i.name == "2").unwrap();
    assert!(ui.access_action(pg, two, ItemAction::Click));
    assert_eq!(ui.get_prop(pg, "page").unwrap(), PropValue::Int(2));
}

/// O `show_button` do `DateEdit` e do `DateTimeEdit`: ligado (o padrão), o clique na ponta e o
/// F4 abrem o calendário; desligado, nenhum abre, e o campo continua de digitar.
#[test]
fn date_fields_without_the_button_do_not_open_the_calendar() {
    for class in ["DateEdit", "DateTimeEdit"] {
        let (mut ui, f) = setup(400.0, 400.0);
        let d = ui.create(class, Some(f)).unwrap();
        place(&mut ui, d, 10.0, 10.0, 200.0, 30.0);
        pump(&mut ui);
        assert_eq!(ui.get_prop(d, "show_button"), Ok(PropValue::Bool(true)), "{class}: o padrão");
        click(&mut ui, f, 200.0, 25.0);
        pump(&mut ui);
        assert!(popup::<Calendar>(&ui, f).is_some_and(|c| ui.control(c).unwrap().visible()), "{class}: o clique na ponta abre");
        key(&mut ui, f, Key::Escape);
        pump(&mut ui);

        ui.set_prop(d, "show_button", false).unwrap();
        click(&mut ui, f, 200.0, 25.0);
        key(&mut ui, f, Key::F(4));
        key_m(&mut ui, f, Key::Down, Modifiers { alt: true, ..Default::default() });
        pump(&mut ui);
        assert!(!popup::<Calendar>(&ui, f).is_some_and(|c| ui.control(c).unwrap().visible()), "{class}: sem o botão, nada abre");
    }
}
