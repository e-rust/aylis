//! O teclado, o destaque do mouse e as faixas dos campos de texto, das listas e das datas: a
//! letra no ComboBox, `min`/`max` nas datas e horas, a hora no calendário suspenso, a grade de
//! emojis, a seleção na conversa, o colar com formato e o documento do BlockEditor.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::automation::ItemAction;
use aylis_core::clipboard::ClipboardContent;
use aylis_core::platform::ClipboardService;
use aylis_core::*;

/// Mede 8 por caractere e guarda o que foi pintado, nas coordenadas do form.
#[derive(Default)]
struct Record {
    texts: Vec<(String, RectF, Color)>,
    fills: Vec<(RectF, Color)>,
    strokes: Vec<(RectF, Color)>,
    images: Vec<RectF>,
    paths: usize,
    at: PointF,
    saved: Vec<PointF>,
}

impl Record {
    fn place(&self, r: RectF) -> RectF {
        r.offset(self.at.x, self.at.y)
    }
    fn text(&self, text: &str) -> RectF {
        self.texts.iter().find(|(t, _, _)| t == text).unwrap_or_else(|| panic!("'{text}' não foi pintado: {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>())).1
    }
}

fn color_of(brush: &Brush) -> Color {
    if let Brush::Solid(c) = brush { *c } else { Color::TRANSPARENT }
}

impl Canvas for Record {
    fn save(&mut self) {
        self.saved.push(self.at);
    }
    fn restore(&mut self) {
        self.at = self.saved.pop().unwrap_or_default();
    }
    fn translate(&mut self, x: f32, y: f32) {
        self.at = PointF::new(self.at.x + x, self.at.y + y);
    }
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, r: RectF, _: f32, b: &Brush) {
        self.fills.push((self.place(r), color_of(b)));
    }
    fn stroke_rect(&mut self, r: RectF, _: f32, s: &Stroke) {
        self.strokes.push((self.place(r), color_of(&s.brush)));
    }
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, r: RectF, s: &TextStyle) {
        self.texts.push((text.to_string(), self.place(r), s.color));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn fill_path(&mut self, _: &Path, _: &Brush) {
        self.paths += 1;
    }
    fn stroke_path(&mut self, _: &Path, _: &Stroke) {
        self.paths += 1;
    }
    fn draw_shadow(&mut self, _: RectF, _: f32, _: &Shadow) {}
    fn image_size(&mut self, _: &Image) -> Option<SizeF> {
        Some(SizeF::new(32.0, 32.0))
    }
    fn draw_image(&mut self, _: &Image, _: RectF, dest: RectF, _: f32) {
        self.images.push(self.place(dest));
    }
}

/// A mesma medida nos eventos (o clique no texto).
struct EightWide;

impl TextService for EightWide {
    fn measure(&self, text: &str, _: &TextStyle, _: Option<f32>) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(EightWide));
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    let _ = ui.show(f);
    (ui, f)
}

fn add<C: Component>(ui: &mut Ui, f: ComponentId, c: C, r: [f32; 4]) -> ComponentId {
    let id = ui.add(c, f);
    ui.control_mut(id).unwrap().set_rect(r[0], r[1], r[2], r[3]);
    ui.layout();
    id
}

fn pump(ui: &mut Ui) {
    ui.process_posted();
    ui.process_events();
    ui.layout();
}

fn paint(ui: &mut Ui, f: ComponentId) -> Record {
    let mut p = Record::default();
    ui.layout();
    ui.invalidate();
    ui.paint(f, &mut p);
    p
}

fn at(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, p: PointF) {
    ui.pointer_move(f, at(p.x, p.y));
    ui.pointer_down(f, at(p.x, p.y));
    ui.pointer_up(f, at(p.x, p.y));
    pump(ui);
}

fn key_m(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
    pump(ui);
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    key_m(ui, f, key, Modifiers::default());
}

fn keys(ui: &mut Ui, f: ComponentId, list: &[Key]) {
    for k in list {
        key(ui, f, *k);
    }
}

fn ctrl(ui: &mut Ui, f: ComponentId, c: char) {
    key_m(ui, f, Key::Char(c), Modifiers { ctrl: true, ..Default::default() });
}

fn turn(ui: &mut Ui, f: ComponentId, p: PointF, dy: f32) {
    ui.wheel(f, WheelEvent { position: p, delta: PointF::new(0.0, dy), lines: true, ..Default::default() });
    pump(ui);
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::Value(PropValue::String(s)) => s.clone(),
            other => format!("{other:?}"),
        })
    });
    l
}

fn prop(ui: &Ui, id: ComponentId, name: &str) -> String {
    match ui.get_prop(id, name) {
        Ok(PropValue::String(s) | PropValue::Enum(s)) => s,
        Ok(PropValue::Int(n)) => n.to_string(),
        Ok(PropValue::Float(n)) => n.to_string(),
        Ok(PropValue::List(items)) => items.join(";"),
        other => format!("{other:?}"),
    }
}

fn popup<T: Component + 'static>(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.get::<T>(c).is_some())
}

/// A área de transferência de mentira, com o HTML.
#[derive(Clone, Default)]
struct Board(Rc<RefCell<ClipboardContent>>);

