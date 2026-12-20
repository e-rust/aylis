//! O lote texto-entrada da auditoria de 10/12: os defeitos corrigidos e as decisões aplicadas
//! no Edit, Memo, CodeEditor, RichEditor, NumberBox, UpDown, OtpInput, HotkeyEdit, PopupEdit,
//! ChatView, ComboBox e AnimatedText. Cada teste falha sem a correção dele.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Um `Canvas` que só guarda os textos pintados e conta as medidas.
#[derive(Default)]
struct Probe {
    texts: Vec<String>,
    measured: usize,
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
        self.measured += 1;
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

fn setup() -> (Ui, ComponentId) {
    setup_size(800.0, 600.0)
}

/// O idioma é do processo: o teste em inglês passa sozinho, e os outros (que leem os textos em
/// português) esperam. Cada teste roda na sua thread, que guarda a leitura até o fim dele.
static LANGUAGE: std::sync::RwLock<()> = std::sync::RwLock::new(());

thread_local! {
    static READING: RefCell<Option<std::sync::RwLockReadGuard<'static, ()>>> = const { RefCell::new(None) };
    static WRITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// O idioma de volta ao português no fim do teste em inglês, mesmo se ele falhar.
struct English(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>);

impl English {
    fn set() -> Self {
        let guard = LANGUAGE.write().unwrap_or_else(|e| e.into_inner());
        WRITING.set(true);
        aylis_core::messages::set_language("en");
        English(guard)
    }
}

impl Drop for English {
    fn drop(&mut self) {
        aylis_core::messages::set_language("pt");
        WRITING.set(false);
    }
}

fn setup_size(w: f32, h: f32) -> (Ui, ComponentId) {
    if !WRITING.get() {
        READING.with(|r| {
            r.borrow_mut().get_or_insert_with(|| LANGUAGE.read().unwrap_or_else(|e| e.into_inner()));
        });
    }
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", w, h));
    (ui, f)
}

fn place(ui: &mut Ui, id: ComponentId, x: f32, y: f32, w: f32, h: f32) {
    ui.control_mut(id).unwrap().set_rect(x, y, w, h);
}

fn paint(ui: &mut Ui, f: ComponentId) -> Probe {
    let mut p = Probe::default();
    ui.layout();
    ui.paint(f, &mut p);
    p
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    let e = PointerEvent { position: PointF::new(x, y), ..Default::default() };
    ui.pointer_move(f, e);
    ui.pointer_down(f, e);
    ui.pointer_up(f, e);
    ui.process_events();
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    keym(ui, f, key, Modifiers::default());
}

fn ctrl(ui: &mut Ui, f: ComponentId, c: char) {
    keym(ui, f, Key::Char(c), Modifiers { ctrl: true, ..Default::default() });
}

fn keym(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    let e = KeyEvent { key, modifiers, ..Default::default() };
    ui.key_down(f, e);
    ui.key_up(f, e);
    ui.process_events();
}

fn type_text(ui: &mut Ui, f: ComponentId, text: &str) {
    for c in text.chars() {
        let k = if c == ' ' { Key::Space } else { Key::Char(c) };
        let e = KeyEvent { key: k, ..Default::default() };
        ui.key_down(f, e);
        ui.text_input(f, &c.to_string());
        ui.key_up(f, e);
    }
    ui.process_events();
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

fn text_of(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "text") {
        Ok(PropValue::String(s)) => s,
        Ok(other) => format!("{other:?}"),
        Err(e) => format!("<erro {e:?}>"),
    }
}

fn num(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    ui.get_prop(id, name).unwrap().to_f64().unwrap()
}

fn edit_with(ui: &mut Ui, f: ComponentId, text: &str) -> ComponentId {
    let e = ui.add(Edit::new(text), f);
    place(ui, e, 10.0, 10.0, 300.0, 32.0);
    ui.layout();
    ui.set_focus(e);
    let _ = ui.set_prop(e, "text", text);
    e
}

fn memo_with(ui: &mut Ui, f: ComponentId, text: &str) -> ComponentId {
    let m = ui.add(Memo::default(), f);
    place(ui, m, 10.0, 10.0, 400.0, 300.0);
    let _ = ui.set_prop(m, "text", text);
    ui.layout();
    ui.set_focus(m);
    m
}

fn number(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let n = ui.add(NumberBox::new(5.0, 0.0, 100.0), f);
    place(ui, n, 10.0, 10.0, 120.0, 32.0);
    ui.layout();
    ui.set_focus(n);
    n
}

fn updown(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let u = ui.add(UpDown::default(), f);
    place(ui, u, 10.0, 10.0, 94.0, 32.0);
    ui.layout();
    ui.set_focus(u);
    u
}

fn otp(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let o = ui.create("OtpInput", Some(f)).unwrap();
    place(ui, o, 10.0, 10.0, 280.0, 48.0);
    ui.layout();
    ui.set_focus(o);
    o
}

fn popup_rect(ui: &mut Ui, combo: ComponentId) -> Option<RectF> {
    let _ = combo;
    let root = ui.root_of(combo);
    ui.layout();
    let kids: Vec<ComponentId> = ui.children(root).to_vec();
    let k = kids.into_iter().find(|k| ui.component(*k).is_some_and(|c| c.class_name() == "ComboPopup"))?;
    let b = ui.control(k)?;
    Some(b.bounds())
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("Opção {i:03}")).collect()
}

fn combo_at(ui: &mut Ui, f: ComponentId, items: &[String], x: f32, y: f32, w: f32) -> ComponentId {
    let c = ui.add(ComboBox::default(), f);
    let _ = ui.set_prop(c, "items", items.join(";"));
    place(ui, c, x, y, w, 32.0);
    ui.layout();
    ui.set_focus(c);
    c
}

fn form_rect(ui: &Ui, f: ComponentId) -> RectF {
    let b = ui.control(f).unwrap();
    RectF::new(0.0, 0.0, b.width(), b.height())
}

fn inside(outer: RectF, r: RectF) -> bool {
    r.x >= outer.x - 0.5 && r.y >= outer.y - 0.5 && r.right() <= outer.right() + 0.5 && r.bottom() <= outer.bottom() + 0.5
}

fn rich(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let r = ui.create("RichEditor", Some(f)).unwrap();
    place(ui, r, 10.0, 10.0, 500.0, 300.0);
    let _ = ui.set_prop(r, "html", "<p>fixo</p>");
    ui.layout();
    ui.set_focus(r);
    r
}

fn html_of(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "html") {
        Ok(PropValue::String(s)) => s,
        other => format!("{other:?}"),
    }
}

