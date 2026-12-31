//! Os controles do Quasar (Knob, SlideItem, Uploader, OptionGroup, ChatBubble, Parallax): a
//! roda, o dedo, o arrasto, os arquivos soltos, o teclado e a altura automática.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Canvas que guarda os textos e onde cada um saiu.
#[derive(Default)]
struct Probe {
    texts: Vec<String>,
    text_rects: Vec<RectF>,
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
    fn draw_text(&mut self, text: &str, r: RectF, _: &TextStyle) {
        self.texts.push(text.to_string());
        self.text_rects.push(r);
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

fn pe(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), ..Default::default() }
}

fn click(ui: &mut Ui, f: ComponentId, x: f32, y: f32) {
    let e = pe(x, y);
    ui.pointer_move(f, e);
    ui.pointer_down(f, e);
    ui.pointer_up(f, e);
}

/// Aperta em `from`, passa por `path` e solta no último ponto. O toque, como na plataforma:
/// o núcleo entrega o arrasto do dedo como roda com `touch`.
fn drag(ui: &mut Ui, f: ComponentId, from: (f32, f32), path: &[(f32, f32)], kind: PointerKind) {
    let e = |x, y| PointerEvent { position: PointF::new(x, y), kind, ..Default::default() };
    ui.pointer_move(f, e(from.0, from.1));
    ui.pointer_down(f, e(from.0, from.1));
    let mut last = from;
    for &(x, y) in path {
        ui.advance(0.016);
        ui.pointer_move(f, e(x, y));
        last = (x, y);
    }
    ui.pointer_up(f, e(last.0, last.1));
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn wheel(ui: &mut Ui, f: ComponentId, x: f32, y: f32, dx: f32, dy: f32, touch: bool) {
    ui.wheel(f, WheelEvent { position: PointF::new(x, y), delta: PointF::new(dx, dy), touch, ..Default::default() });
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

fn float(ui: &Ui, id: ComponentId, name: &str) -> f64 {
    match ui.get_prop(id, name).unwrap() {
        PropValue::Float(v) => v,
        PropValue::Int(v) => v as f64,
        other => panic!("{other:?}"),
    }
}

/// Deixa as animações (a linha do SlideItem voltando) terminarem.
fn settle(ui: &mut Ui, f: ComponentId) {
    for _ in 0..20 {
        ui.advance(0.05);
        paint(ui, f);
    }
}

// ===========================================================================
// Knob
// ===========================================================================

#[test]
fn knob_wheel_up_increases_like_the_trackbar() {
    let (mut ui, f) = setup();
    let tb = ui.add(TrackBar::default(), f);
    place(&mut ui, tb, 10.0, 10.0, 200.0, 30.0);
    let k = ui.add(Knob::default(), f);
    place(&mut ui, k, 300.0, 10.0, 96.0, 96.0);
    paint(&mut ui, f);
    ui.set_focus(tb);
    let tb0 = float(&ui, tb, "value");
    wheel(&mut ui, f, 100.0, 25.0, 0.0, 1.0, false);
    ui.set_focus(k);
    wheel(&mut ui, f, 348.0, 58.0, 0.0, 1.0, false);
    assert!(float(&ui, tb, "value") > tb0);
    assert_eq!(float(&ui, k, "value"), 41.0, "a roda para cima sobe um passo, como no TrackBar");
}

#[test]
fn knob_ignores_the_finger_and_the_wheel_that_scroll_the_page() {
    let (mut ui, f) = setup();
    let sb = ui.add(ScrollBox::default(), f);
    place(&mut ui, sb, 0.0, 0.0, 300.0, 200.0);
    let k = ui.add(Knob::default(), sb);
    place(&mut ui, k, 10.0, 10.0, 96.0, 96.0);
    let filler = ui.add(Panel::default(), sb);
    place(&mut ui, filler, 0.0, 120.0, 280.0, 2000.0);
    paint(&mut ui, f);
    wheel(&mut ui, f, 58.0, 58.0, 0.0, -40.0, true);
    assert_eq!(float(&ui, k, "value"), 40.0, "o dedo que rola a página não gira o Knob");
    wheel(&mut ui, f, 58.0, 58.0, 0.0, -1.0, false);
    assert_eq!(float(&ui, k, "value"), 40.0, "sem foco, a roda rola a página");
    // Com o foco, a roda só na horizontal também não muda o valor.
    ui.set_focus(k);
    wheel(&mut ui, f, 58.0, 58.0, 3.0, 0.0, false);
    assert_eq!(float(&ui, k, "value"), 40.0, "a roda só na horizontal não gira o Knob");
}

#[test]
fn knob_drag_across_the_top_stops_at_the_end() {
    let (mut ui, f) = setup();
    let k = ui.add(Knob::default(), f);
    place(&mut ui, k, 0.0, 0.0, 100.0, 100.0);
    paint(&mut ui, f);
    // Começa um pouco à esquerda do topo (perto do máximo) e passa para a direita dele.
    drag(&mut ui, f, (40.0, 5.0), &[(45.0, 3.0), (50.0, 2.0), (55.0, 3.0), (60.0, 5.0)], PointerKind::Mouse);
    assert_eq!(float(&ui, k, "value"), 100.0, "passando do topo, para no máximo em vez de pular para o mínimo");
}

#[test]
fn knob_fractional_step_shows_its_decimals() {
    let (mut ui, f) = setup();
    let k = ui.add(Knob::default(), f);
    place(&mut ui, k, 0.0, 0.0, 100.0, 100.0);
    ui.set_prop(k, "step", 0.25).unwrap();
    ui.set_prop(k, "value", 0.25).unwrap();
    assert_eq!(paint(&mut ui, f).texts, vec!["0.25".to_string()]);
}

// ===========================================================================
// SlideItem
// ===========================================================================

#[test]
fn slide_item_mouse_swipe_fires_the_action_and_no_click() {
    let (mut ui, f) = setup();
    let s = ui.add(SlideItem::default(), f);
    place(&mut ui, s, 0.0, 0.0, 300.0, 56.0);
    paint(&mut ui, f);
    let left = log(&mut ui, s, "on_left");
    let right = log(&mut ui, s, "on_right");
    let clicks = log(&mut ui, s, "on_click");
    drag(&mut ui, f, (20.0, 28.0), &[(60.0, 28.0), (140.0, 28.0), (200.0, 28.0)], PointerKind::Mouse);
    ui.process_events();
    settle(&mut ui, f);
    drag(&mut ui, f, (280.0, 28.0), &[(200.0, 28.0), (100.0, 28.0), (60.0, 28.0)], PointerKind::Mouse);
    ui.process_events();
    assert_eq!((left.borrow().len(), right.borrow().len()), (1, 1));
    assert!(clicks.borrow().is_empty(), "o deslize não é clique: {:?}", clicks.borrow());
}

#[test]
fn slide_item_tap_fires_one_click() {
    let (mut ui, f) = setup();
    let s = ui.add(SlideItem::default(), f);
    place(&mut ui, s, 0.0, 0.0, 300.0, 56.0);
    paint(&mut ui, f);
    let clicks = log(&mut ui, s, "on_click");
    click(&mut ui, f, 100.0, 28.0);
    ui.process_events();
    assert_eq!(clicks.borrow().len(), 1, "um toque, um on_click");
    // Pelo código, também.
    ui.click(s);
    ui.process_events();
    assert_eq!(clicks.borrow().len(), 2);
}

#[test]
fn slide_item_touch_swipe_fires_the_action() {
    let (mut ui, f) = setup();
    let sb = ui.add(ScrollBox::default(), f);
    place(&mut ui, sb, 0.0, 0.0, 320.0, 200.0);
    let s = ui.add(SlideItem::default(), sb);
    place(&mut ui, s, 0.0, 0.0, 300.0, 56.0);
    let filler = ui.add(Panel::default(), sb);
    place(&mut ui, filler, 0.0, 60.0, 300.0, 2000.0);
    paint(&mut ui, f);
    let left = log(&mut ui, s, "on_left");
    let clicks = log(&mut ui, s, "on_click");
    // Dentro de uma lista rolável, com o dedo: o núcleo entrega o arrasto como roda com
    // `touch`, e o fim como `touch_end`.
    drag(&mut ui, f, (20.0, 28.0), &[(40.0, 29.0), (80.0, 30.0), (140.0, 30.0), (220.0, 31.0)], PointerKind::Touch);
    ui.process_events();
    assert_eq!(left.borrow().len(), 1, "deslizar com o dedo para a direita dispara on_left");
    assert!(clicks.borrow().is_empty());
}

// ===========================================================================
// Uploader
// ===========================================================================

#[test]
fn uploader_drop_respects_the_filter() {
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    ui.set_prop(u, "filter", "Imagens|*.png;*.jpg").unwrap();
    paint(&mut ui, f);
    ui.drop_files(f, PointF::new(100.0, 100.0), vec!["C:/x/virus.exe".into(), "C:/x/foto.png".into()]);
    assert_eq!(ui.get_prop(u, "files").unwrap(), PropValue::from(["C:/x/foto.png"]));
}

#[test]
fn uploader_disabled_refuses_dropped_files() {
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    ui.set_prop(u, "enabled", false).unwrap();
    paint(&mut ui, f);
    ui.drop_files(f, PointF::new(100.0, 100.0), vec!["C:/x/a.txt".into()]);
    assert_eq!(ui.get_prop(u, "files").unwrap(), PropValue::List(Vec::new()));
}

#[test]
fn uploader_scrolls_to_the_last_file_and_removes_it() {
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    let many: Vec<String> = (0..30).map(|i| format!("C:/x/arquivo{i}.txt")).collect();
    ui.set_prop(u, "files", many).unwrap();
    let p = paint(&mut ui, f);
    assert!(!p.texts.iter().any(|t| t == "arquivo29.txt"), "o último não cabe sem rolar");
    for _ in 0..20 {
        wheel(&mut ui, f, 160.0, 150.0, 0.0, -200.0, false);
    }
    let p = paint(&mut ui, f);
    let at = p.texts.iter().zip(&p.text_rects).find(|(t, _)| *t == "arquivo29.txt").map(|(_, r)| *r);
    let row = at.expect("rolando a lista, o último arquivo aparece");
    // O X do último, na mesma linha, à direita.
    click(&mut ui, f, 296.0, row.y + row.height / 2.0);
    ui.process_events();
    let files = match ui.get_prop(u, "files").unwrap() {
        PropValue::List(files) => files,
        other => panic!("{other:?}"),
    };
    assert_eq!(files.len(), 29, "o X do último o tira da lista");
    assert!(!files.iter().any(|n| n == "arquivo29.txt"));
}

#[test]
fn uploader_paint_does_not_read_the_disk_every_frame() {
    let dir = std::env::temp_dir().join(format!("aylis_uploader_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("dados.bin");
    std::fs::write(&file, vec![0u8; 2048]).unwrap();
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    ui.set_prop(u, "files", vec![file.to_string_lossy().into_owned()]).unwrap();
    let first = paint(&mut ui, f).texts;
    assert!(first.iter().any(|t| t.contains("2.0 KB")), "{first:?}");
    // O tamanho fica guardado: apagado o arquivo, a pintura seguinte não vai ao disco.
    std::fs::remove_file(&file).unwrap();
    let _ = std::fs::remove_dir(&dir);
    let second = paint(&mut ui, f).texts;
    assert!(second.iter().any(|t| t.contains("2.0 KB")), "{second:?}");
}

#[test]
fn uploader_auto_upload_only_for_what_the_user_adds() {
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    ui.set_prop(u, "multiple", false).unwrap();
    ui.set_prop(u, "auto_upload", true).unwrap();
    paint(&mut ui, f);
    let uploads = log(&mut ui, u, "on_upload");
    ui.drop_files(f, PointF::new(100.0, 100.0), vec!["C:/x/a.txt".into(), "C:/x/b.txt".into()]);
    ui.process_events();
    assert_eq!(ui.get_prop(u, "files").unwrap(), PropValue::from(["C:/x/a.txt"]));
    assert_eq!(uploads.borrow().len(), 1, "um envio por soltura");
    // O app que grava `files` (restaurando a tela) já sabe: não envia de novo.
    ui.set_prop(u, "files", ["C:/x/c.txt"]).unwrap();
    ui.process_events();
    assert_eq!(uploads.borrow().len(), 1);
}

#[test]
fn uploader_takes_the_focus_and_sends_with_ctrl_enter() {
    let (mut ui, f) = setup();
    let u = ui.add(Uploader::default(), f);
    place(&mut ui, u, 0.0, 0.0, 320.0, 220.0);
    ui.set_prop(u, "files", r#"["C:/x/a.txt"]"#).unwrap();
    paint(&mut ui, f);
    let uploads = log(&mut ui, u, "on_upload");
    key(&mut ui, f, Key::Tab);
    assert_eq!(ui.focused(f), Some(u), "o Tab chega no Uploader");
    ui.key_down(f, KeyEvent { key: Key::Enter, modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() });
    ui.process_events();
    assert_eq!(uploads.borrow().len(), 1, "Ctrl+Enter envia");
}

// ===========================================================================
// OptionGroup
// ===========================================================================

#[test]
fn option_group_arrow_starts_from_the_selected_item() {
    let (mut ui, f) = setup();
    let g = ui.add(OptionGroup::default(), f);
    place(&mut ui, g, 0.0, 0.0, 220.0, 120.0);
    ui.set_prop(g, "item_index", 2i64).unwrap();
    paint(&mut ui, f);
    ui.set_focus(g);
    key(&mut ui, f, Key::Up);
    assert_eq!(ui.get_prop(g, "item_index").unwrap(), PropValue::Int(1), "da terceira, a seta para cima vai à segunda");
}

#[test]
fn option_group_same_radio_choice_does_not_fire() {
    let (mut ui, f) = setup();
    let g = ui.add(OptionGroup::default(), f);
    place(&mut ui, g, 0.0, 0.0, 220.0, 120.0);
    paint(&mut ui, f);
    let changes = log(&mut ui, g, "on_change");
    click(&mut ui, f, 50.0, 19.0); // a primeira, já escolhida
    ui.set_focus(g);
    key(&mut ui, f, Key::Space);
    ui.process_events();
    assert!(changes.borrow().is_empty(), "{:?}", changes.borrow());
    // Apertar numa e soltar noutra não escolhe nada.
    ui.pointer_move(f, pe(50.0, 55.0));
    ui.pointer_down(f, pe(50.0, 55.0));
    ui.pointer_move(f, pe(50.0, 91.0));
    ui.pointer_up(f, pe(50.0, 91.0));
    ui.process_events();
    assert!(changes.borrow().is_empty(), "{:?}", changes.borrow());
}

#[test]
fn option_group_inline_auto_height_counts_the_wrapped_lines() {
    let (mut ui, f) = setup();
    let g = ui.add(OptionGroup::default(), f);
    ui.set_prop(g, "items", ["Primeira opção", "Segunda opção", "Terceira opção", "Quarta opção"]).unwrap();
    ui.set_prop(g, "inline", true).unwrap();
    ui.set_prop(g, "auto_size", true).unwrap();
    place(&mut ui, g, 0.0, 0.0, 260.0, 40.0);
    paint(&mut ui, f);
    let h = ui.control(g).unwrap().bounds().height;
    let p = paint(&mut ui, f);
    let lowest = p.text_rects.iter().map(|r| r.bottom()).fold(0.0f32, f32::max);
    assert!(h > 40.0 && lowest <= h + 0.5, "altura {h}, o último texto termina em {lowest}");
}

// ===========================================================================
// ChatBubble e Parallax
// ===========================================================================

#[test]
fn chat_bubble_auto_size_grows_with_the_text() {
    let (mut ui, f) = setup();
    let c = ui.add(ChatBubble::default(), f);
    let long = "Uma mensagem bem comprida, que ocupa várias linhas no balão. ".repeat(8);
    ui.set_prop(c, "text", long.as_str()).unwrap();
    ui.set_prop(c, "auto_size", true).unwrap();
    place(&mut ui, c, 0.0, 0.0, 320.0, 80.0);
    paint(&mut ui, f);
    let h = ui.control(c).unwrap().bounds().height;
    assert!(h > 120.0, "o balão cresce com o texto (ficou {h})");
}

#[test]
fn parallax_is_repainted_when_its_scroll_box_scrolls() {
    let (mut ui, f) = setup();
    let sb = ui.add(ScrollBox::default(), f);
    place(&mut ui, sb, 0.0, 0.0, 400.0, 300.0);
    let px = ui.add(Parallax::default(), sb);
    place(&mut ui, px, 0.0, 100.0, 380.0, 200.0);
    let filler = ui.add(Panel::default(), sb);
    place(&mut ui, filler, 0.0, 320.0, 380.0, 2000.0);
    // Como na janela: o form na tela e o quadro anterior guardado, para a rolagem sair por cópia.
    ui.show(f).unwrap();
    ui.set_time(1000.0);
    ui.layout();
    let _ = ui.take_frame(f);
    ui.paint_region(f, &mut Probe::default(), None);
    wheel(&mut ui, f, 200.0, 150.0, 0.0, -100.0, false);
    let frame = ui.take_frame(f).snapped(1.0);
    // A imagem anda mais devagar que a página: a cópia dos pixels não basta, a parte do
    // Parallax que continua na tela (agora de 0 a 200) é pintada de novo, e não só a faixa
    // descoberta embaixo e a barra de rolagem.
    let FrameDamage::Parts { moves, areas } = frame else { panic!("o quadro devia sair por partes (a rolagem por cópia)") };
    assert!(!moves.is_empty(), "a rolagem sai por cópia");
    assert!(areas.iter().any(|a| a.y < 100.0 && a.bottom() > 100.0 && a.width > 300.0), "a área do Parallax não foi repintada: {areas:?}");
}
