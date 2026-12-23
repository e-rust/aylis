//! A dica sobre a palavra no `Memo` e no `CodeEditor` (`on_hover_word`, `show_tip`, `word_at`) e a
//! dica com o nome do emoji no `EmojiPicker` (`emoji_hints`), pedidas por apps em 22/12.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

struct Blank;

impl Canvas for Blank {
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
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup(class: &str) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("x", 600.0, 500.0));
    ui.show(form).unwrap();
    let id = ui.create(class, Some(form)).unwrap();
    ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 400.0, 400.0);
    ui.set_hint_delay(Some(0.5));
    (ui, form, id)
}

fn paint(ui: &mut Ui, form: ComponentId) {
    ui.layout();
    ui.paint(form, &mut Blank);
}

fn move_to(ui: &mut Ui, form: ComponentId, at: PointF) {
    ui.pointer_move(form, PointerEvent { position: at, ..Default::default() });
    ui.process_events();
}

/// O meio do caractere `index` do editor.
fn char_center(ui: &mut Ui, id: ComponentId, index: i64) -> PointF {
    let left = ui.invoke(id, "text_rects", &[PropValue::Int(index), PropValue::Int(index + 1)]).unwrap();
    let list: Vec<TextRect> = serde_json::from_str(left.to_str().unwrap()).unwrap();
    let r = &list[0];
    PointF::new((r.left + r.width / 2.0) as f32, (r.top + r.height / 2.0) as f32)
}

#[test]
fn the_word_under_a_still_mouse_is_reported_once_after_the_hint_delay() {
    for class in ["CodeEditor", "Memo"] {
        let (mut ui, form, id) = setup(class);
        ui.set_prop(id, "text", "UPDATE T1GI x").unwrap();
        let seen = Rc::new(RefCell::new(Vec::<(String, i64)>::new()));
        let s = seen.clone();
        ui.on(id, "on_hover_word", move |_, _, args| {
            let h = HoverWord::from_args(args).unwrap();
            s.borrow_mut().push((h.word, h.index));
        });
        paint(&mut ui, form);
        let word = char_center(&mut ui, id, 8);
        move_to(&mut ui, form, word);
        ui.advance(0.4);
        assert!(seen.borrow().is_empty(), "{class}: antes do atraso");
        // Andando dentro da palavra, a espera recomeça.
        move_to(&mut ui, form, PointF::new(word.x + 6.0, word.y));
        ui.advance(0.4);
        assert!(seen.borrow().is_empty(), "{class}: o mouse andou");
        ui.advance(0.2);
        assert_eq!(seen.borrow().len(), 1, "{class}");
        assert_eq!(seen.borrow()[0].0, "T1GI", "{class}");
        assert!((7..=11).contains(&seen.borrow()[0].1), "{class}");
        // Uma vez por palavra.
        move_to(&mut ui, form, word);
        ui.advance(1.0);
        assert_eq!(seen.borrow().len(), 1, "{class}: de novo na mesma palavra");
        // Saiu antes do atraso: nada; e o vazio depois do fim da linha não é a última palavra.
        let first = char_center(&mut ui, id, 2);
        move_to(&mut ui, form, first);
        ui.advance(0.2);
        move_to(&mut ui, form, PointF::new(390.0, word.y));
        ui.advance(1.0);
        assert_eq!(seen.borrow().len(), 1, "{class}: {:?}", seen.borrow());
        // Clicar cancela.
        move_to(&mut ui, form, first);
        ui.pointer_down(form, PointerEvent { position: first, button: PointerButton::Primary, click_count: 1, ..Default::default() });
        ui.advance(1.0);
        assert_eq!(seen.borrow().len(), 1, "{class}: o clique cancela");
    }
}

