//! A linha enorme no `Memo` (26/11): o primeiro quadro mede só a parte à vista (a largura do
//! resto é estimada pela fonte), e o clique nela acha o caractere pelos blocos, sem medir a
//! linha inteira.

use aylis_controls::*;
use aylis_core::*;

/// Um canvas que conta os caracteres medidos (a medida falsa é a do `Ui` sem o serviço de
/// texto: 0,55 da fonte por caractere) e guarda o texto desenhado.
#[derive(Default)]
struct Counting {
    measured: usize,
    drawn: usize,
}

impl Canvas for Counting {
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
        self.drawn += text.chars().count();
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        let n = text.chars().count();
        self.measured += n;
        SizeF::new(n as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup(text: &str) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("Teste", 600.0, 400.0));
    ui.show(form).unwrap();
    let m = ui.add(Memo::new(text), form);
    ui.control_mut(m).unwrap().set_rect(0.0, 0.0, 600.0, 300.0);
    ui.layout();
    ui.set_focus(m);
    (ui, form, m)
}

fn paint(ui: &mut Ui, form: ComponentId) -> Counting {
    ui.layout();
    let mut canvas = Counting::default();
    ui.paint(form, &mut canvas);
    canvas
}

#[test]
fn the_first_frame_of_a_huge_line_measures_only_what_shows() {
    let line = "abcdefghij".repeat(200_000);
    let (mut ui, form, m) = setup(&line);
    let first = paint(&mut ui, form);
    assert!(first.measured < 50_000, "mediu {} caracteres de 2 milhões", first.measured);
    assert!(first.drawn > 0 && first.drawn < 4_000, "desenhou {}", first.drawn);

    // No fim da linha: o mesmo (os blocos de lá são medidos quando aparecem).
    ui.get_mut::<Memo>(m).unwrap().go_to(1, line.chars().count() + 1);
    let end = paint(&mut ui, form);
    assert!(end.measured < 50_000, "no fim, mediu {}", end.measured);
    assert!(end.drawn > 0 && end.drawn < 4_000, "no fim, desenhou {}", end.drawn);
}

/// O caractere sob o clique, numa linha curta e numa enorme com o mesmo começo: o mesmo.
fn clicked(text: &str) -> usize {
    let (mut ui, form, m) = setup(text);
    paint(&mut ui, form);
    let at = PointF::new(203.0, 12.0);
    ui.pointer_down(form, PointerEvent { position: at, button: PointerButton::Primary, click_count: 1, ..Default::default() });
    ui.pointer_up(form, PointerEvent { position: at, button: PointerButton::Primary, click_count: 1, ..Default::default() });
    ui.get::<Memo>(m).unwrap().selection().0
}

#[test]
fn a_click_on_a_huge_line_finds_the_character_by_the_blocks() {
    let short = clicked(&"abcdefghij".repeat(50));
    let long = clicked(&"abcdefghij".repeat(200_000));
    assert!(short > 0, "o clique caiu no texto");
    assert_eq!(long, short);
}