fn text_of_hotkey(ui: &Ui, h: ComponentId) -> String {
    match ui.get_prop(h, "hotkey") {
        Ok(PropValue::String(s)) => s,
        other => format!("{other:?}"),
    }
}

#[test]
fn edit_backspace_removes_the_whole_emoji() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "a👨‍👩‍👧");
    key(&mut ui, f, Key::Backspace);
    assert_eq!(text_of(&ui, e), "a", "o Backspace apaga o emoji inteiro (a família é um caractere só na tela)");
}

#[test]
fn edit_backspace_removes_flag_and_skin_tone() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "x🇧🇷");
    key(&mut ui, f, Key::Backspace);
    assert_eq!(text_of(&ui, e), "x", "bandeira");
    let _ = ui.set_prop(e, "text", "x👍🏽");
    key(&mut ui, f, Key::Backspace);
    assert_eq!(text_of(&ui, e), "x", "tom de pele");
}

#[test]
fn edit_left_arrow_skips_the_whole_cluster() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "e\u{301}");
    key(&mut ui, f, Key::Left);
    assert_eq!(num(&ui, e, "sel_start"), 0.0, "o acento combinado anda junto com a letra");
}

#[test]
fn memo_backspace_removes_the_whole_emoji() {
    let (mut ui, f) = setup();
    let m = memo_with(&mut ui, f, "a👨‍👩‍👧");
    ctrl(&mut ui, f, 'a');
    key(&mut ui, f, Key::End);
    keym(&mut ui, f, Key::End, Modifiers { ctrl: true, ..Default::default() });
    key(&mut ui, f, Key::Backspace);
    assert_eq!(text_of(&ui, m), "a");
}