#[test]
fn the_tip_and_the_word_limits_work_by_name() {
    let (mut ui, form, id) = setup("CodeEditor");
    ui.set_prop(id, "text", "UPDATE T1GI").unwrap();
    paint(&mut ui, form);
    let at = char_center(&mut ui, id, 8);
    move_to(&mut ui, form, at);
    ui.invoke(id, "show_tip", &["Tabela de itens".into(), PropValue::Int(8)]).unwrap();
    assert_eq!(ui.get::<Memo>(id).unwrap().tip(), Some("Tabela de itens"));
    // Em outra palavra, a dica da anterior fecha.
    let other = char_center(&mut ui, id, 2);
    move_to(&mut ui, form, other);
    assert_eq!(ui.get::<Memo>(id).unwrap().tip(), None);
    ui.invoke(id, "show_tip", &["x".into(), PropValue::Int(2)]).unwrap();
    ui.invoke(id, "hide_tip", &[]).unwrap();
    assert_eq!(ui.get::<Memo>(id).unwrap().tip(), None);
    let word = |ui: &mut Ui, i: i64| ui.invoke(id, "word_at", &[PropValue::Int(i)]).unwrap().to_str().unwrap().to_string();
    assert_eq!(word(&mut ui, 9), r#"{"start":7,"end":11}"#);
    assert_eq!(word(&mut ui, 500), "null");
    assert_eq!(word(&mut ui, -1), "null");
}

/// Onde estão os dois primeiros emojis à vista e o nome de cada um.
fn two_emojis(ui: &Ui, id: ComponentId) -> [(PointF, String); 2] {
    let picker = ui.get::<EmojiPicker>(id).unwrap();
    let items = AccessibleItems::access_items(picker, ui, id);
    let mut cells = items.iter().filter(|i| i.role == automation::ItemRole::Button).map(|i| {
        let r = i.rect.unwrap();
        (PointF::new(r.x + r.width / 2.0, r.y + r.height / 2.0), i.name.clone())
    });
    [cells.next().unwrap(), cells.next().unwrap()]
}

#[test]
fn the_emoji_under_the_mouse_shows_its_name_only_when_asked() {
    let (mut ui, form, id) = setup("EmojiPicker");
    paint(&mut ui, form);
    let [(a, name_a), (b, name_b)] = two_emojis(&ui, id);
    move_to(&mut ui, form, a);
    ui.advance(1.0);
    assert!(ui.visible_hint(form).is_none(), "desligada por padrão");

    ui.set_prop(id, "hint", "Escolha um emoji").unwrap();
    ui.set_prop(id, "emoji_hints", true).unwrap();
    move_to(&mut ui, form, a);
    ui.advance(1.0);
    assert_eq!(ui.visible_hint(form).unwrap().0, name_a);
    // Outro emoji: a de antes fecha, e a nova espera o atraso e abre no lugar novo, sem mais
    // nenhum movimento do mouse.
    move_to(&mut ui, form, b);
    assert!(ui.visible_hint(form).is_none());
    ui.advance(1.0);
    let (text, at) = ui.visible_hint(form).unwrap();
    assert_eq!((text, at), (name_b.clone(), b));
    // Fora dos emojis, a dica do controle.
    move_to(&mut ui, form, PointF::new(5.0, 45.0));
    ui.advance(1.0);
    assert_eq!(ui.get_prop(id, "hint").unwrap(), PropValue::from("Escolha um emoji"));

    // O app troca o texto de um e recusa o outro.
    let refused = name_b.clone();
    ui.on(id, "on_emoji_hint", move |ui, _, args| {
        let h = EmojiHint::from_args(args).unwrap();
        if h.name == refused { ui.refuse("") } else { ui.reply("hint", format!("{} {}", h.emoji, h.name)) }
    });
    move_to(&mut ui, form, a);
    ui.advance(1.0);
    assert!(ui.visible_hint(form).unwrap().0.ends_with(&format!(" {name_a}")));
    move_to(&mut ui, form, b);
    ui.advance(1.0);
    assert!(ui.visible_hint(form).is_none(), "recusada");
}

#[test]
fn the_name_of_an_emoji_ignores_the_variation_selector() {
    let heart = emoji_name("❤️").expect("o coração");
    assert_eq!(emoji_name("❤"), Some(heart));
    assert_eq!(emoji_name("abc"), None);
}
