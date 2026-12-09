//! O toque que dá o foco a um `Edit` com `auto_select` (08/12): o texto todo fica selecionado
//! com as alças da seleção (as do toque longo), sem o menu de texto; o toque seguinte põe o
//! cursor e a gota, como antes. Com o mouse, nada de alças.

use aylis_controls::*;
use aylis_core::*;

/// Um canvas que só guarda as bolinhas pintadas (as alças), no form.
#[derive(Default)]
struct Ellipses {
    found: Vec<(RectF, Color)>,
    at: PointF,
    saved: Vec<PointF>,
}

impl Canvas for Ellipses {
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
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, rect: RectF, brush: &Brush) {
        if let Brush::Solid(c) = brush {
            self.found.push((rect.offset(self.at.x, self.at.y), *c));
        }
    }
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

/// As alças pintadas agora (as bolinhas na cor `primary`).
fn handles(ui: &mut Ui, f: ComponentId) -> Vec<RectF> {
    ui.layout();
    let mut canvas = Ellipses::default();
    ui.paint(f, &mut canvas);
    let primary = ui.theme().color("primary");
    canvas.found.into_iter().filter(|(_, c)| *c == primary).map(|(r, _)| r).collect()
}

fn touch(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), kind: PointerKind::Touch, click_count: 1, ..Default::default() }
}

fn mouse(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, click_count: 1, ..Default::default() }
}

/// O x (no form) do começo do caractere `n` do Edit (a fonte de 14 da medida falsa: 7,7 por
/// caractere, depois da borda e do recuo do campo).
fn x_of(n: usize) -> f32 {
    10.0 + 8.0 + n as f32 * 7.7
}

/// Um form com o `Edit` em (10, 10), sem foco.
fn setup() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 500.0, 400.0));
    ui.show(f).unwrap();
    let e = ui.add(Edit::new("olá mundo bonito"), f);
    ui.control_mut(e).unwrap().set_rect(10.0, 10.0, 300.0, 32.0);
    handles(&mut ui, f);
    (ui, f, e)
}

#[test]
fn the_tap_that_focuses_and_selects_all_shows_the_selection_handles() {
    let (mut ui, f, e) = setup();
    assert_ne!(ui.focused(f), Some(e));
    ui.set_time(1.0);
    ui.pointer_down(f, touch(x_of(6), 26.0));
    ui.pointer_up(f, touch(x_of(6), 26.0));
    assert_eq!(ui.focused(f), Some(e), "o toque deu o foco (e o menu de texto não abriu)");
    assert_eq!(ui.get::<Edit>(e).unwrap().selection(), (0, 16), "o `auto_select` selecionou tudo");
    let found = handles(&mut ui, f);
    assert_eq!(found.len(), 2, "as duas alças da seleção: {found:?}");
    assert!(found[0].center().x < found[1].center().x);
    assert!((found[0].center().x - x_of(0)).abs() < 1.0 && (found[1].center().x - x_of(16)).abs() < 1.0, "nas pontas: {found:?}");

    // O segundo toque põe o cursor e a gota (uma alça só).
    ui.set_time(3.0);
    ui.pointer_down(f, touch(x_of(6), 26.0));
    ui.pointer_up(f, touch(x_of(6), 26.0));
    let (a, b) = ui.get::<Edit>(e).unwrap().selection();
    assert_eq!(a, b, "o toque só põe o cursor");
    let found = handles(&mut ui, f);
    assert_eq!(found.len(), 1, "a gota do cursor: {found:?}");
    assert!((found[0].center().x - x_of(a)).abs() < 1.0);
}

#[test]
fn the_mouse_click_that_focuses_shows_no_handles() {
    let (mut ui, f, e) = setup();
    ui.pointer_down(f, mouse(x_of(6), 26.0));
    ui.pointer_up(f, mouse(x_of(6), 26.0));
    assert_eq!(ui.focused(f), Some(e));
    assert!(handles(&mut ui, f).is_empty());
}

/// Sem `auto_select`, o toque que dá o foco só põe o cursor (e a gota, como no toque comum).
#[test]
fn without_auto_select_the_tap_just_places_the_caret() {
    let (mut ui, f, e) = setup();
    ui.set_prop(e, "auto_select", false).unwrap();
    ui.set_time(1.0);
    ui.pointer_down(f, touch(x_of(6), 26.0));
    ui.pointer_up(f, touch(x_of(6), 26.0));
    let (a, b) = ui.get::<Edit>(e).unwrap().selection();
    assert_eq!(a, b);
    assert_eq!(handles(&mut ui, f).len(), 1, "a gota do cursor");
}