impl ClipboardService for Board {
    fn get_text(&mut self) -> Option<String> {
        self.0.borrow().text.clone()
    }
    fn set_text(&mut self, text: &str) {
        *self.0.borrow_mut() = ClipboardContent::text(text);
    }
    fn set_content(&mut self, content: &ClipboardContent) {
        *self.0.borrow_mut() = content.clone();
    }
    fn get_html(&mut self) -> Option<String> {
        self.0.borrow().html.clone()
    }
}

fn board(ui: &mut Ui) -> Board {
    let b = Board::default();
    ui.services_mut().clipboard = Some(Box::new(b.clone()));
    b
}

// ------------------------------------------------------------------ ComboBox

fn combo(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let c = add(ui, f, ComboBox::default(), [20.0, 20.0, 200.0, 32.0]);
    ui.set_prop(c, "items", PropValue::List(["Ágata", "Banana", "Bola", "Caju", "Damasco", "São Paulo"].map(String::from).to_vec())).unwrap();
    ui.set_prop(c, "item_index", 0).unwrap();
    ui.set_focus(c);
    pump(ui);
    c
}

/// A letra pula para a opção que começa com ela, com a lista fechada: a mesma letra de novo vai
/// para a próxima, as letras seguidas formam o começo, e o acento não conta.
#[test]
fn combo_letters_jump_to_the_option() {
    let (mut ui, f) = setup();
    let c = combo(&mut ui, f);
    let changes = log(&mut ui, c, "on_change");
    ui.text_input(f, "b");
    pump(&mut ui);
    assert_eq!(prop(&ui, c, "item_index"), "1");
    ui.text_input(f, "b");
    pump(&mut ui);
    assert_eq!(prop(&ui, c, "item_index"), "2", "a mesma letra não foi para a próxima");
    ui.set_time(ui.time() + 5.0);
    for letter in ["s", "a", "o"] {
        ui.text_input(f, letter);
    }
    pump(&mut ui);
    assert_eq!(prop(&ui, c, "item_index"), "5");
    ui.set_time(ui.time() + 5.0);
    ui.text_input(f, "a");
    pump(&mut ui);
    assert_eq!(prop(&ui, c, "item_index"), "0", "o acento contou");
    ui.set_time(ui.time() + 5.0);
    ui.text_input(f, "x");
    pump(&mut ui);
    assert_eq!(prop(&ui, c, "item_index"), "0", "a letra sem opção mudou a escolha");
    assert!(changes.borrow().len() >= 4);
}

/// Home, End, PageUp e PageDown com a lista fechada.
#[test]
fn combo_home_end_and_pages_when_closed() {
    let (mut ui, f) = setup();
    let c = combo(&mut ui, f);
    key(&mut ui, f, Key::End);
    assert_eq!(prop(&ui, c, "item_index"), "5");
    key(&mut ui, f, Key::Home);
    assert_eq!(prop(&ui, c, "item_index"), "0");
    key(&mut ui, f, Key::PageDown);
    let page: i64 = prop(&ui, c, "item_index").parse().unwrap();
    assert!(page > 1, "o PageDown andou {page}");
    key(&mut ui, f, Key::PageUp);
    assert_eq!(prop(&ui, c, "item_index"), "0");
}

/// A lista aberta anda uma linha por dente no passo padrão, e na proporção do `wheel_step`.
#[test]
fn combo_open_list_follows_the_wheel_step() {
    let first_after = |step: f32| {
        let (mut ui, f) = setup();
        let c = add(&mut ui, f, ComboBox::default(), [20.0, 20.0, 200.0, 32.0]);
        ui.set_prop(c, "items", PropValue::List((0..60).map(|i| format!("item {i}")).collect())).unwrap();
        ui.set_focus(c);
        key(&mut ui, f, Key::F(4));
        let row = paint(&mut ui, f).text("item 2").center();
        turn(&mut ui, f, row, -step);
        let shown = paint(&mut ui, f).texts;
        shown.iter().filter_map(|(t, _, _)| t.strip_prefix("item ")?.parse::<i32>().ok()).min().unwrap()
    };
    assert_eq!(first_after(WHEEL_LINE), 1);
    assert_eq!(first_after(WHEEL_LINE * 3.0), 3);
}

// ------------------------------------------------------------------ UpDown, NumberBox, OtpInput, WheelPicker

#[test]
fn up_down_wheel_home_and_end() {
    let (mut ui, f) = setup();
    let u = add(&mut ui, f, UpDown::default(), [20.0, 20.0, 94.0, 32.0]);
    let p = PointF::new(60.0, 36.0);
    turn(&mut ui, f, p, WHEEL_LINE);
    assert_eq!(prop(&ui, u, "value"), "1", "sem o foco, a roda é da tela");
    ui.set_focus(u);
    turn(&mut ui, f, p, WHEEL_LINE);
    assert_eq!(prop(&ui, u, "value"), "2");
    turn(&mut ui, f, p, -WHEEL_LINE);
    assert_eq!(prop(&ui, u, "value"), "1");
    key(&mut ui, f, Key::End);
    assert_eq!(prop(&ui, u, "value"), "10");
    key(&mut ui, f, Key::Home);
    assert_eq!(prop(&ui, u, "value"), "0");
}

