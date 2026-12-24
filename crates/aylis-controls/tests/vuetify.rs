//! Os componentes equivalentes aos do Vuetify: comportamento com mouse, teclado e tempo.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Canvas que só mede (8 por caractere) e guarda os textos.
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

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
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
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::List(items) => items.join(";"),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        })
    });
    l
}

#[test]
fn grid_and_flow_layouts_arrange_children() {
    let (mut ui, f) = setup();
    let grid = ui.add(GridLayout::default(), f);
    place(&mut ui, grid, 0.0, 0.0, 640.0, 400.0);
    let _ = ui.set_prop(grid, "min_column_width", 200.0);
    let _ = ui.set_prop(grid, "gap", 10.0);
    let cards: Vec<ComponentId> = (0..5).map(|_| ui.add(Panel::default(), grid)).collect();
    for c in &cards {
        ui.control_mut(*c).unwrap().set_size(50.0, 80.0);
    }
    ui.layout();
    // 640 de largura, colunas de pelo menos 200 + 10 de espaço: 3 colunas.
    let b: Vec<RectF> = cards.iter().map(|c| ui.bounds(*c).unwrap()).collect();
    assert!((b[0].width - (640.0 - 20.0) / 3.0).abs() < 0.01 && b[0].height == 80.0, "{:?}", b[0]);
    assert_eq!(b[3].y, 90.0, "4º vai para a 2ª linha");
    assert!((b[1].x - (b[0].width + 10.0)).abs() < 0.01);
    // Mais estreito: 2 colunas.
    place(&mut ui, grid, 0.0, 0.0, 420.0, 400.0);
    ui.layout();
    assert_eq!(ui.bounds(cards[2]).unwrap().y, 90.0);

    let flow = ui.add(FlowLayout::default(), f);
    place(&mut ui, flow, 0.0, 0.0, 200.0, 200.0);
    let items: Vec<ComponentId> = (0..3).map(|_| ui.add(Chip::default(), flow)).collect();
    for c in &items {
        ui.control_mut(*c).unwrap().set_size(90.0, 30.0);
    }
    ui.layout();
    let r: Vec<RectF> = items.iter().map(|c| ui.bounds(*c).unwrap()).collect();
    assert_eq!((r[0].x, r[1].x, r[1].y), (0.0, 98.0, 0.0));
    assert_eq!((r[2].x, r[2].y), (0.0, 38.0), "não coube: quebrou a linha");
    // Justificado: a linha cheia vai de ponta a ponta; a última fica à esquerda.
    ui.set_prop(flow, "h_align", PropValue::Enum("justify".into())).unwrap();
    ui.layout();
    let r: Vec<RectF> = items.iter().map(|c| ui.bounds(*c).unwrap()).collect();
    assert_eq!((r[0].x, r[1].x, r[2].x), (0.0, 110.0, 0.0));
}

#[test]
fn edit_mask_rules_and_validate_form() {
    let (mut ui, f) = setup();
    let phone = ui.add(Edit::new(""), f);
    let _ = ui.set_prop(phone, "mask", "(##) #####-####");
    let _ = ui.set_prop(phone, "text", "11987654321");
    assert_eq!(ui.get::<Edit>(phone).unwrap().text, "(11) 98765-4321");
    // Digitando: a máscara põe os separadores sozinha.
    let _ = ui.set_prop(phone, "text", "");
    place(&mut ui, phone, 10.0, 10.0, 200.0, 50.0);
    ui.layout();
    ui.set_focus(phone);
    ui.text_input(f, "1198a7");
    assert_eq!(ui.get::<Edit>(phone).unwrap().text, "(11) 987");

    let email = ui.add(Edit::new("joao@"), f);
    let _ = ui.set_prop(email, "rules", ["required", "email"]);
    let name = ui.add(Edit::new(""), f);
    let _ = ui.set_prop(name, "rules", ["required", "min:3"]);
    assert!(!validate_form(&mut ui, f));
    assert_eq!(ui.get::<Edit>(email).unwrap().error, "E-mail inválido");
    assert_eq!(ui.get::<Edit>(name).unwrap().error, "Obrigatório");
    let _ = ui.set_prop(email, "text", "joao@aylis.dev");
    let _ = ui.set_prop(name, "text", "João");
    assert!(validate_form(&mut ui, f));
    assert!(ui.get::<Edit>(email).unwrap().error.is_empty());
    // Rótulo, ajuda e contador aparecem.
    let _ = ui.set_prop(name, "label", "Nome");
    let _ = ui.set_prop(name, "counter", true);
    let _ = ui.set_prop(name, "max_length", 20i64);
    place(&mut ui, name, 10.0, 80.0, 200.0, 56.0);
    let p = paint(&mut ui, f);
    assert!(p.texts.contains(&"Nome".to_string()) && p.texts.contains(&"4/20".to_string()), "{:?}", p.texts);
}