#[test]
fn code_editor_emoji_and_backspace() {
    let (mut ui, f) = setup();
    let c = ui.create("CodeEditor", Some(f)).unwrap();
    place(&mut ui, c, 10.0, 10.0, 400.0, 300.0);
    let _ = ui.set_prop(c, "text", "// 👍🏽");
    ui.layout();
    ui.set_focus(c);
    keym(&mut ui, f, Key::End, Modifiers { ctrl: true, ..Default::default() });
    key(&mut ui, f, Key::Backspace);
    assert_eq!(text_of(&ui, c), "// ");
}

#[test]
fn rich_editor_emoji_and_undo() {
    let (mut ui, f) = setup();
    let r = rich(&mut ui, f);
    keym(&mut ui, f, Key::End, Modifiers { ctrl: true, ..Default::default() });
    ui.text_input(f, "👨‍👩‍👧");
    key(&mut ui, f, Key::Backspace);
    println!("RichEditor emoji + Backspace: {:?}", html_of(&ui, r));
    assert!(!html_of(&ui, r).contains('\u{200d}'), "sobrou pedaço do emoji: {:?}", html_of(&ui, r));
}

#[test]
fn edit_mask_typing_in_the_middle_keeps_the_caret() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "");
    let _ = ui.set_prop(e, "mask", "(##) #####-####");
    let _ = ui.set_prop(e, "text", "11987654321");
    assert_eq!(text_of(&ui, e), "(11) 98765-4321");
    // O cursor depois do "(11) 9": apaga o 9 e digita 8.
    let _ = ui.set_prop(e, "sel_start", 6i64);
    let _ = ui.set_prop(e, "sel_length", 0i64);
    key(&mut ui, f, Key::Backspace);
    let after_bs = num(&ui, e, "sel_start");
    println!("depois do Backspace no meio: {:?} cursor {after_bs}", text_of(&ui, e));
    assert!(after_bs < 8.0, "o cursor fica onde apagou (no meio), não vai para o fim: {after_bs}");
}

#[test]
fn edit_paste_of_two_lines_keeps_a_separator() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "");
    clipboard::set_text(&mut ui, "Rua A\r\nCentro");
    ctrl(&mut ui, f, 'v');
    println!("colado: {:?}", text_of(&ui, e));
    assert_ne!(text_of(&ui, e), "Rua ACentro", "as linhas não grudam");
}

#[test]
fn edit_max_length_does_not_split_an_emoji() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "ab");
    let _ = ui.set_prop(e, "max_length", 3i64);
    ui.text_input(f, "👍🏽");
    println!("max_length 3, 'ab' + 👍🏽: {:?}", text_of(&ui, e));
    assert!(text_of(&ui, e) == "ab" || text_of(&ui, e) == "ab👍🏽", "não corta o emoji ao meio: {:?}", text_of(&ui, e));
}

#[test]
fn edit_password_never_copies_and_ctrl_backspace_deletes_all() {
    let (mut ui, f) = setup();
    let e = edit_with(&mut ui, f, "ab cd");
    let _ = ui.set_prop(e, "password", true);
    clipboard::set_text(&mut ui, "antes");
    ctrl(&mut ui, f, 'a');
    ctrl(&mut ui, f, 'c');
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("antes"), "senha não copia");
    key(&mut ui, f, Key::End);
    keym(&mut ui, f, Key::Backspace, Modifiers { ctrl: true, ..Default::default() });
    println!("senha 'ab cd' + Ctrl+Backspace: {:?}", text_of(&ui, e));
    assert_eq!(text_of(&ui, e), "", "na senha, Ctrl+Backspace apaga tudo (não revela onde há espaço)");
}