/// Segurar a seta do NumberBox repete; soltar para.
#[test]
fn number_box_held_arrow_repeats() {
    let (mut ui, f) = setup();
    let n = add(&mut ui, f, NumberBox::default(), [20.0, 20.0, 160.0, 32.0]);
    ui.set_prop(n, "max", 1000.0).unwrap();
    ui.set_prop(n, "value", 10.0).unwrap();
    let up = PointF::new(170.0, 28.0);
    ui.pointer_move(f, at(up.x, up.y));
    ui.pointer_down(f, at(up.x, up.y));
    pump(&mut ui);
    assert_eq!(prop(&ui, n, "value"), "11");
    for _ in 0..30 {
        ui.set_time(ui.time() + 0.05);
        ui.run_timers();
        pump(&mut ui);
    }
    let held: f64 = prop(&ui, n, "value").parse().unwrap();
    assert!(held > 15.0, "segurar não repetiu: {held}");
    ui.pointer_up(f, at(up.x, up.y));
    for _ in 0..10 {
        ui.set_time(ui.time() + 0.1);
        ui.run_timers();
        pump(&mut ui);
    }
    assert_eq!(prop(&ui, n, "value"), held.to_string(), "continuou depois de soltar");
}

/// Corrigir o dígito do meio troca só ele, pelas setas ou pelo clique.
#[test]
fn otp_corrects_a_middle_digit() {
    let (mut ui, f) = setup();
    let o = add(&mut ui, f, OtpInput::default(), [20.0, 20.0, 280.0, 44.0]);
    ui.set_focus(o);
    ui.text_input(f, "123456");
    pump(&mut ui);
    keys(&mut ui, f, &[Key::Home, Key::Right, Key::Right]);
    ui.text_input(f, "9");
    pump(&mut ui);
    assert_eq!(prop(&ui, o, "text"), "129456");
    // A segunda caixa: o clique e outro dígito.
    let second = PointF::new(20.0 + 280.0 / 6.0 * 1.5, 40.0);
    click(&mut ui, f, second);
    ui.text_input(f, "7");
    pump(&mut ui);
    assert_eq!(prop(&ui, o, "text"), "179456");
    // Apagar o do meio e digitar outro no lugar não come os de depois.
    click(&mut ui, f, second);
    key(&mut ui, f, Key::Backspace);
    ui.text_input(f, "0");
    pump(&mut ui);
    assert_eq!(prop(&ui, o, "text"), "109456");
}