#[test]
fn chips_rating_range_and_otp() {
    let (mut ui, f) = setup();
    let chip = ui.add(Chip::new("Rust"), f);
    place(&mut ui, chip, 0.0, 0.0, 100.0, 32.0);
    let _ = ui.set_prop(chip, "closable", true);
    let closed = log(&mut ui, chip, "on_close");
    paint(&mut ui, f);
    click(&mut ui, f, 100.0 - 14.0, 16.0);
    assert_eq!(closed.borrow().len(), 1);

    let group = ui.add(ChipGroup::default(), f);
    place(&mut ui, group, 0.0, 50.0, 400.0, 40.0);
    let _ = ui.set_prop(group, "multiple", true);
    let changes = log(&mut ui, group, "on_change");
    paint(&mut ui, f);
    // "Todos;Abertos;Fechados": clique no segundo.
    let x = 28.0 + 5.0 * 8.0 + 18.0 + 8.0 + 20.0;
    click(&mut ui, f, x, 66.0);
    assert_eq!(changes.borrow().last().map(String::as_str), Some("Todos;Abertos"));

    let rating = ui.add(Rating::default(), f);
    place(&mut ui, rating, 0.0, 100.0, 150.0, 30.0);
    let rated = log(&mut ui, rating, "on_change");
    ui.layout();
    click(&mut ui, f, 125.0, 115.0); // 5ª estrela
    assert_eq!(ui.get::<Rating>(rating).unwrap().value, 5.0);
    assert_eq!(rated.borrow().len(), 1);

    let range = ui.add(RangeSlider::default(), f);
    place(&mut ui, range, 0.0, 140.0, 224.0, 32.0);
    ui.layout();
    // Trilho de 12 a 212: clicar perto do controle de cima o move.
    click(&mut ui, f, 12.0 + 200.0 * 0.9, 156.0);
    let r = ui.get::<RangeSlider>(range).unwrap();
    assert_eq!((r.low, r.high), (20.0, 90.0));

    let otp = ui.add(OtpInput::default(), f);
    place(&mut ui, otp, 0.0, 180.0, 280.0, 48.0);
    let _ = ui.set_prop(otp, "length", 4i64);
    let done = log(&mut ui, otp, "on_complete");
    ui.layout();
    ui.set_focus(otp);
    ui.text_input(f, "12a3");
    key(&mut ui, f, Key::Backspace);
    ui.text_input(f, "45");
    assert_eq!(ui.get::<OtpInput>(otp).unwrap().text, "1245");
    assert_eq!(done.borrow().as_slice(), ["1245"]);
}