#[test]
fn number_box_read_only_blocks_arrows_and_spin() {
    let (mut ui, f) = setup();
    let n = number(&mut ui, f);
    let r = ui.set_prop(n, "read_only", true);
    println!("NumberBox read_only: {r:?}");
    key(&mut ui, f, Key::Up);
    click(&mut ui, f, 10.0 + 120.0 - 5.0, 14.0);
    ui.wheel(f, WheelEvent { position: PointF::new(50.0, 20.0), delta: PointF::new(0.0, 1.0), ..Default::default() });
    assert_eq!(num(&ui, n, "value"), 5.0, "somente leitura não muda pelas setas, pela roda nem pelos botões");
}

#[test]
fn number_box_thousand_separator() {
    let (mut ui, f) = setup();
    ui.services_mut().locale = Some(Box::new(aylis_core::platform::LocaleInfo { decimal_separator: ',', thousand_separator: '.', ..Default::default() }));
    let n = number(&mut ui, f);
    ui.layout();
    let _ = ui.set_prop(n, "max", 1_000_000.0);
    ctrl(&mut ui, f, 'a');
    type_text(&mut ui, f, "1.234");
    key(&mut ui, f, Key::Enter);
    println!("NumberBox (decimals 0, separador {:?}) com '1.234': {}", ui.locale().decimal_separator, num(&ui, n, "value"));
    assert_eq!(num(&ui, n, "value"), 1234.0, "com decimals 0, '1.234' é mil duzentos e trinta e quatro");
}

#[test]
fn number_box_horizontal_wheel_does_not_change_the_value() {
    let (mut ui, f) = setup();
    let n = number(&mut ui, f);
    ui.wheel(f, WheelEvent { position: PointF::new(50.0, 20.0), delta: PointF::new(30.0, 0.0), ..Default::default() });
    assert_eq!(num(&ui, n, "value"), 5.0, "a roda na horizontal não mexe no número");
}

#[test]
fn form_escape_reaches_the_cancel_button_from_a_number_box() {
    let (mut ui, f) = setup();
    let n = number(&mut ui, f);
    let b = ui.add(Button::new("Cancelar"), f);
    place(&mut ui, b, 10.0, 100.0, 80.0, 30.0);
    let _ = ui.set_prop(b, "cancel_button", true);
    let clicks = log(&mut ui, b, "on_click");
    ui.set_focus(n);
    key(&mut ui, f, Key::Escape);
    println!("Esc no NumberBox sem nada digitado: cliques no Cancelar = {}", clicks.borrow().len());
    assert_eq!(clicks.borrow().len(), 1, "sem edição pendente, o Esc é do form");
}

#[test]
fn number_box_escape_with_pending_edit_reverts_only() {
    let (mut ui, f) = setup();
    let n = number(&mut ui, f);
    ctrl(&mut ui, f, 'a');
    type_text(&mut ui, f, "9");
    key(&mut ui, f, Key::Escape);
    assert_eq!(text_of(&ui, n), "5");
}

#[test]
fn updown_hold_inside_repeats() {
    let (mut ui, f) = setup();
    let u = updown(&mut ui, f);
    let _ = ui.set_prop(u, "max", 1000.0);
    let down = PointerEvent { position: PointF::new(90.0, 20.0), ..Default::default() };
    ui.pointer_down(f, down);
    for _ in 0..10 {
        ui.advance(0.1);
        let _ = paint(&mut ui, f);
    }
    let v = num(&ui, u, "value");
    ui.pointer_up(f, down);
    println!("UpDown segurando dentro 1 s: {v}");
    assert!(v > 3.0, "{v}");
}