#[test]
fn wheel_picker_home_end_and_pages() {
    let (mut ui, f) = setup();
    let w = add(&mut ui, f, WheelPicker::default(), [20.0, 20.0, 200.0, 180.0]);
    ui.set_prop(w, "items", ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"]).unwrap();
    ui.set_prop(w, "item_index", 9i64).unwrap();
    ui.set_focus(w);
    let settle = |ui: &mut Ui| {
        for _ in 0..80 {
            ui.set_time(ui.time() + 0.05);
            ui.run_timers();
            pump(ui);
        }
    };
    key(&mut ui, f, Key::End);
    settle(&mut ui);
    assert_eq!(prop(&ui, w, "item_index"), "11");
    key(&mut ui, f, Key::PageUp);
    settle(&mut ui);
    let page: i64 = prop(&ui, w, "item_index").parse().unwrap();
    assert!((1..10).contains(&page), "o PageUp foi para {page}");
    key(&mut ui, f, Key::Home);
    settle(&mut ui);
    assert_eq!(prop(&ui, w, "item_index"), "0");
}

// ------------------------------------------------------------------ min e max

fn with_text<C: Component>(ui: &mut Ui, f: ComponentId, id: ComponentId, edit: fn(&mut C) -> &mut Edit, text: &str) -> String {
    ui.set_focus(id);
    edit(ui.get_mut::<C>(id).unwrap()).text = text.into();
    key(ui, f, Key::Enter);
    edit(ui.get_mut::<C>(id).unwrap()).error.clone()
}

/// Fora da faixa, o texto fica no campo marcado como erro e o valor não muda; dentro, o erro sai.
#[test]
fn date_edit_min_and_max() {
    let (mut ui, f) = setup();
    let d = add(&mut ui, f, DateEdit::new("2026-10-15"), [20.0, 20.0, 150.0, 32.0]);
    ui.set_prop(d, "min", "2026-10-10").unwrap();
    ui.set_prop(d, "max", "2026-10-20").unwrap();
    let edit: fn(&mut DateEdit) -> &mut Edit = |d| &mut d.edit;
    let changes = log(&mut ui, d, "on_change");
    let error = with_text(&mut ui, f, d, edit, "2026-10-25");
    assert!(error.contains("2026-10-10") && error.contains("2026-10-20"), "{error}");
    assert_eq!(prop(&ui, d, "date"), "2026-10-15");
    assert!(changes.borrow().is_empty());
    assert_eq!(with_text(&mut ui, f, d, edit, "2026-10-19"), "");
    assert_eq!(prop(&ui, d, "date"), "2026-10-19");
    // As setas param na ponta.
    keys(&mut ui, f, &[Key::Up, Key::Up, Key::Up]);
    assert_eq!(prop(&ui, d, "date"), "2026-10-20");
    // O valor do código fica, marcado.
    ui.set_prop(d, "date", "2026-11-05").unwrap();
    assert_eq!(prop(&ui, d, "date"), "2026-11-05");
    assert!(!ui.get::<DateEdit>(d).unwrap().edit.error.is_empty());
    ui.set_prop(d, "max", "").unwrap();
    assert_eq!(ui.get::<DateEdit>(d).unwrap().edit.error, "", "sem o limite, a marca tinha de sair");
}

/// No calendário, o dia fora da faixa sai apagado e não se escolhe, nem pelo clique nem pelo Enter.
#[test]
fn calendar_min_and_max_block_the_days() {
    let (mut ui, f) = setup();
    let c = add(&mut ui, f, Calendar::new("2026-10-15"), [20.0, 20.0, 280.0, 290.0]);
    ui.set_prop(c, "min", "2026-10-10").unwrap();
    ui.set_prop(c, "max", "2026-10-20").unwrap();
    let p = paint(&mut ui, f);
    let color = |t: &str| p.texts.iter().find(|x| x.0 == t).unwrap().2;
    assert_ne!(color("12"), color("25"), "o dia de fora não saiu apagado");
    let changes = log(&mut ui, c, "on_change");
    click(&mut ui, f, p.text("25").center());
    assert_eq!(prop(&ui, c, "date"), "2026-10-15");
    click(&mut ui, f, p.text("12").center());
    assert_eq!(prop(&ui, c, "date"), "2026-10-12");
    ui.set_focus(c);
    keys(&mut ui, f, &[Key::Up, Key::Enter]);
    assert_eq!(prop(&ui, c, "date"), "2026-10-12", "o Enter escolheu um dia de fora");
    assert_eq!(changes.borrow().len(), 1);
}

/// A hora: a faixa comum e a que passa da meia-noite.
#[test]
fn time_edit_min_and_max() {
    let (mut ui, f) = setup();
    let t = add(&mut ui, f, TimeEdit::new("09:00"), [20.0, 20.0, 120.0, 32.0]);
    ui.set_prop(t, "min", "08:00").unwrap();
    ui.set_prop(t, "max", "18:00").unwrap();
    let edit: fn(&mut TimeEdit) -> &mut Edit = |t| &mut t.edit;
    assert!(!with_text(&mut ui, f, t, edit, "19:30").is_empty());
    assert_eq!(prop(&ui, t, "time"), "09:00");
    assert_eq!(with_text(&mut ui, f, t, edit, "17:59"), "");
    keys(&mut ui, f, &[Key::Up, Key::Up, Key::Up]);
    assert_eq!(prop(&ui, t, "time"), "18:00");
    ui.set_prop(t, "min", "22:00").unwrap();
    ui.set_prop(t, "max", "06:00").unwrap();
    assert_eq!(with_text(&mut ui, f, t, edit, "23:30"), "");
    assert_eq!(with_text(&mut ui, f, t, edit, "05:00"), "");
    assert!(!with_text(&mut ui, f, t, edit, "12:00").is_empty());
    assert_eq!(prop(&ui, t, "time"), "05:00");
}

#[test]
fn date_time_edit_min_and_max() {
    let (mut ui, f) = setup();
    let d = add(&mut ui, f, DateTimeEdit::new("2026-10-15T10:00"), [20.0, 20.0, 200.0, 32.0]);
    ui.set_prop(d, "min", "2026-10-15T08:00").unwrap();
    let edit: fn(&mut DateTimeEdit) -> &mut Edit = |d| &mut d.edit;
    assert!(!with_text(&mut ui, f, d, edit, "2026-10-15 07:59").is_empty());
    assert_eq!(prop(&ui, d, "date_time"), "2026-10-15T10:00");
    assert_eq!(with_text(&mut ui, f, d, edit, "2026-10-15 08:00"), "");
    assert_eq!(prop(&ui, d, "date_time"), "2026-10-15T08:00");
}

/// Com `time_in_popup`: o Tab vai para a hora, as setas mudam, o clique no dia não fecha e o
/// Enter fecha. Sem ela, o calendário é o de sempre.
#[test]
fn date_time_edit_picks_the_time_in_the_calendar() {
    let (mut ui, f) = setup();
    let d = add(&mut ui, f, DateTimeEdit::new("2026-10-15T10:00"), [20.0, 20.0, 200.0, 32.0]);
    ui.set_focus(d);
    key(&mut ui, f, Key::F(4));
    let plain = popup::<Calendar>(&ui, f).expect("não abriu");
    let height = ui.control(plain).unwrap().height();
    key(&mut ui, f, Key::Escape);
    ui.set_prop(d, "time_in_popup", true).unwrap();
    key(&mut ui, f, Key::F(4));
    let cal = popup::<Calendar>(&ui, f).expect("não abriu com a hora");
    assert!(ui.control(cal).unwrap().height() > height);
    keys(&mut ui, f, &[Key::Tab, Key::Up, Key::Up]);
    assert_eq!(prop(&ui, d, "date_time"), "2026-10-15T12:00");
    keys(&mut ui, f, &[Key::Tab, Key::Down]);
    assert_eq!(prop(&ui, d, "date_time"), "2026-10-15T12:59");
    let day = paint(&mut ui, f).text("22").center();
    click(&mut ui, f, day);
    assert_eq!(prop(&ui, d, "date_time"), "2026-10-22T12:59");
    assert!(popup::<Calendar>(&ui, f).is_some(), "o clique no dia fechou");
    let ok = paint(&mut ui, f).text("OK").center();
    click(&mut ui, f, ok);
    assert!(popup::<Calendar>(&ui, f).is_none(), "o OK não fechou");
}

// ------------------------------------------------------------------ EventCalendar, CommandPalette, Pagination, ListHeader

#[test]
fn event_calendar_keyboard() {
    let (mut ui, f) = setup();
    let c = add(&mut ui, f, EventCalendar::default(), [10.0, 10.0, 700.0, 500.0]);
    ui.set_prop(c, "date", "2026-10-15").unwrap();
    let days = log(&mut ui, c, "on_day");
    ui.set_focus(c);
    keys(&mut ui, f, &[Key::Right, Key::Down, Key::Enter]);
    assert_eq!(prop(&ui, c, "date"), "2026-10-23");
    assert_eq!(days.borrow().len(), 1);
    assert!(days.borrow()[0].contains("2026-10-23"), "{:?}", days.borrow());
    key(&mut ui, f, Key::PageDown);
    assert!(prop(&ui, c, "date").starts_with("2026-11"));
    ui.set_prop(c, "date", "2026-10-15").unwrap();
    ui.set_prop(c, "view", "week").unwrap();
    key(&mut ui, f, Key::PageUp);
    assert_eq!(prop(&ui, c, "date"), "2026-10-08");
}

/// Os exemplos (os meses, os comandos) não aparecem no app de quem esqueceu de preencher.
#[test]
fn wheel_picker_and_command_palette_are_born_empty() {
    let (mut ui, f) = setup();
    let w = add(&mut ui, f, WheelPicker::default(), [0.0, 0.0, 200.0, 180.0]);
    let c = add(&mut ui, f, CommandPalette::default(), [220.0, 0.0, 360.0, 300.0]);
    ui.invoke(c, "open", &[]).unwrap();
    ui.layout();
    for (key_pressed, id) in [(Key::End, w), (Key::Enter, c), (Key::Down, c)] {
        ui.set_focus(id);
        key(&mut ui, f, key_pressed);
    }
    let texts: Vec<String> = paint(&mut ui, f).texts.iter().map(|(t, _, _)| t.clone()).collect();
    assert!(!texts.iter().any(|t| t == "Janeiro" || t == "Salvar"), "{texts:?}");
    assert!(ui.access_items(w).is_empty() && ui.access_items(c).is_empty());
}

/// O destaque do mouse: só com `hover_highlight`, nos três controles.
#[test]
fn hover_highlight_is_off_by_default() {
    let (mut ui, f) = setup();
    let e = add(&mut ui, f, EventCalendar::default(), [0.0, 0.0, 400.0, 300.0]);
    let p = add(&mut ui, f, Pagination::default(), [0.0, 320.0, 360.0, 36.0]);
    let c = add(&mut ui, f, CommandPalette::default(), [420.0, 0.0, 360.0, 400.0]);
    ui.set_prop(c, "items", r#"[{"name":"Abrir"},{"name":"Buscar"},{"name":"Copiar"}]"#).unwrap();
    ui.invoke(c, "open", &[]).unwrap();
    ui.layout();
    let shot = paint(&mut ui, f);
    // O 3 da paginação (o calendário também tem um).
    let page = shot.texts.iter().find(|(t, r, _)| t == "3" && r.y > 310.0).unwrap().1.center();
    let points = [(e, PointF::new(200.0, 200.0)), (p, page), (c, shot.text("Copiar").center())];
    for (id, point) in points {
        let mut counts = Vec::new();
        for on in [false, true] {
            ui.set_prop(id, "hover_highlight", on).unwrap();
            ui.pointer_move(f, at(799.0, 599.0));
            let out = paint(&mut ui, f).fills.len();
            ui.pointer_move(f, at(point.x, point.y));
            counts.push(paint(&mut ui, f).fills.len() - out);
        }
        assert_eq!(counts, [0, 1], "{:?}", ui.class_name(id));
        ui.set_prop(id, "hover_highlight", false).unwrap();
    }
}

#[test]
fn list_header_sorts_by_keyboard() {
    let (mut ui, f) = setup();
    let h = add(&mut ui, f, ListHeader::default(), [0.0, 0.0, 400.0, 32.0]);
    assert!(!ui.control(h).unwrap().can_focus(), "sem coluna que ordena, o Tab passa direto");
    ui.set_prop(h, "columns", r#"[{"title":"Nome","part":"a","width":100,"sortable":true},{"title":"Foto","part":"b","width":100},{"title":"Data","part":"c","width":100,"sortable":true}]"#).unwrap();
    let sorts = log(&mut ui, h, "on_sort");
    ui.set_focus(h);
    keys(&mut ui, f, &[Key::Right, Key::Enter, Key::Enter, Key::Left, Key::Space]);
    assert_eq!(*sorts.borrow(), ["c", "c", "a"]);
    assert_eq!(prop(&ui, h, "sort_part"), "a");
}

// ------------------------------------------------------------------ EmojiPicker

/// Da busca, a seta para baixo entra na grade; as setas andam, o Enter escolhe, e a seta para
/// cima na primeira linha volta à busca.
#[test]
fn emoji_picker_keyboard() {
    let (mut ui, f) = setup();
    let e = add(&mut ui, f, EmojiPicker::default(), [10.0, 10.0, 360.0, 360.0]);
    let picked = log(&mut ui, e, "on_select");
    ui.set_focus(e);
    pump(&mut ui);
    paint(&mut ui, f);
    // Sem entrar na grade, o Enter continua do campo.
    key(&mut ui, f, Key::Enter);
    assert!(picked.borrow().is_empty());
    let all: Vec<&str> = ui.get::<EmojiPicker>(e).unwrap().sections().into_iter().flat_map(|(_, items)| items).collect();
    let columns = ((360.0f32 - 8.0) / 44.0) as usize;
    keys(&mut ui, f, &[Key::Down, Key::Right, Key::Right, Key::Down, Key::Enter]);
    assert_eq!(*picked.borrow(), [all[columns + 2]]);
    // O escolhido entrou nos recentes, e o cursor continua no mesmo emoji.
    key(&mut ui, f, Key::Enter);
    assert_eq!(*picked.borrow(), [all[columns + 2], all[columns + 2]]);
    let ring = paint(&mut ui, f).strokes.iter().any(|(r, _)| r.width == 40.0 && r.height == 40.0);
    assert!(ring, "o emoji do teclado não ficou marcado");
    // Longe: a grade rola até o cursor.
    for _ in 0..12 {
        key(&mut ui, f, Key::PageDown);
    }
    key(&mut ui, f, Key::Enter);
    let far = picked.borrow().last().unwrap().clone();
    assert!(all.iter().position(|x| *x == far).unwrap() > 300);
    assert!(paint(&mut ui, f).texts.iter().any(|(t, _, _)| *t == far), "o emoji escolhido não está à vista");
    // Outra busca: o teclado volta para o campo, e o texto continua entrando nele.
    ui.text_input(f, "cor");
    pump(&mut ui);
    assert_eq!(prop(&ui, e, "filter"), "cor");
    let found = ui.get::<EmojiPicker>(e).unwrap().sections()[0].1[0];
    keys(&mut ui, f, &[Key::Down, Key::Enter]);
    assert_eq!(picked.borrow().last().unwrap(), found);
    keys(&mut ui, f, &[Key::Up]);
    let ring = paint(&mut ui, f).strokes.iter().any(|(r, _)| r.width == 40.0 && r.height == 40.0);
    assert!(!ring, "a seta para cima não voltou à busca");
}

// ------------------------------------------------------------------ ListView

/// O `image` do item: um recurso ou o nome de um ícone, e o título ao lado.
#[test]
fn list_view_item_image() {
    let (mut ui, f) = setup();
    ui.put_resource("assets/ana.png", b"\x89PNG\r\n\x1a\n....".to_vec());
    let l = add(&mut ui, f, ListView::default(), [0.0, 0.0, 300.0, 300.0]);
    ui.set_prop(l, "items", r#"[{"title":"Ana","image":"assets/ana.png"},{"title":"Bia","image":"search"},{"title":"Sem"},{"title":"Falta","image":"assets/nao-existe.png"}]"#).unwrap();
    let p = paint(&mut ui, f);
    assert_eq!(p.images.len(), 1, "a imagem do recurso");
    assert!(p.paths > 0, "o ícone pelo nome");
    let plain = p.text("Sem").x;
    assert_eq!(p.text("Ana").x, p.text("Bia").x);
    assert!(p.text("Ana").x > plain + 30.0);
    assert_eq!(p.text("Falta").x, p.text("Ana").x, "a imagem que falta tirou o título do lugar");
    // Acrescentar pelo código não perde as imagens.
    ui.get_mut::<ListView>(l).unwrap().add(ListItem::new("Nova", ""));
    assert!(prop(&ui, l, "items").contains("assets/ana.png"));
    assert_eq!(paint(&mut ui, f).images.len(), 1);
}

/// A lista grande entrega à acessibilidade só as linhas à vista, com o total à parte.
#[test]
fn list_view_accessibility_is_windowed() {
    let (mut ui, f) = setup();
    let l = add(&mut ui, f, ListView::default(), [0.0, 0.0, 300.0, 300.0]);
    ui.get_mut::<ListView>(l).unwrap().set_items((0..5000).map(|i| ListItem::new(format!("item {i}"), "")).collect());
    paint(&mut ui, f);
    ui.set_prop(l, "item_index", 3000).unwrap();
    paint(&mut ui, f);
    let items = ui.access_items(l);
    assert!(items.len() < 100, "{} itens", items.len());
    assert_eq!(ui.access_table_size(l), Some((5000, 1)));
    let index = items.iter().position(|i| i.name == "item 3000").expect("a linha à vista ficou de fora");
    assert!(ui.access_action(l, index, ItemAction::Click));
    assert_eq!(prop(&ui, l, "item_index"), "3000");
}

// ------------------------------------------------------------------ ChatView

fn chat(ui: &mut Ui, f: ComponentId, count: usize) -> ComponentId {
    let c = add(ui, f, ChatView::default(), [0.0, 0.0, 400.0, 300.0]);
    let list: Vec<String> = (0..count).map(|i| format!(r#"{{"id":"m{i}","author":"Ana","text":"mensagem numero {i}","time":"10:00"}}"#)).collect();
    ui.invoke(c, "add_messages", &[PropValue::from(format!("[{}]", list.join(",")))]).unwrap();
    paint(ui, f);
    c
}

/// Por padrão a conversa não pega o foco (o clique não tira o cursor do campo de escrever) nem
/// mostra a barra.
#[test]
fn chat_does_not_take_the_focus_by_default() {
    let (mut ui, f) = setup();
    chat(&mut ui, f, 40);
    let edit = add(&mut ui, f, Edit::default(), [0.0, 400.0, 200.0, 32.0]);
    ui.set_focus(edit);
    click(&mut ui, f, PointF::new(100.0, 150.0));
    assert_eq!(ui.focused(f), Some(edit));
}

/// Com `selectable`: arrastar seleciona um trecho, o Ctrl+C copia, o duplo clique pega a palavra
/// e o Ctrl+A, a mensagem.
#[test]
fn chat_selects_and_copies() {
    let (mut ui, f) = setup();
    let c = chat(&mut ui, f, 3);
    ui.set_prop(c, "selectable", true).unwrap();
    let b = board(&mut ui);
    let r = paint(&mut ui, f).text("mensagem numero 1");
    let y = r.center().y;
    ui.pointer_move(f, at(r.x + 1.0, y));
    ui.pointer_down(f, at(r.x + 1.0, y));
    ui.pointer_move(f, at(r.x + 64.0, y));
    ui.pointer_up(f, at(r.x + 64.0, y));
    pump(&mut ui);
    assert_eq!(ui.focused(f), Some(c));
    ctrl(&mut ui, f, 'c');
    assert_eq!(b.0.borrow().text.as_deref(), Some("mensagem"));
    click(&mut ui, f, PointF::new(r.x + 84.0, y));
    click(&mut ui, f, PointF::new(r.x + 84.0, y));
    assert_eq!(ui.invoke(c, "selected_text", &[]).unwrap(), PropValue::from("numero"));
    ctrl(&mut ui, f, 'a');
    ctrl(&mut ui, f, 'c');
    assert_eq!(b.0.borrow().text.as_deref(), Some("mensagem numero 1"));
    // A mensagem saiu: a seleção não aponta para outra.
    ui.invoke(c, "remove_message", &[PropValue::from("m1")]).unwrap();
    assert_eq!(ui.invoke(c, "selected_text", &[]).unwrap(), PropValue::from(""));
}

/// O texto que quebra de linha (e com acento) copia igual ao original.
#[test]
fn chat_copies_wrapped_text() {
    let (mut ui, f) = setup();
    let c = add(&mut ui, f, ChatView::default(), [0.0, 0.0, 300.0, 400.0]);
    let text = "primeira linha é comprida e quebra sozinha\n\nsegunda, depois de uma linha vazia";
    ui.get_mut::<ChatView>(c).unwrap().add_message(ChatMessage { id: "a".into(), text: text.into(), ..Default::default() });
    ui.set_prop(c, "selectable", true).unwrap();
    let p = paint(&mut ui, f);
    let words = |w: &str| p.texts.iter().find(|(t, _, _)| t.contains(w)).unwrap().1;
    let (first, last) = (words("primeira"), words("vazia"));
    ui.pointer_move(f, at(first.x, first.center().y));
    ui.pointer_down(f, at(first.x, first.center().y));
    ui.pointer_move(f, at(290.0, last.center().y));
    ui.pointer_up(f, at(290.0, last.center().y));
    assert_eq!(ui.get::<ChatView>(c).unwrap().selected_text(), text);
}

/// O teclado e a barra rolam a conversa; no fim, ela volta a acompanhar as mensagens novas.
#[test]
fn chat_scrolls_by_keyboard_and_bar() {
    let (mut ui, f) = setup();
    let c = chat(&mut ui, f, 60);
    let shows = |ui: &mut Ui, n: usize| {
        let name = format!("mensagem numero {n}");
        paint(ui, f).texts.iter().any(|(t, r, _)| *t == name && r.y >= 0.0 && r.bottom() <= 300.0)
    };
    assert!(shows(&mut ui, 59));
    ui.set_prop(c, "selectable", true).unwrap();
    ui.set_focus(c);
    key(&mut ui, f, Key::Home);
    assert!(shows(&mut ui, 0) && !shows(&mut ui, 59));
    key(&mut ui, f, Key::PageDown);
    assert!(!shows(&mut ui, 0));
    key_m(&mut ui, f, Key::End, Modifiers { ctrl: true, ..Default::default() });
    assert!(shows(&mut ui, 59));
    ui.invoke(c, "add_messages", &[PropValue::from(r#"{"id":"n","author":"Ana","text":"mensagem numero 60"}"#)]).unwrap();
    assert!(shows(&mut ui, 60), "no fim, a nova não apareceu");
    // A barra: só com a propriedade.
    let edge = PointF::new(396.0, 2.0);
    click(&mut ui, f, edge);
    assert!(shows(&mut ui, 60));
    ui.set_prop(c, "scroll_bar", true).unwrap();
    paint(&mut ui, f);
    click(&mut ui, f, edge);
    assert!(shows(&mut ui, 0), "o clique no topo da barra não rolou");
}

// ------------------------------------------------------------------ RichEditor

fn rich(ui: &mut Ui, f: ComponentId, html: &str) -> ComponentId {
    let e = add(ui, f, RichEditor::new(html), [0.0, 0.0, 600.0, 300.0]);
    ui.set_focus(e);
    e
}

/// O copiado leva o HTML; o colado entra como texto por padrão e com o formato com `rich_paste`.
#[test]
fn rich_editor_copies_and_pastes_the_format() {
    let (mut ui, f) = setup();
    let b = board(&mut ui);
    let from = rich(&mut ui, f, "<h1>Título</h1><p>um <b>forte</b></p><ul><li>item</li></ul>");
    ctrl(&mut ui, f, 'a');
    ctrl(&mut ui, f, 'c');
    assert_eq!(b.0.borrow().text.as_deref(), Some("Título\num forte\nitem"));
    assert_eq!(b.0.borrow().html.clone(), Some(prop(&ui, from, "html")));
    let to = rich(&mut ui, f, "");
    ctrl(&mut ui, f, 'v');
    assert!(!prop(&ui, to, "html").contains("<b>"), "por padrão, só o texto");
    ui.set_prop(to, "html", "").unwrap();
    ui.set_prop(to, "rich_paste", true).unwrap();
    ctrl(&mut ui, f, 'v');
    assert_eq!(prop(&ui, to, "html"), prop(&ui, from, "html"));
    ctrl(&mut ui, f, 'z');
    assert_eq!(prop(&ui, to, "html"), "", "o colar é um passo só do desfazer");
    // Ctrl+Shift+V: sem o formato.
    key_m(&mut ui, f, Key::Char('v'), Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert!(!prop(&ui, to, "html").contains("<h1>"));
}

/// Um pedaço de uma linha entra no meio de outra sem trazer o parágrafo dele.
#[test]
fn rich_editor_pastes_a_word_inside_a_line() {
    let (mut ui, f) = setup();
    board(&mut ui);
    let from = rich(&mut ui, f, "<h1>um <b>forte</b> aqui</h1>");
    ui.get_mut::<RichEditor>(from).unwrap().select(3, 8);
    ctrl(&mut ui, f, 'c');
    let to = rich(&mut ui, f, "<p>antes depois</p>");
    ui.set_prop(to, "rich_paste", true).unwrap();
    ui.get_mut::<RichEditor>(to).unwrap().select(6, 6);
    ctrl(&mut ui, f, 'v');
    let html = prop(&ui, to, "html");
    assert!(html.contains("antes <b>forte</b>depois") && !html.contains("h1"), "{html}");
}

/// O HTML de outro programa: só o fragmento, sem o estilo nem o script, com o formato do `style`.
#[test]
fn rich_editor_pastes_html_from_other_programs() {
    let (mut ui, f) = setup();
    let b = board(&mut ui);
    *b.0.borrow_mut() = ClipboardContent::text("x").with_html(
        "<html><head><title>T</title><style>p{color:red}</style></head><body><!--StartFragment--><b style=\"font-weight:normal\"><p>um <span style=\"font-weight:700\">forte</span> e <span style=\"font-style:italic\">leve</span></p></b><script>alert(1)</script><!-- nota --><!--EndFragment--></body></html>",
    );
    let e = rich(&mut ui, f, "");
    ui.set_prop(e, "rich_paste", true).unwrap();
    ctrl(&mut ui, f, 'v');
    assert_eq!(prop(&ui, e, "html"), "um <b>forte</b> e <i>leve</i>");
}

// ------------------------------------------------------------------ BlockEditor

/// O documento salvo volta pelo nome, com os cartões no lugar; a chave desconhecida é recusada e
/// não estraga o que está aberto; `clear` esvazia.
#[test]
fn block_editor_set_document_and_clear() {
    let (mut ui, f) = setup();
    let e = add(&mut ui, f, BlockEditor::new(), [0.0, 0.0, 400.0, 300.0]);
    ui.invoke(e, "insert_text", &["abc".into()]).unwrap();
    let card = ui.add(Panel::default(), f);
    ui.invoke(e, "insert_object", &["a".into(), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
    ui.invoke(e, "insert_text", &["def".into()]).unwrap();
    let saved = ui.invoke(e, "document", &[]).unwrap();
    let changes = log(&mut ui, e, "on_change");
    let other = r#"[{"kind":"object","key":"a"},{"kind":"text","text":"depois"}]"#;
    ui.invoke(e, "set_document", &[other.into()]).unwrap();
    let PropValue::String(now) = ui.invoke(e, "document", &[]).unwrap() else { panic!() };
    assert!(now.contains("depois") && !now.contains("abc"), "{now}");
    assert_eq!(ui.invoke(e, "undo", &[]).unwrap(), PropValue::Bool(false), "o desfazer tinha de recomeçar");
    ui.invoke(e, "set_document", &[saved.clone()]).unwrap();
    assert_eq!(ui.invoke(e, "document", &[]).unwrap(), saved);
    assert!(ui.invoke(e, "set_document", &[r#"[{"kind":"object","key":"z"}]"#.into()]).is_err());
    assert_eq!(ui.invoke(e, "document", &[]).unwrap(), saved);
    ui.invoke(e, "clear", &[]).unwrap();
    pump(&mut ui);
    let PropValue::String(empty) = ui.invoke(e, "document", &[]).unwrap() else { panic!() };
    assert!(!empty.contains("abc") && !empty.contains("object"), "{empty}");
    assert!(!ui.contains(card), "o cartão continuou vivo");
    assert!(changes.borrow().is_empty(), "abrir e limpar não são mudança do usuário");
    // Vazio, continua aceitando texto e a mesma chave.
    ui.invoke(e, "insert_text", &["novo".into()]).unwrap();
    let card = ui.add(Panel::default(), f);
    ui.invoke(e, "insert_object", &["a".into(), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
}