#[test]
fn pagination_stepper_and_snackbar() {
    let (mut ui, f) = setup();
    let mut p = Pagination::default();
    (p.page, p.length) = (6, 20);
    assert_eq!(p.visible_pages(), vec![1, 0, 5, 6, 7, 0, 20]);
    let mut p = Pagination::default();
    (p.page, p.length) = (2, 20);
    assert_eq!(p.visible_pages(), vec![1, 2, 3, 4, 5, 0, 20]);
    let mut p = Pagination::default();
    (p.page, p.length) = (1, 4);
    assert_eq!(p.visible_pages(), vec![1, 2, 3, 4]);
    let mut p = Pagination::default();
    (p.page, p.length) = (19, 20);
    assert_eq!(p.visible_pages(), vec![1, 0, 16, 17, 18, 19, 20]);

    let pg = ui.add(Pagination::default(), f);
    place(&mut ui, pg, 0.0, 0.0, 400.0, 36.0);
    let pages = log(&mut ui, pg, "on_change");
    ui.layout();
    ui.set_focus(pg);
    key(&mut ui, f, Key::End);
    assert_eq!(ui.get::<Pagination>(pg).unwrap().page, 10);
    assert_eq!(pages.borrow().len(), 1);

    let mut s = Stepper::default();
    s.next();
    s.next();
    assert_eq!(s.step, 3);
    s.next();
    s.next();
    assert_eq!(s.step, 4, "não passa do fim");

    // O snackbar some sozinho depois do tempo.
    let bar = ui.add(Snackbar::default(), f);
    place(&mut ui, bar, 0.0, 100.0, 300.0, 48.0);
    let closed = log(&mut ui, bar, "on_close");
    let _ = ui.set_prop(bar, "timeout", 1000i64);
    let _ = ui.set_prop(bar, "active", true);
    ui.set_time(0.0);
    ui.run_timers();
    ui.set_time(1.2);
    ui.run_timers();
    assert!(!ui.get::<Snackbar>(bar).unwrap().active);
    assert_eq!(closed.borrow().len(), 1);
    // Inativo, o clique passa para o que está embaixo; ativo, é dele (relatado em 29/11).
    ui.layout();
    assert_ne!(ui.hit_test(f, PointF::new(150.0, 120.0)), Some(bar));
    let _ = ui.set_prop(bar, "active", true);
    assert_eq!(ui.hit_test(f, PointF::new(150.0, 120.0)), Some(bar));
    let _ = ui.set_prop(bar, "active", false);
    // A função cria um no form e ele sai ao fechar.
    let before = ui.children(f).len();
    let id = snackbar(&mut ui, "Salvo", "Desfazer", |_| {}).unwrap();
    assert_eq!(ui.children(f).len(), before + 1);
    ui.set_time(2.0);
    ui.run_timers();
    ui.set_time(7.0);
    ui.run_timers();
    ui.process_posted();
    assert!(!ui.contains(id), "saiu do form");
}

#[test]
fn color_edit_opens_picker_and_files_drop() {
    let (mut ui, f) = setup();
    let edit = ui.add(ColorEdit::default(), f);
    place(&mut ui, edit, 10.0, 10.0, 180.0, 34.0);
    let changed = log(&mut ui, edit, "on_change");
    ui.layout();
    click(&mut ui, f, 50.0, 20.0);
    let picker = *ui.children(f).last().unwrap();
    assert_eq!(ui.class_name(picker), Some("ColorPicker"));
    ui.layout();
    // Uma amostra (o vermelho, a primeira) na linha de baixo do seletor.
    let pr = ui.bounds(picker).unwrap();
    let swatch_y = pr.y + 10.0 + 150.0 + 12.0 + 12.0 + 10.0 + 0.0 + 36.0 + 12.0;
    click(&mut ui, f, pr.x + 14.0, swatch_y);
    assert_eq!(ui.get::<ColorEdit>(edit).unwrap().color, Color::rgb(0xF4, 0x43, 0x36));
    assert_eq!(changed.borrow().len(), 1);

    let zone = ui.add(FileDropZone::default(), f);
    place(&mut ui, zone, 300.0, 10.0, 300.0, 200.0);
    let _ = ui.set_prop(zone, "filter", "Imagens|*.png;*.jpg");
    let files = log(&mut ui, zone, "on_change");
    ui.layout();
    assert!(!ui.drop_files(f, PointF::new(400.0, 50.0), vec!["c:/a.txt".into()]), "fora do filtro");
    assert!(ui.drop_files(f, PointF::new(400.0, 50.0), vec!["c:/foto.PNG".into()]));
    assert_eq!(files.borrow().as_slice(), ["c:/foto.PNG"]);
    // Sem posição útil: vai para o primeiro que aceita.
    assert!(ui.drop_files(f, PointF::new(-5.0, -5.0), vec!["c:/b.jpg".into()]));
    assert_eq!(ui.get::<FileDropZone>(zone).unwrap().files, ["c:/foto.PNG", "c:/b.jpg"]);
}

/// O seletor aberto pelo `ColorEdit` (um filho do form), se houver.
fn open_picker(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("ColorPicker"))
}

fn color_edit_in(form: (f32, f32), at: (f32, f32)) -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let f = ui.add_root(Form::new("teste", form.0, form.1));
    let edit = ui.add(ColorEdit::default(), f);
    place(&mut ui, edit, at.0, at.1, 180.0, 34.0);
    ui.layout();
    (ui, f, edit)
}