#[test]
fn updown_hold_outside_after_timers_run() {
    let (mut ui, f) = setup();
    let u = updown(&mut ui, f);
    let _ = ui.set_prop(u, "max", 1000.0);
    let down = PointerEvent { position: PointF::new(90.0, 20.0), ..Default::default() };
    ui.pointer_down(f, down);
    ui.pointer_move(f, PointerEvent { position: PointF::new(500.0, 500.0), ..Default::default() });
    for _ in 0..10 {
        ui.advance(0.1);
        let _ = paint(&mut ui, f);
    }
    let v = num(&ui, u, "value");
    println!("UpDown segurando com o mouse fora, 1 s: {v}");
    assert!(v <= 3.0, "fora do botão, não repete: {v}");
}

#[test]
fn updown_decimal_step_accumulates_exactly() {
    let (mut ui, f) = setup();
    let u = updown(&mut ui, f);
    let _ = ui.set_prop(u, "value", 0.0);
    let _ = ui.set_prop(u, "step", 0.1);
    let changes = log(&mut ui, u, "on_change");
    for _ in 0..3 {
        key(&mut ui, f, Key::Up);
    }
    println!("UpDown 0 + 3×0,1 = {} ({:?})", num(&ui, u, "value"), changes.borrow());
    assert_eq!(num(&ui, u, "value"), 0.3);
}

#[test]
fn otp_ctrl_v_pastes_the_code() {
    let (mut ui, f) = setup();
    let o = otp(&mut ui, f);
    let done = log(&mut ui, o, "on_complete");
    clipboard::set_text(&mut ui, "123 456");
    ctrl(&mut ui, f, 'v');
    println!("OTP Ctrl+V: {:?} completo {:?}", text_of(&ui, o), done.borrow());
    assert_eq!(text_of(&ui, o), "123456");
    assert_eq!(done.borrow().len(), 1);
}

#[test]
fn otp_text_by_code_is_validated() {
    let (mut ui, f) = setup();
    let o = otp(&mut ui, f);
    let _ = ui.set_prop(o, "text", "12ab5678901");
    println!("OTP por código: {:?}", text_of(&ui, o));
    assert!(text_of(&ui, o).chars().count() <= 6 && text_of(&ui, o).chars().all(|c| c.is_ascii_digit()));
}

#[test]
fn otp_length_shrink_and_on_complete() {
    let (mut ui, f) = setup();
    let o = otp(&mut ui, f);
    type_text(&mut ui, f, "12345");
    let done = log(&mut ui, o, "on_complete");
    let _ = ui.set_prop(o, "length", 4u32);
    println!("OTP 12345 e length 4: {:?}, on_complete {:?}", text_of(&ui, o), done.borrow());
    assert!(text_of(&ui, o).chars().count() <= 4);
}

#[test]
fn hotkey_and_popup_edit_placeholders_in_english() {
    let english = English::set();
    let (mut ui, f) = setup();
    let h = ui.create("HotkeyEdit", Some(f)).unwrap();
    place(&mut ui, h, 10.0, 60.0, 200.0, 32.0);
    let p = ui.create("PopupEdit", Some(f)).unwrap();
    place(&mut ui, p, 10.0, 10.0, 200.0, 32.0);
    let _ = ui.set_prop(p, "text", "");
    let texts = paint(&mut ui, f).texts;
    drop(english);
    println!("em inglês: {texts:?}");
    assert!(!texts.iter().any(|t| t == "Vazio" || t == "Pressione as teclas"), "{texts:?}");
}

