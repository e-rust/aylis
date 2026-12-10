//! A resposta que chega aos pedaços (um chat com IA): gravar o `text` que continua o anterior
//! não volta a rolagem para o topo; um texto diferente volta.

use aylis_controls::Form;
use aylis_core::{Align, Brush, Canvas, ComponentId, PointF, RectF, SizeF, Stroke, TextStyle, Ui, WheelEvent};
use aylis_markdown::Markdown;

/// Um `Canvas` que não desenha: a pintura só mede (a altura do conteúdo, para rolar).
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
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
}

fn frame(ui: &mut Ui, form: ComponentId) {
    ui.layout();
    ui.paint(form, &mut Blank);
}

fn long_text(paragraphs: usize) -> String {
    (0..paragraphs).map(|i| format!("Parágrafo {i}, com texto bastante para ocupar a linha inteira do componente.\n\n")).collect()
}

#[test]
fn appending_text_keeps_the_scroll() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_markdown::register(&mut ui);
    let form = ui.add_root(Form::new("md", 400.0, 200.0));
    let md = ui.add(Markdown::new(long_text(30)), form);
    ui.control_mut(md).unwrap().set_align(Align::Client);
    ui.layout();
    let mut text = long_text(30);
    ui.set_prop(md, "text", text.clone()).unwrap();
    frame(&mut ui, form);
    ui.wheel(form, WheelEvent { position: PointF::new(100.0, 100.0), delta: PointF::new(0.0, -100.0), lines: true, ..Default::default() });
    let scrolled = ui.get::<Markdown>(md).unwrap().scroll_offset();
    assert!(scrolled > 0.0, "a roda rolou");

    // Mais um pedaço da resposta: quem estava lendo fica onde estava.
    text.push_str("Mais um parágrafo que acabou de chegar.\n\n");
    ui.set_prop(md, "text", text.clone()).unwrap();
    frame(&mut ui, form);
    assert_eq!(ui.get::<Markdown>(md).unwrap().scroll_offset(), scrolled);

    // Outro texto: volta ao começo.
    ui.set_prop(md, "text", "# Outro documento").unwrap();
    frame(&mut ui, form);
    assert_eq!(ui.get::<Markdown>(md).unwrap().scroll_offset(), 0.0);
}