/// O seletor abre dentro da janela: embaixo do campo, em cima sem lugar embaixo, e deslizado
/// para dentro sem lugar inteiro em nenhum lado; na horizontal, sem passar da borda direita.
#[test]
fn color_edit_picker_stays_inside_the_window() {
    // Campo no pé de um form de 400 × 300: nem embaixo nem em cima cabem os 280 px.
    let (mut ui, f, _) = color_edit_in((400.0, 300.0), (10.0, 250.0));
    click(&mut ui, f, 60.0, 260.0);
    let picker = open_picker(&ui, f).expect("abriu");
    ui.layout();
    let r = ui.bounds(picker).unwrap();
    assert!(r.y >= 0.0 && r.bottom() <= 300.0, "dentro na vertical: {r:?}");
    assert!(r.x >= 0.0 && r.right() <= 400.0, "dentro na horizontal: {r:?}");

    // Campo embaixo num form alto: abre em cima, encostado no campo.
    let (mut ui, f, _) = color_edit_in((400.0, 600.0), (10.0, 500.0));
    click(&mut ui, f, 60.0, 510.0);
    let r = ui.bounds(open_picker(&ui, f).unwrap()).unwrap();
    assert!(r.bottom() <= 500.0 && r.bottom() >= 490.0, "em cima do campo: {r:?}");

    // Campo no topo, perto da borda direita: embaixo, sem passar da direita.
    let (mut ui, f, _) = color_edit_in((400.0, 600.0), (300.0, 10.0));
    click(&mut ui, f, 350.0, 20.0);
    let r = ui.bounds(open_picker(&ui, f).unwrap()).unwrap();
    assert!(r.y >= 44.0, "embaixo do campo: {r:?}");
    assert!(r.right() <= 400.0 && r.x >= 0.0, "dentro na horizontal: {r:?}");
}

/// O clique fora (o fundo do form, um rótulo) fecha o seletor; o clique dentro, não.
#[test]
fn color_edit_picker_closes_on_outside_click() {
    let (mut ui, f) = setup();
    let edit = ui.add(ColorEdit::default(), f);
    place(&mut ui, edit, 10.0, 10.0, 180.0, 34.0);
    let label = ui.add(Label::default(), f);
    place(&mut ui, label, 500.0, 10.0, 120.0, 24.0);
    ui.layout();
    for (x, y) in [(600.0, 500.0), (520.0, 20.0)] {
        click(&mut ui, f, 50.0, 20.0);
        let picker = open_picker(&ui, f).expect("abriu");
        ui.layout();
        let pr = ui.bounds(picker).unwrap();
        // O quadro de saturação × brilho, dentro do seletor: continua aberto.
        click(&mut ui, f, pr.x + 60.0, pr.y + 60.0);
        assert!(open_picker(&ui, f).is_some(), "o clique dentro não fecha");
        click(&mut ui, f, x, y);
        assert!(open_picker(&ui, f).is_none(), "o clique fora em ({x}, {y}) fecha");
        assert!(!ui.get::<ColorEdit>(edit).unwrap().is_open());
    }
}