#[test]
fn combo_search_tab_picks_marked() {
    let (mut ui, f) = setup();
    let c = combo_at(&mut ui, f, &names(30), 10.0, 10.0, 150.0);
    let e = ui.add(Edit::new(""), f);
    place(&mut ui, e, 10.0, 500.0, 100.0, 30.0);
    ui.layout();
    ui.set_focus(c);
    type_text(&mut ui, f, "017");
    key(&mut ui, f, Key::Tab);
    println!("pesquisa '017' + Tab: item_index {} foco no Edit {}", num(&ui, c, "item_index"), ui.focused(f) == Some(e));
    assert!(!ui.get::<ComboBox>(c).unwrap().is_open());
    assert_eq!(num(&ui, c, "item_index"), 17.0, "o Tab aceita a marcada (como no Windows)");
}

#[test]
fn combo_list_near_the_right_edge_fits_and_long_items_are_readable() {
    let (mut ui, f) = setup_size(400.0, 400.0);
    let items: Vec<String> = vec!["Curto".into(), "Uma opção bem comprida que não cabe na largura do campo".into()];
    let c = combo_at(&mut ui, f, &items, 320.0, 10.0, 70.0);
    key(&mut ui, f, Key::F(4));
    let r = popup_rect(&mut ui, c).expect("abriu");
    println!("combo de 70 na direita: lista {r:?}");
    assert!(inside(form_rect(&ui, f), r), "{r:?}");
    assert!(r.width > 70.0, "a lista alarga para mostrar a opção comprida (como no Windows/macOS): {r:?}");
}

