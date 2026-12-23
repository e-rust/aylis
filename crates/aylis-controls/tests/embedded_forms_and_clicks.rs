//! O form dentro de outro que não mexe na janela do de fora, o clique que dá o foco sem rolar a
//! lista, o clique na lista de sugestões do `Memo` fora do pai que recorta e o título do
//! `GroupBox` com a fonte pedida (relatados por apps em 22/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Guarda os textos desenhados com a fonte.
#[derive(Default)]
struct Record {
    fonts: Vec<(String, FontSpec)>,
}

impl Canvas for Record {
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
    fn draw_text(&mut self, text: &str, _: RectF, style: &TextStyle) {
        self.fonts.push((text.to_string(), style.font.clone()));
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("frmPrincipal", 600.0, 400.0));
    ui.show(form).unwrap();
    ui.layout();
    (ui, form)
}

fn paint(ui: &mut Ui, form: ComponentId) -> Record {
    ui.layout();
    let mut canvas = Record::default();
    ui.paint(form, &mut canvas);
    canvas
}

fn press(at: PointF) -> PointerEvent {
    PointerEvent { position: at, button: PointerButton::Primary, click_count: 1, ..Default::default() }
}

#[test]
fn a_form_inside_another_does_not_move_the_outer_window() {
    let (mut ui, form) = setup();
    ui.set_prop(form, "window_state", PropValue::Enum("full_screen".into())).unwrap();
    let row = ui.add_root(Form::new("Linha", 400.0, 60.0));
    ui.take_window_commands();

    // O que a `VirtualList` faz com o `item_form`.
    let copy = ui.clone_component(row, Some(form)).unwrap();
    ui.set_prop(copy, "window_state", PropValue::Enum("maximized".into())).unwrap();
    ui.set_prop(copy, "height", 80.0).unwrap();
    ui.set_prop(copy, "topmost", true).unwrap();
    let asked: Vec<_> = ui.take_window_commands().into_iter().filter(|(f, _)| *f == form).collect();
    assert!(asked.is_empty(), "a cópia pediu à janela de fora: {asked:?}");

    // O próprio form continua mandando na janela dele.
    ui.set_prop(form, "window_state", PropValue::Enum("normal".into())).unwrap();
    assert!(ui.take_window_commands().iter().any(|(f, c)| *f == form && *c == WindowCommand::SetFullscreen(false)));
}

/// Uma `ScrollBox` de 100 de altura rolada 60, com um campo cortado em cima (de 0 a 90).
fn scrolled_box(ui: &mut Ui, form: ComponentId) -> (ComponentId, ComponentId) {
    let scroll = ui.add(ScrollBox::default(), form);
    ui.control_mut(scroll).unwrap().set_rect(0.0, 0.0, 300.0, 100.0);
    let memo = ui.add(Memo::new("texto"), scroll);
    ui.control_mut(memo).unwrap().set_rect(0.0, 0.0, 200.0, 90.0);
    let filler = ui.add(Panel::new(200.0, 400.0), scroll);
    ui.control_mut(filler).unwrap().set_rect(0.0, 100.0, 200.0, 400.0);
    ui.layout();
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::new(0.0, 60.0));
    ui.layout();
    (scroll, memo)
}

#[test]
fn the_focus_from_a_click_does_not_scroll_and_the_one_from_code_does() {
    for touch in [false, true] {
        let (mut ui, form) = setup();
        let (scroll, memo) = scrolled_box(&mut ui, form);
        let offset = |ui: &Ui| ui.control(scroll).unwrap().scroll_offset().y;
        assert_eq!(offset(&ui), 60.0);
        let kind = if touch { PointerKind::Touch } else { PointerKind::Mouse };
        let at = PointerEvent { kind, ..press(PointF::new(50.0, 15.0)) };
        ui.pointer_down(form, at);
        assert_eq!(offset(&ui), 60.0, "apertar não rola (toque: {touch})");
        ui.pointer_up(form, at);
        assert_eq!(ui.focused(form), Some(memo));
        assert_eq!(offset(&ui), 60.0, "nem soltar (toque: {touch})");
    }
    let (mut ui, form) = setup();
    let (scroll, memo) = scrolled_box(&mut ui, form);
    ui.set_focus(memo);
    ui.layout();
    assert!(ui.control(scroll).unwrap().scroll_offset().y < 60.0, "o foco pelo código traz à vista");
}