/// O teclado do `ColorEdit` (Enter, Espaço, F4 e Alt+↓ abrem; Esc fecha e volta à cor) e o do
/// `ColorPicker` sozinho (recebe o foco pelo Tab; as setas mexem no valor).
#[test]
fn color_edit_and_picker_work_from_the_keyboard() {
    let (mut ui, f) = setup();
    let edit = ui.add(ColorEdit::default(), f);
    place(&mut ui, edit, 10.0, 10.0, 180.0, 34.0);
    let changed = log(&mut ui, edit, "on_change");
    ui.layout();
    assert!(ui.set_focus(edit));
    let original = ui.get::<ColorEdit>(edit).unwrap().color;
    for k in [Key::Enter, Key::Space, Key::F(4)] {
        key(&mut ui, f, k);
        assert!(open_picker(&ui, f).is_some(), "{k:?} abre");
        key(&mut ui, f, Key::Escape);
        assert!(open_picker(&ui, f).is_none(), "Esc fecha");
    }
    ui.key_down(f, KeyEvent { key: Key::Down, modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() });
    let picker = open_picker(&ui, f).expect("Alt+↓ abre");
    ui.layout();
    // Uma amostra muda a cor; o Esc fecha e volta à de antes.
    let pr = ui.bounds(picker).unwrap();
    click(&mut ui, f, pr.x + 14.0, pr.y + 10.0 + 150.0 + 12.0 + 12.0 + 10.0 + 36.0 + 12.0);
    assert_eq!(ui.get::<ColorEdit>(edit).unwrap().color, Color::rgb(0xF4, 0x43, 0x36));
    key(&mut ui, f, Key::Escape);
    assert!(open_picker(&ui, f).is_none());
    assert_eq!(ui.get::<ColorEdit>(edit).unwrap().color, original, "Esc volta à cor de quando abriu");
    assert_eq!(changed.borrow().len(), 2, "mudou e voltou");

    // O ColorPicker sozinho: o Tab chega nele e as setas mexem no valor.
    let (mut ui, f) = setup();
    let before = ui.add(Edit::default(), f);
    place(&mut ui, before, 10.0, 10.0, 120.0, 28.0);
    let picker = ui.add(ColorPicker::default(), f);
    place(&mut ui, picker, 10.0, 60.0, 260.0, 300.0);
    let changes = log(&mut ui, picker, "on_change");
    ui.layout();
    assert!(ui.set_focus(before));
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(picker), "o Tab chega no seletor");
    let color = |ui: &Ui| ui.get::<ColorPicker>(picker).unwrap().color;
    let start = color(&ui);
    let (h0, s0, v0) = colors_hsv(start);
    key(&mut ui, f, Key::Right);
    let (h1, _, _) = colors_hsv(color(&ui));
    assert!(h1 > h0, "→ anda na matiz: {h0} → {h1}");
    key(&mut ui, f, Key::Down);
    let (_, _, v1) = colors_hsv(color(&ui));
    assert!(v1 < v0, "↓ escurece: {v0} → {v1}");
    key(&mut ui, f, Key::PageDown);
    let (_, s1, _) = colors_hsv(color(&ui));
    assert!(s1 < s0, "PageDown tira saturação: {s0} → {s1}");
    assert_eq!(ui.focused(f), Some(picker), "as setas não tiram o foco");
    assert_eq!(changes.borrow().len(), 3);
    assert_eq!(changes.borrow().last().unwrap(), &format!("{:?}", PropValue::from(color(&ui).to_hex())));
}

