//! A alça única do cursor no `Edit` e no `Memo` (como no Android e no iOS): depois de um
//! toque no texto, sem seleção, uma gota aparece embaixo do cursor; arrastá-la move o cursor
//! sem selecionar, e ela some sozinha depois de alguns segundos ou com a tecla.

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

/// Um form com o campo em (10, 10) no tamanho dado, com o foco.
fn setup(field: impl Component, height: f32) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 500.0, 400.0));
    ui.show(f).unwrap();
    let e = ui.add(field, f);
    ui.control_mut(e).unwrap().set_rect(10.0, 10.0, 300.0, height);
    ui.set_focus(e);
    handles(&mut ui, f);
    (ui, f, e)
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

fn tap(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    ui.pointer_down(f, touch(x, y));
    ui.pointer_up(f, touch(x, y));
}

/// O x (no form) do começo do caractere `n` do Edit (a fonte de 14 da medida falsa: 7,7 por
/// caractere, depois da borda e do recuo do campo).
fn x_of(n: usize) -> f32 {
    10.0 + 8.0 + n as f32 * 7.7
}

#[test]
fn a_tap_shows_the_caret_handle_and_dragging_it_moves_the_caret_without_selecting() {
    let (mut ui, f, e) = setup(Edit::new("olá mundo bonito"), 32.0);
    // O foco com `auto_select` selecionou tudo: sem alça do cursor.
    assert!(handles(&mut ui, f).is_empty());
    ui.set_time(1.0);
    tap(&mut ui, f, x_of(6), 26.0);
    let (a, b) = ui.get::<Edit>(e).unwrap().selection();
    assert_eq!(a, b, "o toque só põe o cursor");
    let found = handles(&mut ui, f);
    assert_eq!(found.len(), 1, "uma alça só: a do cursor");
    assert!((found[0].center().x - x_of(a)).abs() < 1.0, "embaixo do cursor: {found:?}");
    assert!(found[0].y >= 26.0, "embaixo do texto");

    // Arrastar a gota leva o cursor, sem selecionar.
    let grab = found[0].center();
    ui.set_time(2.0);
    ui.pointer_down(f, touch(grab.x, grab.y));
    ui.pointer_move(f, touch(grab.x + 20.0, grab.y));
    ui.pointer_move(f, touch(x_of(12), grab.y));
    ui.pointer_up(f, touch(x_of(12), grab.y));
    assert_eq!(ui.get::<Edit>(e).unwrap().selection(), (12, 12));
    let found = handles(&mut ui, f);
    assert_eq!(found.len(), 1, "a alça continua depois do arrasto");
    assert!((found[0].center().x - x_of(12)).abs() < 1.0, "{found:?}");

    // Parada, some sozinha.
    ui.set_time(2.0 + 4.5);
    assert!(handles(&mut ui, f).is_empty(), "some depois de alguns segundos");

    // A tecla também a tira.
    tap(&mut ui, f, x_of(3), 26.0);
    assert_eq!(handles(&mut ui, f).len(), 1);
    ui.text_input(f, "x");
    assert!(handles(&mut ui, f).is_empty(), "digitar tira a alça");

    // O mouse não tem alça.
    ui.pointer_down(f, mouse(x_of(2), 26.0));
    ui.pointer_up(f, mouse(x_of(2), 26.0));
    assert!(handles(&mut ui, f).is_empty());
}

#[test]
fn the_memo_has_the_caret_handle_too() {
    let (mut ui, f, m) = setup(Memo::new("primeira linha\nsegunda linha"), 120.0);
    let y = 10.0 + 8.0 + 10.0;
    ui.set_time(1.0);
    tap(&mut ui, f, x_of(3), y);
    let (a, b) = ui.get::<Memo>(m).unwrap().selection();
    assert_eq!(a, b);
    let found = handles(&mut ui, f);
    assert_eq!(found.len(), 1, "a alça do cursor no Memo");

    // Arrastar para a direita na mesma linha: o cursor anda, sem seleção.
    let grab = found[0].center();
    ui.set_time(2.0);
    ui.pointer_down(f, touch(grab.x, grab.y));
    ui.pointer_move(f, touch(grab.x + 20.0, grab.y));
    ui.pointer_move(f, touch(grab.x + 50.0, grab.y));
    ui.pointer_up(f, touch(grab.x + 50.0, grab.y));
    let (c, d) = ui.get::<Memo>(m).unwrap().selection();
    assert_eq!(c, d, "sem seleção");
    assert!(c > a, "o cursor andou: {a} → {c}");
    assert!(c <= "primeira linha".chars().count(), "na mesma linha");

    ui.set_time(2.0 + 4.5);
    assert!(handles(&mut ui, f).is_empty(), "some sozinha");

    // No somente leitura não há alça.
    ui.set_prop(m, "read_only", true).unwrap();
    ui.set_time(10.0);
    tap(&mut ui, f, x_of(3), y);
    assert!(handles(&mut ui, f).is_empty());
}