#[test]
fn a_click_on_the_suggestions_outside_a_clipping_parent_picks_the_item() {
    let (mut ui, form) = setup();
    let scroll = ui.add(ScrollBox::default(), form);
    ui.control_mut(scroll).unwrap().set_rect(20.0, 20.0, 300.0, 40.0);
    // Atrás da lista: o clique ia para ele.
    let behind = ui.add(Button::new("atrás"), form);
    ui.control_mut(behind).unwrap().set_rect(0.0, 60.0, 600.0, 300.0);
    let clicks = Rc::new(RefCell::new(0));
    let c = clicks.clone();
    ui.on(behind, "on_click", move |_, _, _| *c.borrow_mut() += 1);
    let memo = ui.add(Memo::new(""), scroll);
    ui.control_mut(memo).unwrap().set_rect(0.0, 0.0, 280.0, 34.0);
    ui.set_prop(memo, "suggest_triggers", "@").unwrap();
    let picked = Rc::new(RefCell::new(None::<SuggestionPick>));
    let p = picked.clone();
    ui.on(memo, "on_suggestion_pick", move |_, _, args| *p.borrow_mut() = SuggestionPick::from_args(args));
    ui.layout();
    ui.set_focus(memo);
    ui.text_input(form, "@");
    ui.process_events();
    let items = r#"[{"label":"ana"},{"label":"bruno"}]"#;
    ui.invoke(memo, "show_suggestions", &[PropValue::from(items), PropValue::Int(-1)]).unwrap();
    paint(&mut ui, form);

    // O segundo item, onde quer que a lista esteja abaixo da caixa.
    let at = (60..200).map(|y| PointF::new(60.0, y as f32)).filter(|p| ui.hit_test(form, *p) == Some(memo)).collect::<Vec<_>>();
    assert!(!at.is_empty(), "a lista fora da caixa não recebe o mouse");
    let last = at[at.len() - 12];
    ui.pointer_down(form, press(last));
    ui.pointer_up(form, press(last));
    ui.process_events();
    assert_eq!(picked.borrow().as_ref().map(|p| p.text.clone()).as_deref(), Some("bruno"));
    assert_eq!(*clicks.borrow(), 0, "o clique não passa para o de trás");
    // Fechada a lista, o de trás volta a receber.
    paint(&mut ui, form);
    assert_eq!(ui.hit_test(form, last), Some(behind));
}

#[test]
fn the_group_box_title_follows_the_font_of_the_control() {
    let title = |props: &[(&str, PropValue)]| {
        let (mut ui, form) = setup();
        let group = ui.add(GroupBox::new("Dados"), form);
        for (name, value) in props {
            ui.set_prop(group, name, value.clone()).unwrap();
        }
        let shown = paint(&mut ui, form);
        shown.fonts.iter().find(|(t, _)| t == "Dados").expect("o título").1.clone()
    };
    let weight = |w: &str| ("font_weight", PropValue::Enum(w.into()));
    assert_eq!(title(&[]).weight, FontWeight::Bold, "sem peso escolhido, como sempre");
    assert_eq!(title(&[weight("normal")]).weight, FontWeight::Normal);
    assert_eq!(title(&[weight("semibold")]).weight, FontWeight::SemiBold);
    let default = title(&[]).size;
    assert_eq!(title(&[("font_size", PropValue::Float(20.0))]).size, 20.0, "o tamanho pedido");
    assert!(default < 20.0);
}