/// Matiz, saturação e brilho de uma cor (para as asserções do teclado).
fn colors_hsv(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = (c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}

/// O `#hex` do campo aceita digitar e colar `#RRGGBB`, `#RGB` e, com `alpha`, `#RRGGBBAA`; o
/// inválido não muda a cor e volta ao valor de antes ao sair.
#[test]
fn color_edit_takes_a_typed_hex() {
    let (mut ui, f) = setup();
    let edit = ui.add(ColorEdit::default(), f);
    place(&mut ui, edit, 10.0, 10.0, 180.0, 34.0);
    let other = ui.add(Edit::default(), f);
    place(&mut ui, other, 300.0, 10.0, 120.0, 28.0);
    let changed = log(&mut ui, edit, "on_change");
    ui.layout();
    let get = |ui: &Ui| ui.get::<ColorEdit>(edit).unwrap().color;
    let text = |ui: &Ui| ui.get::<ColorEdit>(edit).unwrap().text().to_string();
    // O foco seleciona tudo: digitar troca o valor; o Enter aplica.
    assert!(ui.set_focus(edit));
    ui.text_input(f, "#4CAF50");
    assert_eq!(text(&ui), "#4CAF50");
    key(&mut ui, f, Key::Enter);
    assert_eq!(get(&ui), Color::rgb(0x4C, 0xAF, 0x50));
    assert!(open_picker(&ui, f).is_none(), "o Enter que aplica não abre o seletor");
    assert_eq!(changed.borrow().as_slice(), [format!("{:?}", PropValue::from("#4CAF50".to_string()))]);

    // #RGB, colado de uma vez (o texto inteiro chega junto), vale ao sair do campo.
    assert!(ui.set_focus(edit));
    ui.text_input(f, "#f00");
    assert!(ui.set_focus(other));
    assert_eq!(get(&ui), Color::rgb(255, 0, 0));
    assert_eq!(text(&ui), "#FF0000", "o campo mostra a cor por extenso");

    // Inválido: a cor fica e o texto volta.
    assert!(ui.set_focus(edit));
    ui.text_input(f, "#12zz");
    assert!(ui.set_focus(other));
    assert_eq!(get(&ui), Color::rgb(255, 0, 0));
    assert_eq!(text(&ui), "#FF0000");
    assert_eq!(changed.borrow().len(), 2, "o inválido não dispara");

    // #RRGGBBAA só com `alpha`.
    assert!(ui.set_focus(edit));
    ui.text_input(f, "#2196F380");
    key(&mut ui, f, Key::Enter);
    assert_eq!(get(&ui), Color::rgb(255, 0, 0), "sem alpha, a transparência não vale");
    let _ = ui.set_prop(edit, "alpha", true);
    assert!(ui.set_focus(other));
    assert!(ui.set_focus(edit));
    ui.text_input(f, "#2196F380");
    key(&mut ui, f, Key::Enter);
    assert_eq!(get(&ui), Color::rgba(0x21, 0x96, 0xF3, 0x80));
    // Com o seletor aberto, o Enter aplica o digitado e fecha.
    key(&mut ui, f, Key::F(4));
    let picker = open_picker(&ui, f).expect("abriu");
    ui.text_input(f, "#00F");
    key(&mut ui, f, Key::Enter);
    assert_eq!(get(&ui), Color::rgb(0, 0, 255));
    assert!(open_picker(&ui, f).is_none(), "o Enter com o seletor aberto fecha");
    assert!(!ui.contains(picker));
}

#[test]
fn drawer_carousel_calendar_and_scroll_events() {
    let (mut ui, f) = setup();
    let drawer = ui.add(NavigationDrawer::default(), f);
    ui.layout();
    assert_eq!(ui.bounds(drawer).unwrap().width, 256.0);
    let _ = ui.set_prop(drawer, "rail", true);
    let _ = ui.set_prop(drawer, "open", false);
    ui.layout();
    assert_eq!(ui.bounds(drawer).unwrap().width, 64.0);
    let _ = ui.set_prop(drawer, "rail", false);
    ui.layout();
    assert!(!ui.control(drawer).unwrap().visible());
    let _ = ui.set_prop(drawer, "open", true);

    let car = ui.add(Carousel::default(), f);
    place(&mut ui, car, 300.0, 0.0, 300.0, 200.0);
    let slides: Vec<ComponentId> = (0..3).map(|_| ui.add(Panel::default(), car)).collect();
    for s in &slides {
        ui.control_mut(*s).unwrap().set_align(Align::Client);
    }
    ui.layout();
    let shown = |ui: &Ui| slides.iter().map(|s| ui.control(*s).unwrap().visible()).collect::<Vec<bool>>();
    assert_eq!(shown(&ui), [true, false, false]);
    Carousel::next(&mut ui, car);
    assert_eq!(shown(&ui), [false, true, false]);
    let _ = ui.set_prop(car, "index", -1i64);
    assert_eq!(shown(&ui), [false, false, true], "dá a volta");

    let cal = ui.add(Calendar::default(), f);
    place(&mut ui, cal, 0.0, 300.0, 280.0, 280.0);
    let _ = ui.set_prop(cal, "range", true);
    let _ = ui.set_prop(cal, "date", "2026-10-16");
    let ranges = log(&mut ui, cal, "on_change");
    ui.layout();
    ui.set_focus(cal);
    // Teclado: Esquerda anda o destaque para o dia anterior e o Enter o escolhe (vira o início
    // do intervalo).
    key(&mut ui, f, Key::Left);
    assert!(ranges.borrow().is_empty(), "a seta escolheu");
    key(&mut ui, f, Key::Enter);
    assert_eq!(ranges.borrow().last().map(String::as_str), Some("2026-10-15;2026-10-16"));

    let scroll = ui.add(ScrollBox::default(), f);
    place(&mut ui, scroll, 600.0, 300.0, 150.0, 100.0);
    let inner = ui.add(Panel::default(), scroll);
    place(&mut ui, inner, 0.0, 0.0, 140.0, 400.0);
    let ends = log(&mut ui, scroll, "on_end_reached");
    ui.layout();
    for _ in 0..10 {
        ui.wheel(f, WheelEvent { position: PointF::new(650.0, 350.0), delta: PointF::new(0.0, -40.0), ..Default::default() });
    }
    assert_eq!(ends.borrow().len(), 1, "avisa uma vez");
}

#[test]
fn horizontal_scroll_and_slide_group() {
    let (mut ui, f) = setup();
    let sb = ui.add(ScrollBox::default(), f);
    place(&mut ui, sb, 0.0, 0.0, 200.0, 60.0);
    let _ = ui.set_prop(sb, "horizontal", true);
    for _ in 0..6 {
        let c = ui.add(Chip::default(), sb);
        ui.control_mut(c).unwrap().set_align(Align::Left).set_width(90.0).set_margins([0.0, 0.0, 8.0, 0.0]);
    }
    ui.layout();
    let wheel = |ui: &mut Ui, dy: f32| ui.wheel(f, WheelEvent { position: PointF::new(100.0, 30.0), delta: PointF::new(0.0, dy), ..Default::default() });
    wheel(&mut ui, -100.0);
    let s = ui.get::<ScrollBox>(sb).unwrap();
    assert_eq!(s.scroll(), 100.0, "a roda comum rola para os lados");
    assert_eq!(ui.control(sb).unwrap().scroll_offset(), PointF::new(100.0, 0.0));
    wheel(&mut ui, -10_000.0);
    assert_eq!(ui.get::<ScrollBox>(sb).unwrap().scroll(), 6.0 * 98.0 - 200.0);

    let g = ui.add(ChipGroup::default(), f);
    place(&mut ui, g, 0.0, 100.0, 120.0, 40.0);
    let _ = ui.set_prop(g, "wrap", false);
    let _ = ui.set_prop(g, "items", ["Um", "Dois", "Três", "Quatro", "Cinco"]);
    let changes = log(&mut ui, g, "on_change");
    paint(&mut ui, f);
    // A seta da direita rola; o clique seguinte no chip visível escolhe ele.
    click(&mut ui, f, 120.0 - 10.0, 120.0);
    paint(&mut ui, f);
    assert!(changes.borrow().is_empty(), "a seta não escolhe");
    click(&mut ui, f, 60.0, 120.0);
    assert_eq!(changes.borrow().len(), 1);
    assert_ne!(changes.borrow()[0], "Um", "rolou: o chip sob o clique é outro");
}

#[test]
fn label_highlight_marks_matches() {
    assert_eq!(find_matches("São Paulo e são josé", "sao"), vec![(0, 3), (12, 15)]);
    assert!(find_matches("abc", "").is_empty());
    let (mut ui, f) = setup();
    let l = ui.add(Label::new("Busque por São Paulo"), f);
    place(&mut ui, l, 0.0, 0.0, 300.0, 24.0);
    let _ = ui.set_prop(l, "highlight", "sao");
    let p = paint(&mut ui, f);
    assert_eq!(p.texts, ["Busque por São Paulo"], "o texto sai inteiro, com o fundo marcado atrás");
}

#[test]
fn badge_sticks_to_the_corner_of_its_target() {
    let (mut ui, f) = setup();
    let bell = ui.add(Button::with_icon("bell"), f);
    place(&mut ui, bell, 100.0, 100.0, 40.0, 40.0);
    let badge = ui.add(Badge::default(), f);
    let _ = ui.set_prop(badge, "target", PropValue::Component(Some(bell)));
    let _ = ui.set_prop(badge, "text", "3");
    ui.layout();
    let b = ui.bounds(badge).unwrap();
    assert_eq!((b.width, b.height), (18.0, 18.0));
    let c = b.center();
    assert!((c.x - (140.0 - 40.0 * 0.12)).abs() < 0.01 && (c.y - (100.0 + 40.0 * 0.12)).abs() < 0.01, "{b:?}");
    // O alvo mudou de lugar: o selo vai junto.
    place(&mut ui, bell, 300.0, 50.0, 40.0, 40.0);
    ui.layout();
    assert!(ui.bounds(badge).unwrap().x > 300.0);
    let _ = ui.set_prop(badge, "anchor", "bottom_left");
    ui.layout();
    assert!(ui.bounds(badge).unwrap().center().x < 310.0);
    ui.free(bell);
    assert_eq!(ui.get::<Badge>(badge).unwrap().target, None, "o alvo saiu");
}

#[test]
fn snackbar_queue_shows_one_after_another() {
    let (mut ui, f) = setup();
    let done = Rc::new(RefCell::new(Vec::new()));
    let (d1, d2) = (done.clone(), done.clone());
    let id = snackbar(&mut ui, "Primeiro", "Desfazer", move |_| d1.borrow_mut().push(1)).unwrap();
    let same = snackbar(&mut ui, "Segundo", "Ver", move |_| d2.borrow_mut().push(2)).unwrap();
    assert_eq!(id, same, "o segundo entra na fila do mesmo snackbar");
    assert_eq!(ui.get::<Snackbar>(id).unwrap().pending(), 1);
    ui.layout();
    paint(&mut ui, f);
    // A ação do primeiro roda e o segundo entra.
    let r = ui.bounds(id).unwrap();
    click(&mut ui, f, r.right() - 40.0, r.y + 24.0);
    assert_eq!(done.borrow().as_slice(), [1]);
    let bar = ui.get::<Snackbar>(id).unwrap();
    assert_eq!((bar.text.as_str(), bar.active, bar.pending()), ("Segundo", true, 0));
    // O tempo acaba: sai do form.
    ui.set_time(10.0);
    ui.run_timers();
    ui.set_time(20.0);
    ui.run_timers();
    ui.process_posted();
    assert!(!ui.contains(id));
}

#[test]
fn time_edit_opens_the_clock() {
    let (mut ui, f) = setup();
    let t = ui.add(TimeEdit::new("09:15"), f);
    place(&mut ui, t, 10.0, 10.0, 140.0, 34.0);
    let changes = log(&mut ui, t, "on_change");
    ui.layout();
    ui.set_focus(t);
    click(&mut ui, f, 140.0, 27.0); // o botão do relógio
    let picker = *ui.children(f).last().unwrap();
    assert_eq!(ui.class_name(picker), Some("TimePicker"));
    ui.layout();
    let p = ui.bounds(picker).unwrap();
    // O mostrador: centro e raio como o TimePicker calcula.
    let side = (p.width - 24.0).min(p.height - 64.0 - 16.0);
    let (cx, cy, r) = (p.x + p.width / 2.0, p.y + 72.0 + side / 2.0, side / 2.0);
    click(&mut ui, f, cx + r * 0.4, cy); // 15 h (anel de dentro, às 3)
    assert_eq!(ui.get::<TimeEdit>(t).unwrap().time, "15:15");
    assert!(ui.contains(picker), "agora os minutos");
    click(&mut ui, f, cx, cy + r - 12.0); // 30 min
    assert_eq!(ui.get::<TimeEdit>(t).unwrap().time, "15:30");
    assert!(!ui.contains(picker), "fechou ao escolher os minutos");
    assert_eq!(changes.borrow().last().map(String::as_str), Some("15:30"));
}

#[test]
fn event_calendar_week_and_day_views() {
    const EVENTS: &str = r#"[{"start":"2026-10-21T14:00","end":"2026-10-21T15:30","title":"Reunião","color":"success"},{"start":"2026-10-21","all_day":true,"title":"Feriado"},{"start":"2026-10-21T14:30","end":"2026-10-21T16:00","title":"Revisão"}]"#;
    let events = parse_events(EVENTS);
    assert_eq!(events[0].time, Some((840, 930)));
    assert_eq!(events[1].time, None);
    let (mut ui, f) = setup();
    let c = ui.add(EventCalendar::default(), f);
    place(&mut ui, c, 0.0, 0.0, 700.0, 500.0);
    let _ = ui.set_prop(c, "view", "week");
    let _ = ui.set_prop(c, "date", "2026-10-21");
    let _ = ui.set_prop(c, "events", EVENTS);
    let picked = log(&mut ui, c, "on_event");
    let slots = log(&mut ui, c, "on_slot");
    let p = paint(&mut ui, f);
    assert!(p.texts.iter().any(|t| t == "Reunião") && p.texts.iter().any(|t| t == "Feriado"), "{:?}", p.texts);
    // Grade: margem 44, 7 colunas; qua (21) é a 4ª coluna com a semana começando no domingo.
    let cw = (700.0 - 44.0) / 7.0;
    let grid_y = 40.0 + 40.0 + 24.0;
    let hour_h = (500.0 - grid_y - 4.0) / 13.0;
    let x = 44.0 + 3.0 * cw + 8.0; // a faixa da esquerda (Reunião)
    click(&mut ui, f, x, grid_y + (14.5 - 7.0) * hour_h);
    let clicked = CalendarEventClick::from_args(&EventArgs::Text(picked.borrow()[0].clone())).unwrap();
    assert_eq!(clicked, CalendarEventClick { index: 0, date: aylis_core::Date::parse_iso("2026-10-21"), title: "Reunião".into() });
    click(&mut ui, f, x, grid_y + 0.5 * hour_h);
    assert_eq!(slots.borrow().as_slice(), ["2026-10-21 07:00"]);
    // A seta anda uma semana.
    click(&mut ui, f, 20.0, 20.0);
    assert_eq!(ui.get::<EventCalendar>(c).unwrap().date, "2026-10-14");
    let _ = ui.set_prop(c, "view", "day");
    click(&mut ui, f, 680.0, 20.0);
    assert_eq!(ui.get::<EventCalendar>(c).unwrap().date, "2026-10-15");
}