#[test]
fn animated_text_respects_reduced_motion() {
    let (mut ui, f) = setup();
    ui.set_motion_preference(aylis_core::system_state::MotionPreference::Reduced);
    let a = ui.add(AnimatedText::new("Olá mundo", r#"[{"effect": "typewriter", "speed": 30}]"#), f);
    place(&mut ui, a, 10.0, 10.0, 300.0, 40.0);
    let texts = paint(&mut ui, f).texts.concat();
    println!("com movimento reduzido, a primeira pintura mostra {texts:?}");
    assert!(texts.contains('m'), "com movimento reduzido, o texto aparece inteiro");
}

// ---------------------------------------------------------------------------
// HotkeyEdit
// ---------------------------------------------------------------------------

/// Ctrl+Shift+1 (o teclado manda o `!` com a tecla física `Digit1`) vira "Ctrl+Shift+1", e o
/// "Ctrl++" pinta as tampinhas `Ctrl` e `+`, sem nenhuma vazia.
#[test]
fn hotkey_edit_uses_the_physical_key_and_paints_the_plus_key() {
    let (mut ui, f) = setup();
    let h = ui.create("HotkeyEdit", Some(f)).unwrap();
    place(&mut ui, h, 10.0, 10.0, 240.0, 32.0);
    ui.layout();
    ui.set_focus(h);
    let shifted = KeyEvent { key: Key::Char('!'), code: KeyCode::Digit(1), modifiers: Modifiers { shift: true, ctrl: true, ..Default::default() }, ..Default::default() };
    ui.key_down(f, shifted);
    ui.key_up(f, shifted);
    assert_eq!(text_of_hotkey(&ui, h), "Ctrl+Shift+1");
    // O `+` do teclado numérico é outra tecla no atalho global: o nome dele.
    let numpad = KeyEvent { key: Key::Char('+'), code: KeyCode::NumpadAdd, modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() };
    ui.key_down(f, numpad);
    ui.key_up(f, numpad);
    assert_eq!(text_of_hotkey(&ui, h), "Ctrl+NumAdd");
    // O `+` de um layout que o tem numa tecla própria.
    let plus = KeyEvent { key: Key::Char('+'), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() };
    ui.key_down(f, plus);
    ui.key_up(f, plus);
    assert_eq!(text_of_hotkey(&ui, h), "Ctrl++");
    let texts = paint(&mut ui, f).texts;
    assert!(!texts.iter().any(|t| t.is_empty()), "nenhuma tampinha vazia: {texts:?}");
    assert_eq!(texts.iter().filter(|t| *t == "+").count(), 2, "o separador e a tecla: {texts:?}");
}

/// Esc e Enter sem modificador passam adiante (o Cancelar fecha); com `allow_plain`
/// desligado, a letra sozinha também passa.
#[test]
fn hotkey_edit_escape_reaches_the_cancel_button_and_allow_plain() {
    let (mut ui, f) = setup();
    let h = ui.create("HotkeyEdit", Some(f)).unwrap();
    place(&mut ui, h, 10.0, 10.0, 240.0, 32.0);
    let b = ui.add(Button::new("Cancelar"), f);
    place(&mut ui, b, 10.0, 100.0, 80.0, 30.0);
    let _ = ui.set_prop(b, "cancel_button", true);
    let clicks = log(&mut ui, b, "on_click");
    ui.layout();
    ui.set_focus(h);
    key(&mut ui, f, Key::Escape);
    assert_eq!(text_of_hotkey(&ui, h), "", "o Esc não vira atalho");
    assert_eq!(clicks.borrow().len(), 1, "o Esc chega ao Cancelar");
    key(&mut ui, f, Key::Char('a'));
    assert_eq!(text_of_hotkey(&ui, h), "A", "por padrão, a tecla sozinha vale (o atalho de jogo)");
    let _ = ui.set_prop(h, "hotkey", "");
    let _ = ui.set_prop(h, "allow_plain", false);
    key(&mut ui, f, Key::Char('a'));
    assert_eq!(text_of_hotkey(&ui, h), "", "sem `allow_plain`, só combinação");
    key(&mut ui, f, Key::F(5));
    assert_eq!(text_of_hotkey(&ui, h), "F5", "as teclas F valem sozinhas");
}

// ---------------------------------------------------------------------------
// ChatView
// ---------------------------------------------------------------------------

/// As mensagens entram, mudam e saem pelo nome (o form, o protocolo, as outras linguagens).
#[test]
fn chat_view_messages_by_name() {
    let (mut ui, f) = setup();
    let c = ui.create("ChatView", Some(f)).unwrap();
    place(&mut ui, c, 0.0, 0.0, 420.0, 480.0);
    let list = r#"[{"id": "1", "author": "Ana", "text": "Oi!", "time": "09:12"}, {"id": "2", "author": "Eu", "text": "Olá", "mine": true, "status": "sent", "reply_author": "Ana", "reply_text": "Oi!"}]"#;
    ui.invoke(c, "add_messages", &[PropValue::from(list)]).unwrap();
    ui.invoke(c, "add_messages", &[PropValue::from(r#"{"id": "3", "text": "Hoje", "system": true}"#)]).unwrap();
    assert_eq!(ui.invoke(c, "count", &[]).unwrap(), PropValue::Int(3));
    assert_eq!(ui.invoke(c, "set_status", &[PropValue::from("2"), PropValue::Enum("read".into())]).unwrap(), PropValue::Bool(true));
    assert_eq!(ui.invoke(c, "set_status", &[PropValue::from("9"), PropValue::Enum("read".into())]).unwrap(), PropValue::Bool(false));
    let chat = ui.get::<ChatView>(c).unwrap();
    assert_eq!(chat.messages()[1].status, MessageStatus::Read);
    assert_eq!(chat.messages()[1].reply, Some(("Ana".into(), "Oi!".into())));
    assert!(chat.messages()[2].system);
    let texts = paint(&mut ui, f).texts;
    assert!(texts.iter().any(|t| t == "Oi!") && texts.iter().any(|t| t == "Hoje"), "{texts:?}");
    let Ok(PropValue::String(json)) = ui.invoke(c, "messages", &[]) else { panic!("messages") };
    assert!(json.contains(r#""status":"read""#) && json.contains(r#""reply_text":"Oi!""#), "{json}");
    ui.invoke(c, "remove_message", &[PropValue::from("1")]).unwrap();
    assert_eq!(ui.invoke(c, "count", &[]).unwrap(), PropValue::Int(2));
    ui.invoke(c, "clear", &[]).unwrap();
    assert_eq!(ui.invoke(c, "count", &[]).unwrap(), PropValue::Int(0));
    assert!(ui.invoke(c, "add_messages", &[PropValue::from("não é JSON")]).is_err());
}

/// Uma mensagem nova numa conversa longa só dispõe ela mesma: as medidas da pintura seguinte
/// não crescem com as milhares de antes.
#[test]
fn chat_view_new_message_lays_out_only_itself() {
    let (mut ui, f) = setup();
    let c = ui.add(ChatView::default(), f);
    place(&mut ui, c, 0.0, 0.0, 420.0, 480.0);
    {
        let chat = ui.get_mut::<ChatView>(c).unwrap();
        for i in 0..2000 {
            let m = ChatMessage::new(i.to_string(), if i % 3 == 0 { "Ana" } else { "Eu" }, format!("Mensagem número {i} com um texto razoável para quebrar a linha")).at("10:00");
            chat.add_message(if i % 3 == 0 { m } else { m.mine() });
        }
    }
    let first = paint(&mut ui, f).measured;
    ui.get_mut::<ChatView>(c).unwrap().add_message(ChatMessage::new("x", "Ana", "nova").at("10:01"));
    ui.request_repaint();
    let probe = paint(&mut ui, f);
    assert!(probe.texts.iter().any(|t| t == "nova"), "a nova aparece no fim");
    assert!(probe.measured < 200, "a mensagem nova mediu {} textos (a primeira pintura, {first})", probe.measured);
}

// ---------------------------------------------------------------------------
// AnimatedText
// ---------------------------------------------------------------------------

/// O `seek` e o `duration` são em milissegundos, como os efeitos (o parâmetro diz `ms`).
#[test]
fn animated_text_seek_and_duration_are_in_milliseconds() {
    let (mut ui, f) = setup();
    let a = ui.add(AnimatedText::new("Olá mundo", r#"[{"effect": "typewriter", "speed": 30}]"#), f);
    place(&mut ui, a, 10.0, 10.0, 300.0, 40.0);
    let _ = paint(&mut ui, f);
    let seek = ui.component(a).unwrap().methods().iter().find(|m| m.name == "seek").map(|m| m.params.to_vec()).unwrap();
    assert_eq!(seek, vec!["ms"]);
    let total = ui.invoke(a, "duration", &[]).unwrap().to_f64().unwrap();
    assert!(total > 100.0, "a máquina de escrever de 9 letras dura mais que 100 ms: {total}");
    let _ = ui.invoke(a, "seek", &[PropValue::Float(total)]);
    let all = paint(&mut ui, f).texts.concat();
    assert!(all.contains('m') && all.contains('O'), "no fim, o texto inteiro: {all:?}");
}

// ---------------------------------------------------------------------------
// ComboBox
// ---------------------------------------------------------------------------

/// A roda de lado (touchpad, roda inclinável) não desce a lista aberta.
#[test]
fn combo_list_ignores_the_horizontal_wheel() {
    let (mut ui, f) = setup();
    let c = combo_at(&mut ui, f, &names(50), 10.0, 10.0, 150.0);
    let _ = ui.set_prop(c, "search", PropValue::Enum("off".into()));
    key(&mut ui, f, Key::F(4));
    let r = popup_rect(&mut ui, c).unwrap();
    let first = |ui: &mut Ui| paint(ui, f).texts.into_iter().filter(|s| s.starts_with("Opção")).nth(1);
    let before = first(&mut ui);
    ui.wheel(f, WheelEvent { position: r.center(), delta: PointF::new(300.0, 0.0), lines: true, ..Default::default() });
    assert_eq!(first(&mut ui), before);
    ui.wheel(f, WheelEvent { position: r.center(), delta: PointF::new(0.0, -100.0), lines: true, ..Default::default() });
    assert_ne!(first(&mut ui), before, "a roda de pé continua descendo a lista");
}
