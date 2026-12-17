//! Medidas pelo conteúdo: o contêiner com `auto_size` em volta de um filho alinhado ao cliente,
//! o rótulo solto com `auto_width` e o texto do botão que não cabe nem sem o espaço interno.

use aylis_controls::*;
use aylis_core::*;

/// Onde cada texto foi desenhado.
#[derive(Default)]
struct Texts(Vec<(String, RectF)>);

impl Canvas for Texts {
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
    fn fill_path(&mut self, _: &Path, _: &Brush) {}
    fn stroke_path(&mut self, _: &Path, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, r: RectF, _: &TextStyle) {
        self.0.push((text.to_string(), r));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {}
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("teste", 600.0, 400.0));
    ui.show(form).unwrap();
    (ui, form)
}

fn add(ui: &mut Ui, parent: ComponentId, class: &str, props: &[(&str, PropValue)]) -> ComponentId {
    let id = ui.create(class, Some(parent)).unwrap();
    for (name, value) in props {
        ui.set_prop(id, name, value.clone()).unwrap_or_else(|e| panic!("{class}.{name}: {e:?}"));
    }
    id
}

fn height(ui: &mut Ui, id: ComponentId) -> f32 {
    ui.bounds(id).unwrap().height
}

/// O painel que se mede em volta de um conteúdo alinhado ao cliente (o form de um frame): com o
/// `auto_size` no conteúdo, a altura dele não depende da do painel.
#[test]
fn an_auto_size_panel_measures_the_client_child_that_measures_itself() {
    let (mut ui, form) = setup();
    let panel = add(&mut ui, form, "Layout", &[("align", "top".into()), ("auto_size", true.into())]);
    let inner = add(&mut ui, panel, "Layout", &[("align", "client".into()), ("auto_size", true.into())]);
    add(&mut ui, inner, "Panel", &[("align", "top".into()), ("height", 40.0.into())]);
    let second = add(&mut ui, inner, "Panel", &[("align", "top".into()), ("height", 30.0.into())]);
    ui.layout();
    assert_eq!((height(&mut ui, panel), height(&mut ui, inner)), (70.0, 70.0));

    // Com um encaixado em cima e um lateral que se mede: o mais alto do meio manda.
    add(&mut ui, panel, "Panel", &[("align", "top".into()), ("height", 10.0.into())]);
    let side = add(&mut ui, panel, "Layout", &[("align", "left".into()), ("width", 50.0.into()), ("auto_size", true.into())]);
    add(&mut ui, side, "Panel", &[("align", "top".into()), ("height", 90.0.into())]);
    ui.layout();
    assert_eq!(height(&mut ui, panel), 100.0);

    // O conteúdo muda: o painel acompanha, também para menos.
    ui.set_prop(second, "height", 200.0).unwrap();
    ui.layout();
    assert_eq!(height(&mut ui, panel), 250.0);
    ui.set_prop(second, "visible", false).unwrap();
    ui.layout();
    assert_eq!(height(&mut ui, panel), 100.0);

    // Sem o `auto_size` no do meio, a altura dele é a do pai: não conta.
    ui.set_prop(inner, "auto_size", false).unwrap();
    ui.set_prop(side, "auto_size", false).unwrap();
    ui.layout();
    assert_eq!(height(&mut ui, panel), 10.0);
}

/// O rótulo do cliente quebra na largura que sobra dos lados.
#[test]
fn the_client_text_wraps_in_the_width_left_by_the_sides() {
    let (mut ui, form) = setup();
    let text = "um texto comprido que precisa de mais de uma linha para caber na faixa estreita que sobrou ali";
    let row = add(&mut ui, form, "Layout", &[("align", "top".into()), ("auto_size", true.into())]);
    add(&mut ui, row, "Panel", &[("align", "left".into()), ("width", 420.0.into())]);
    let label = add(&mut ui, row, "Label", &[("align", "client".into()), ("wrap", true.into()), ("auto_size", true.into()), ("text", text.into())]);
    ui.layout();
    let needed = ui.content_height(label, 180.0).unwrap();
    assert!(needed > ui.content_height(label, 600.0).unwrap());
    assert_eq!((height(&mut ui, row), ui.bounds(label).unwrap().width), (needed, 180.0));
}

/// Solto, o rótulo só se mede se o form pedir a largura do conteúdo, e o `&` do atalho não conta.
#[test]
fn a_loose_label_measures_its_width_with_auto_width() {
    let (mut ui, form) = setup();
    let label = add(&mut ui, form, "Label", &[("text", "main".into()), ("auto_size", true.into())]);
    ui.layout();
    let drawn = ui.bounds(label).unwrap().width;
    assert_eq!(drawn, 120.0, "sem pedir, a largura desenhada");
    ui.set_prop(label, "auto_width", true).unwrap();
    ui.layout();
    let short = ui.bounds(label).unwrap().width;
    assert!(short > 10.0 && short < drawn, "{short}");
    ui.set_prop(label, "auto_size", false).unwrap();
    ui.layout();
    assert_eq!(ui.bounds(label).unwrap().width, short, "só o `auto_width` basta");
    ui.set_prop(label, "text", "main-com-um-nome-comprido").unwrap();
    ui.layout();
    assert!(ui.bounds(label).unwrap().width > short);
    ui.set_prop(label, "text", "&main").unwrap();
    ui.layout();
    assert_eq!(ui.bounds(label).unwrap().width, short, "o & do atalho não aparece nem ocupa");
    // Quem quebra linha não tem largura própria: fica a desenhada.
    let wrapped = add(&mut ui, form, "Label", &[("text", "a b".into()), ("wrap", true.into()), ("auto_width", true.into())]);
    ui.layout();
    assert_eq!(ui.bounds(wrapped).unwrap().width, 120.0);
}

/// O botão estreito dá o espaço interno ao texto que assim cabe; o que vai ser cortado de
/// qualquer jeito fica dentro do espaço interno, alinhado com o dos outros botões.
#[test]
fn a_cut_button_text_keeps_the_padding() {
    let (mut ui, form) = setup();
    let button = add(&mut ui, form, "Button", &[("left", 0.0.into()), ("top", 0.0.into()), ("width", 100.0.into()), ("height", 30.0.into())]);
    let mut text_rect = |text: &str, width: f64| {
        ui.set_prop(button, "width", width).unwrap();
        ui.set_prop(button, "text", text).unwrap();
        ui.layout();
        let mut texts = Texts::default();
        ui.paint(form, &mut texts);
        texts.0.iter().find(|(t, _)| t == text).map(|(_, r)| *r).unwrap()
    };
    let fits = text_rect("abc", 100.0);
    assert!(fits.x > 0.0, "o botão tem espaço interno");
    let cut = text_rect("um título comprido que não cabe", 100.0);
    assert_eq!((cut.x, cut.width), (fits.x, fits.width));
    // O "+" num botão de 12: o espaço interno cede, e o texto aparece inteiro.
    assert!(text_rect("+", 12.0).width >= 8.0);
}
