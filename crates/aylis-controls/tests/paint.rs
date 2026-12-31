//! PaintCanvas: as ferramentas desenham nos pixels, o desfazer volta e os métodos pelo nome
//! (os do `invoke`) funcionam.

use aylis_controls::{Form, PaintCanvas};
use aylis_core::*;

fn scene() -> (Ui, ComponentId, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("p", 400.0, 300.0));
    let pc = ui.add(PaintCanvas::default(), form);
    ui.control_mut(pc).unwrap().set_rect(0.0, 0.0, 200.0, 100.0);
    ui.invoke(pc, "new", &[PropValue::Int(200), PropValue::Int(100)]).unwrap();
    ui.layout();
    (ui, form, pc)
}

fn drag(ui: &mut Ui, form: ComponentId, from: (f32, f32), to: (f32, f32), button: PointerButton) {
    let ev = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), button, ..Default::default() };
    ui.pointer_down(form, ev(from.0, from.1));
    ui.pointer_move(form, ev((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
    ui.pointer_move(form, ev(to.0, to.1));
    ui.pointer_up(form, ev(to.0, to.1));
}

fn pixel(ui: &Ui, pc: ComponentId, x: i32, y: i32) -> Color {
    ui.get::<PaintCanvas>(pc).unwrap().bitmap().get(x, y).unwrap()
}

#[test]
fn tools_draw_and_undo_restores() {
    let (mut ui, form, pc) = scene();
    let white = Color::rgb(255, 255, 255);
    ui.set_prop(pc, "color", Color::rgb(255, 0, 0)).unwrap();
    ui.set_prop(pc, "brush_size", 1i64).unwrap();
    drag(&mut ui, form, (10.0, 10.0), (50.0, 10.0), PointerButton::Primary);
    assert_eq!(pixel(&ui, pc, 30, 10), Color::rgb(255, 0, 0), "o lápis traçou a linha");
    assert_eq!(pixel(&ui, pc, 30, 11), white);

    ui.set_prop(pc, "tool", "rectangle").unwrap();
    drag(&mut ui, form, (60.0, 20.0), (100.0, 60.0), PointerButton::Primary);
    assert_eq!(pixel(&ui, pc, 80, 20), Color::rgb(255, 0, 0), "a borda de cima");
    assert_eq!(pixel(&ui, pc, 80, 40), white, "o retângulo é só o contorno");

    // O balde dentro do retângulo pinta só ele.
    ui.set_prop(pc, "tool", "fill").unwrap();
    ui.set_prop(pc, "color", Color::rgb(0, 0, 255)).unwrap();
    drag(&mut ui, form, (80.0, 40.0), (80.0, 40.0), PointerButton::Primary);
    assert_eq!(pixel(&ui, pc, 70, 30), Color::rgb(0, 0, 255));
    assert_eq!(pixel(&ui, pc, 150, 80), white, "fora do retângulo não");

    // Conta-gotas com o botão direito vira a cor 2.
    ui.set_prop(pc, "tool", "picker").unwrap();
    let picked = std::rc::Rc::new(std::cell::RefCell::new(None));
    let p = picked.clone();
    ui.on(pc, "on_pick", move |_, _, args| *p.borrow_mut() = aylis_controls::ColorPick::from_args(args));
    drag(&mut ui, form, (30.0, 10.0), (30.0, 10.0), PointerButton::Secondary);
    assert_eq!(*picked.borrow(), Some(aylis_controls::ColorPick { color: Color::rgb(255, 0, 0), secondary: true }), "o registro, não o texto");
    assert_eq!(ui.get_prop(pc, "back_color").unwrap(), PropValue::Color(Color::rgb(255, 0, 0)));

    // Desfazer três vezes volta à imagem em branco; refazer devolve.
    for _ in 0..3 {
        assert_eq!(ui.invoke(pc, "undo", &[]).unwrap(), PropValue::Bool(true));
    }
    assert_eq!(pixel(&ui, pc, 30, 10), white);
    assert_eq!(ui.invoke(pc, "can_redo", &[]).unwrap(), PropValue::Bool(true));
    ui.invoke(pc, "redo", &[]).unwrap();
    assert_eq!(pixel(&ui, pc, 30, 10), Color::rgb(255, 0, 0));
    assert!(ui.invoke(pc, "voar", &[]).is_err());
}

#[test]
fn save_open_and_size() {
    let (mut ui, form, pc) = scene();
    ui.set_prop(pc, "tool", "ellipse").unwrap();
    ui.set_prop(pc, "filled", true).unwrap();
    ui.set_prop(pc, "back_color", Color::rgb(0, 128, 0)).unwrap();
    drag(&mut ui, form, (20.0, 20.0), (120.0, 80.0), PointerButton::Primary);
    assert_eq!(pixel(&ui, pc, 70, 50), Color::rgb(0, 128, 0), "o meio da elipse preenchido");
    let path = std::env::temp_dir().join(format!("aylis_paint_{}.png", std::process::id()));
    let path_s = path.to_string_lossy().to_string();
    ui.invoke(pc, "save", &[PropValue::String(path_s.clone())]).unwrap();
    ui.invoke(pc, "new", &[PropValue::Int(50), PropValue::Int(40)]).unwrap();
    assert_eq!(ui.invoke(pc, "size", &[]).unwrap(), PropValue::String(r#"{"width":50,"height":40}"#.into()));
    ui.invoke(pc, "open", &[PropValue::String(path_s)]).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(ui.invoke(pc, "size", &[]).unwrap(), PropValue::String(r#"{"width":200,"height":100}"#.into()));
    assert_eq!(pixel(&ui, pc, 70, 50), Color::rgb(0, 128, 0));
    // O controle acompanha o tamanho da imagem e o zoom.
    ui.set_prop(pc, "zoom", 2.0).unwrap();
    ui.layout();
    assert_eq!(ui.control(pc).unwrap().bounds().width, 400.0 + 12.0, "a imagem com zoom e o espaço das alças da borda");
}

#[test]
fn selection_moves_with_the_mouse_and_the_arrows() {
    let (mut ui, form, pc) = scene();
    let red = Color::rgb(255, 0, 0);
    let white = Color::rgb(255, 255, 255);
    ui.set_prop(pc, "color", red).unwrap();
    ui.set_prop(pc, "tool", "rectangle").unwrap();
    ui.set_prop(pc, "filled", true).unwrap();
    ui.set_prop(pc, "back_color", red).unwrap();
    drag(&mut ui, form, (10.0, 10.0), (19.0, 19.0), PointerButton::Primary);
    ui.set_prop(pc, "back_color", white).unwrap();
    assert_eq!(pixel(&ui, pc, 15, 15), red);

    // Seleciona o quadrado e arrasta 20 para a direita: o lugar antigo fica branco.
    ui.set_prop(pc, "tool", "select").unwrap();
    drag(&mut ui, form, (5.0, 5.0), (25.0, 25.0), PointerButton::Primary);
    assert_eq!(ui.invoke(pc, "has_selection", &[]).unwrap(), PropValue::Bool(true));
    drag(&mut ui, form, (15.0, 15.0), (35.0, 15.0), PointerButton::Primary);
    // As setas andam 1 pixel (Shift: 10).
    let key = |k: Key, shift: bool| KeyEvent { key: k, modifiers: Modifiers { shift, ..Default::default() }, ..Default::default() };
    ui.key_down(form, key(Key::Down, false));
    ui.key_down(form, key(Key::Right, true));
    ui.key_down(form, key(Key::Enter, false));
    assert_eq!(ui.invoke(pc, "has_selection", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(pixel(&ui, pc, 15, 15), white, "o lugar de onde saiu");
    assert_eq!(pixel(&ui, pc, 10 + 30, 10 + 1), red, "andou 20 + 10 para a direita e 1 para baixo");
    assert_eq!(pixel(&ui, pc, 19 + 30, 19 + 1), red);

    // Desfazer volta o quadrado para o lugar.
    ui.invoke(pc, "undo", &[]).unwrap();
    assert_eq!(pixel(&ui, pc, 15, 15), red);

    // Ctrl+A, copiar, colar: a cópia entra solta no canto e Delete a apaga.
    ui.invoke(pc, "select_all", &[]).unwrap();
    ui.invoke(pc, "copy", &[]).unwrap();
    ui.invoke(pc, "deselect", &[]).unwrap();
    ui.invoke(pc, "paste", &[]).unwrap();
    assert_eq!(ui.invoke(pc, "has_selection", &[]).unwrap(), PropValue::Bool(true));
    ui.key_down(form, key(Key::Delete, false));
    assert_eq!(ui.invoke(pc, "has_selection", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(pixel(&ui, pc, 15, 15), red, "apagar a cópia solta não mexe na imagem");
}

#[test]
fn the_cursor_event_brings_the_pixel_and_the_size_as_a_record() {
    use aylis_controls::PaintCursor;
    let (mut ui, form, pc) = scene();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::<PaintCursor>::new()));
    let s = seen.clone();
    ui.on(pc, "on_cursor", move |_, _, args| s.borrow_mut().extend(PaintCursor::from_args(args)));
    let ev = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };

    // O mouse por cima: o pixel e o tamanho da imagem.
    ui.pointer_move(form, ev(30.5, 12.5));
    assert_eq!(seen.borrow().last(), Some(&PaintCursor { x: 30, y: 12, width: 200, height: 100, inside: true, resizing: false }));

    // Arrastando a alça do canto: o tamanho novo, com `resizing`.
    seen.borrow_mut().clear();
    drag(&mut ui, form, (204.0, 104.0), (119.0, 159.0), PointerButton::Primary);
    let resizing = seen.borrow().iter().rev().find(|c| c.resizing).copied().expect("um on_cursor durante o arrasto");
    assert_eq!((resizing.width, resizing.height, resizing.inside), (120, 160, true));

    // Saindo do controle: `inside` falso (o rodapé apaga a posição).
    ui.pointer_move(form, ev(390.0, 290.0));
    assert_eq!(seen.borrow().last().map(|c| c.inside), Some(false), "a saída avisa");
}

#[test]
fn the_border_handles_resize_the_image() {
    let (mut ui, form, pc) = scene();
    let red = Color::rgb(255, 0, 0);
    ui.set_prop(pc, "color", red).unwrap();
    ui.set_prop(pc, "brush_size", 1i64).unwrap();
    drag(&mut ui, form, (150.0, 50.0), (190.0, 50.0), PointerButton::Primary);
    ui.set_prop(pc, "back_color", Color::rgb(0, 0, 255)).unwrap();
    // A alça do canto fica logo depois da imagem (200 × 100): arrastar para 120 × 160.
    drag(&mut ui, form, (204.0, 104.0), (119.0, 159.0), PointerButton::Primary);
    assert_eq!(ui.invoke(pc, "size", &[]).unwrap(), PropValue::String(r#"{"width":120,"height":160}"#.into()));
    assert_eq!(pixel(&ui, pc, 10, 150), Color::rgb(0, 0, 255), "o que cresceu tem a cor 2");
    assert_eq!(pixel(&ui, pc, 10, 10), Color::rgb(255, 255, 255), "o que ficou é o mesmo");
    ui.layout();
    assert_eq!(ui.control(pc).unwrap().bounds().width, 120.0 + 12.0, "o controle acompanha");
    // A alça da direita só mexe na largura; desfazer volta ao tamanho de antes.
    drag(&mut ui, form, (124.0, 80.0), (299.0, 80.0), PointerButton::Primary);
    assert_eq!(ui.invoke(pc, "size", &[]).unwrap(), PropValue::String(r#"{"width":300,"height":160}"#.into()));
    ui.invoke(pc, "undo", &[]).unwrap();
    ui.invoke(pc, "undo", &[]).unwrap();
    assert_eq!(ui.invoke(pc, "size", &[]).unwrap(), PropValue::String(r#"{"width":200,"height":100}"#.into()));
    assert_eq!(pixel(&ui, pc, 170, 50), red, "o traço cortado volta com o desfazer");
}

#[test]
fn fast_freehand_strokes_are_curves() {
    // Um círculo feito rápido chega com poucos pontos (8 aqui): o traço passa por curvas
    // entre eles, sem as quinas de ligar os pontos com retas.
    let (mut ui, form, pc) = scene();
    ui.set_prop(pc, "brush_size", 1i64).unwrap();
    let (cx, cy, r) = (100.0f32, 50.0f32, 40.0f32);
    let at = |k: usize| {
        let a = k as f32 * std::f32::consts::TAU / 8.0;
        (cx + r * a.cos(), cy + r * a.sin())
    };
    let ev = |(x, y): (f32, f32)| PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(form, ev(at(0)));
    for k in 1..=8 {
        ui.pointer_move(form, ev(at(k)));
    }
    ui.pointer_up(form, ev(at(8)));
    let bitmap = ui.get::<PaintCanvas>(pc).unwrap().bitmap();
    let white = Color::rgb(255, 255, 255);
    let mut painted = 0;
    for y in 0..100 {
        for x in 0..200 {
            if bitmap.get(x, y).unwrap() != white {
                painted += 1;
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                // A ponta onde o traço começa e termina fica no vértice 0.
                if (x as f32 - at(0).0).abs() < 8.0 && (y as f32 - at(0).1).abs() < 12.0 {
                    continue;
                }
                assert!(d <= r * 0.93 + 1.5 && d >= r * (std::f32::consts::PI / 8.0).cos() - 1.5, "({x},{y}) a {d} do centro");
            }
        }
    }
    assert!(painted > 200, "o traço fechou a volta ({painted} pixels)");
    for k in 1..8 {
        let (x, y) = at(k);
        // O vértice: as retas passariam por ele; a curva passa por dentro (a 0,93 do raio).
        let (ox, oy) = (cx + (x - cx) * 0.99, cy + (y - cy) * 0.99);
        assert_eq!(bitmap.get(ox as i32, oy as i32).unwrap(), white, "quina {k}");
    }
}

/// Guarda as imagens desenhadas (o id e onde).
#[derive(Default)]
struct Images(Vec<(u64, RectF)>);

impl Canvas for Images {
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
    fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
    fn draw_image(&mut self, image: &Image, _: RectF, dest: RectF, _: f32) {
        self.0.push((image.id(), dest));
    }
}

#[test]
fn a_stroke_redraws_only_the_tiles_it_touches() {
    // Numa pintura grande, refazer a imagem inteira a cada movimento do mouse deixava
    // poucos pontos por segundo: só os blocos tocados viram imagem nova.
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("p", 1200.0, 900.0));
    let pc = ui.add(PaintCanvas::default(), form);
    ui.control_mut(pc).unwrap().set_rect(0.0, 0.0, 1100.0, 800.0);
    ui.invoke(pc, "new", &[PropValue::Int(1024), PropValue::Int(768)]).unwrap();
    ui.layout();
    let mut before = Images::default();
    ui.paint(form, &mut before);
    assert_eq!(before.0.len(), 12, "4 × 3 blocos de 256");
    let ev = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(form, ev(100.0, 100.0));
    ui.pointer_move(form, ev(120.0, 110.0));
    let mut after = Images::default();
    ui.paint(form, &mut after);
    let new: Vec<_> = after.0.iter().filter(|(id, _)| !before.0.iter().any(|(b, _)| b == id)).collect();
    assert_eq!(new.len(), 1, "só o bloco do traço: {new:?}");
    assert_eq!(new[0].1.x, 0.0);
    // Os blocos cobrem a imagem toda, com um pixel a mais para não ter emenda.
    let right = after.0.iter().map(|(_, r)| r.x + r.width).fold(0.0f32, f32::max);
    assert_eq!(right, 1024.0);
}

/// O texto com contorno (`text_outline`, `text_outline_color`): em volta das letras pretas
/// aparece a cor do contorno, e sem contorno (o padrão), não.
#[test]
fn the_text_outline_surrounds_the_letters() {
    struct Skia;
    impl aylis_core::platform::OffscreenService for Skia {
        fn render_png(&self, _: u32, _: u32, _: f32, _: Color, _: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
            None
        }
        fn render_rgba(&self, width: u32, height: u32, scale: f32, background: Color, paint: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
            aylis_skia::SkiaRenderer::new().render_rgba(width, height, scale, background, |c| paint(c))
        }
    }
    let count = |outline: f32| {
        let (mut ui, _, pc) = scene();
        ui.services_mut().text = Some(Box::new(aylis_skia::SkiaRenderer::new().text_service()));
        ui.services_mut().offscreen = Some(Box::new(Skia));
        // Fundo azul, texto preto, contorno vermelho.
        ui.set_prop(pc, "back_color", "#0000FF").unwrap();
        ui.invoke(pc, "new", &[PropValue::Int(200), PropValue::Int(100)]).unwrap();
        ui.set_prop(pc, "color", "#000000").unwrap();
        ui.set_prop(pc, "text_outline", PropValue::Float(3.0 * (outline > 0.0) as i32 as f64)).unwrap();
        ui.set_prop(pc, "text_outline_color", "#FF0000").unwrap();
        assert_eq!(ui.invoke(pc, "draw_text", &[PropValue::Int(20), PropValue::Int(20), PropValue::from("WWW")]).unwrap(), PropValue::Bool(true));
        let b = ui.get::<PaintCanvas>(pc).unwrap().bitmap();
        let (mut black, mut red) = (0, 0);
        for y in 0..100 {
            for x in 0..200 {
                let c = b.get(x, y).unwrap();
                if c.r < 60 && c.g < 60 && c.b < 60 {
                    black += 1;
                }
                if c.r > 200 && c.g < 60 && c.b < 60 {
                    red += 1;
                }
            }
        }
        (black, red)
    };
    let (black, red) = count(0.0);
    assert!(black > 20 && red == 0, "sem contorno: {black} pretos, {red} vermelhos");
    let (black, red) = count(3.0);
    assert!(black > 20 && red > black / 2, "com contorno: {black} pretos, {red} vermelhos");
}

/// O desenho fora da tela pelo Skia (o mesmo caminho dos prints).
struct SkiaOffscreen;

impl aylis_core::platform::OffscreenService for SkiaOffscreen {
    fn render_png(&self, _: u32, _: u32, _: f32, _: Color, _: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        None
    }
    fn render_rgba(&self, width: u32, height: u32, scale: f32, background: Color, paint: &mut dyn FnMut(&mut dyn Canvas)) -> Option<Vec<u8>> {
        aylis_skia::SkiaRenderer::new().render_rgba(width, height, scale, background, |c| paint(c))
    }
}

/// Uma imagem branca de `width` x `height`, com o texto do Skia, o desenho fora da tela e a
/// fonte de `font_size` (a fonte do controle passa a valer para o texto na pintura).
fn text_scene(width: i64, height: i64, font_size: f64) -> (Ui, ComponentId, ComponentId) {
    let (mut ui, form, pc) = scene();
    ui.services_mut().text = Some(Box::new(aylis_skia::SkiaRenderer::new().text_service()));
    ui.services_mut().offscreen = Some(Box::new(SkiaOffscreen));
    ui.set_prop(pc, "font_size", font_size).unwrap();
    ui.invoke(pc, "new", &[PropValue::Int(width), PropValue::Int(height)]).unwrap();
    ui.layout();
    ui.paint(form, &mut Images::default());
    (ui, form, pc)
}

/// A imagem com `text` escrito em (40, 40), na cor `color` e com o contorno pedido.
fn written(font_size: f64, text: &str, color: Color, outline: f64, outline_color: Color) -> aylis_controls::Bitmap {
    let (mut ui, _, pc) = text_scene(400, 200, font_size);
    ui.set_prop(pc, "color", color).unwrap();
    ui.set_prop(pc, "text_outline", PropValue::Float(outline)).unwrap();
    ui.set_prop(pc, "text_outline_color", outline_color).unwrap();
    let args = [PropValue::Int(40), PropValue::Int(40), PropValue::from(text)];
    assert_eq!(ui.invoke(pc, "draw_text", &args).unwrap(), PropValue::Bool(true));
    ui.get::<PaintCanvas>(pc).unwrap().bitmap().clone()
}

/// A distância de cada pixel (linha a linha) até o pixel de `letter` mais próximo, olhando
/// até `radius` pixels (além disso, infinito).
fn nearest(b: &aylis_controls::Bitmap, letter: impl Fn(Color) -> bool, radius: i32) -> Vec<f32> {
    let (w, h) = (b.width as i32, b.height as i32);
    let mut d = vec![f32::INFINITY; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if !letter(b.get(x, y).unwrap()) {
                continue;
            }
            for yy in (y - radius).max(0)..=(y + radius).min(h - 1) {
                for xx in (x - radius).max(0)..=(x + radius).min(w - 1) {
                    let dist = (((xx - x) * (xx - x) + (yy - y) * (yy - y)) as f32).sqrt();
                    let i = (yy * w + xx) as usize;
                    d[i] = d[i].min(dist);
                }
            }
        }
    }
    d
}

/// O contorno semitransparente sai numa camada só: longe da borda de fora e fora das letras,
/// todos os pixels têm o mesmo alfa (o carimbo somava as cópias em manchas mais escuras).
#[test]
fn a_translucent_outline_has_the_same_alpha_everywhere() {
    let (red, white, half_black) = (Color::rgb(255, 0, 0), Color::rgb(255, 255, 255), Color::rgba(0, 0, 0, 128));
    let plain = written(48.0, "Aylis", red, 0.0, half_black);
    let outlined = written(48.0, "Aylis", red, 6.0, half_black);
    let d = nearest(&plain, |c| c != white, 8);
    let mut full = 0;
    for y in 0..plain.height as i32 {
        for x in 0..plain.width as i32 {
            let dist = d[(y * plain.width as i32 + x) as usize];
            // Fora das letras (nem a beirada suave) e a até 4 pixels delas: o contorno cheio.
            if !(1.0..=4.0).contains(&dist) {
                continue;
            }
            full += 1;
            let c = outlined.get(x, y).unwrap();
            // Preto com alfa 128 sobre o branco: 255 × (1 − 128/255) = 127.
            for v in [c.r, c.g, c.b] {
                assert!((v as i32 - 127).abs() <= 2, "({x},{y}) a {dist} da letra: {c:?}");
            }
        }
    }
    assert!(full > 200, "pixels do contorno cheio: {full}");
}

/// A espessura é a pedida, na letra grande e na pequena: a borda de fora do contorno fica a
/// ~6 pixels da letra (nem mais grossa, nem mais fina).
#[test]
fn the_outline_has_the_requested_thickness() {
    let (red, white, black) = (Color::rgb(255, 0, 0), Color::rgb(255, 255, 255), Color::rgb(0, 0, 0));
    for size in [48.0, 12.0] {
        let plain = written(size, "Aylis", red, 0.0, black);
        let outlined = written(size, "Aylis", red, 6.0, black);
        // A letra: o pixel coberto da metade para cima (o vermelho sobre o branco).
        let d = nearest(&plain, |c| c.g < 128, 12);
        let mut farthest = 0.0f32;
        for y in 0..plain.height as i32 {
            for x in 0..plain.width as i32 {
                if plain.get(x, y).unwrap() != white {
                    continue;
                }
                let dist = d[(y * plain.width as i32 + x) as usize];
                let dark = outlined.get(x, y).unwrap().r < 128;
                if dark {
                    farthest = farthest.max(dist);
                }
                if dist <= 5.0 {
                    assert!(dark, "fonte {size}: ({x},{y}) a {dist} da letra ficou sem contorno");
                }
            }
        }
        assert!((5.0..=7.0).contains(&farthest), "fonte {size}: a borda do contorno a {farthest} pixels da letra");
    }
}

/// O emoji colorido ganha o contorno na cor pedida, em volta da silhueta dele.
#[test]
fn an_emoji_gets_the_outline_color_around_it() {
    let (black, white, blue) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255), Color::rgb(0, 0, 255));
    let plain = written(48.0, "😀", black, 0.0, blue);
    let colorful = |c: Color| c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b) > 80;
    let (w, h) = (plain.width as i32, plain.height as i32);
    let pixels = || (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)));
    if !pixels().any(|(x, y)| colorful(plain.get(x, y).unwrap())) {
        eprintln!("[aylis-skip] sem fonte de emoji colorido neste ambiente: o teste do contorno do emoji foi pulado");
        return;
    }
    let drawn: Vec<(i32, i32)> = pixels().filter(|&(x, y)| plain.get(x, y).unwrap() != white).collect();
    let (x0, x1) = (drawn.iter().map(|p| p.0).min().unwrap(), drawn.iter().map(|p| p.0).max().unwrap());
    let (y0, y1) = (drawn.iter().map(|p| p.1).min().unwrap(), drawn.iter().map(|p| p.1).max().unwrap());
    let outlined = written(48.0, "😀", black, 4.0, blue);
    let blues: Vec<(i32, i32)> = pixels()
        .filter(|&(x, y)| {
            let c = outlined.get(x, y).unwrap();
            c.b > 200 && c.r < 60 && c.g < 60
        })
        .collect();
    assert!(blues.len() > 50, "pixels na cor do contorno: {}", blues.len());
    // Em volta: dos quatro lados da figura.
    assert!(blues.iter().any(|p| p.0 < x0), "à esquerda");
    assert!(blues.iter().any(|p| p.0 > x1), "à direita");
    assert!(blues.iter().any(|p| p.1 < y0), "em cima");
    assert!(blues.iter().any(|p| p.1 > y1), "embaixo");
}

/// A caixa do texto aberta, repintada sem mudança (a piscada do cursor), desenha a prévia
/// guardada: o contorno é calculado uma vez por texto, e o confirmar usa a mesma imagem.
#[test]
fn the_open_text_box_keeps_its_outlined_preview() {
    let (mut ui, form, pc) = text_scene(400, 200, 24.0);
    ui.set_prop(pc, "tool", "text").unwrap();
    ui.set_prop(pc, "text_outline", PropValue::Float(3.0)).unwrap();
    let ev = || PointerEvent { position: PointF::new(20.0, 20.0), button: PointerButton::Primary, ..Default::default() };
    ui.pointer_down(form, ev());
    ui.pointer_up(form, ev());
    ui.text_input(form, "Abc");
    let renders = |ui: &Ui| ui.get::<PaintCanvas>(pc).unwrap().outline_renders();
    for _ in 0..5 {
        let mut canvas = Images::default();
        ui.paint(form, &mut canvas);
        assert!(!canvas.0.is_empty());
    }
    assert_eq!(renders(&ui), 1, "cinco repinturas, um contorno");
    ui.text_input(form, "d");
    for _ in 0..3 {
        ui.paint(form, &mut Images::default());
    }
    assert_eq!(renders(&ui), 2, "o texto mudou: um contorno novo, uma vez");
    let before = ui.invoke(pc, "checksum", &[]).unwrap();
    ui.key_down(form, KeyEvent { key: Key::Enter, ..Default::default() });
    assert_ne!(ui.invoke(pc, "checksum", &[]).unwrap(), before, "o texto virou pixel");
    assert_eq!(renders(&ui), 2, "o confirmar usou a prévia guardada");
}

/// A medição: o contorno de 32 pixels num texto de 3 linhas de 48 pixels. Rode em release:
/// `cargo test --release -p aylis-controls --test paint -- --ignored --nocapture measure_the_thick_outline`.
#[test]
#[ignore]
fn measure_the_thick_outline() {
    let (mut ui, _, pc) = text_scene(1600, 600, 48.0);
    ui.set_prop(pc, "text_outline", PropValue::Float(32.0)).unwrap();
    ui.set_prop(pc, "text_outline_color", Color::rgba(0, 0, 0, 160)).unwrap();
    let text = "O contorno pela distância\nsegunda linha do texto\nterceira linha, 48 pixels";
    let mut best = f64::INFINITY;
    for run in 1..=5 {
        let start = std::time::Instant::now();
        let args = [PropValue::Int(40), PropValue::Int(40), PropValue::from(text)];
        assert_eq!(ui.invoke(pc, "draw_text", &args).unwrap(), PropValue::Bool(true));
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        best = best.min(ms);
        println!("rodada {run}: {ms:.1} ms");
    }
    println!("contorno de 32 px, 3 linhas de 48 px: {best:.1} ms (a melhor de 5)");
}

fn set_tool(ui: &mut Ui, pc: ComponentId, tool: &str) {
    ui.set_prop(pc, "tool", tool).unwrap();
}

fn press(x: f32, y: f32) -> PointerEvent {
    PointerEvent { position: PointF::new(x, y), button: PointerButton::Primary, ..Default::default() }
}

fn checksum(ui: &mut Ui, pc: ComponentId) -> PropValue {
    ui.invoke(pc, "checksum", &[]).unwrap()
}

#[test]
fn escape_gives_up_the_shape_and_keeps_the_redo() {
    let (mut ui, form, pc) = scene();
    set_tool(&mut ui, pc, "rectangle");
    drag(&mut ui, form, (10.0, 10.0), (50.0, 50.0), PointerButton::Primary);
    ui.invoke(pc, "undo", &[]).unwrap();
    let blank = checksum(&mut ui, pc);
    for tool in ["line", "rectangle", "ellipse", "arrow"] {
        set_tool(&mut ui, pc, tool);
        ui.pointer_down(form, press(20.0, 20.0));
        ui.pointer_move(form, press(80.0, 60.0));
        ui.key_down(form, KeyEvent { key: Key::Escape, ..Default::default() });
        ui.pointer_move(form, press(90.0, 70.0));
        ui.pointer_up(form, press(90.0, 70.0));
        assert_eq!(checksum(&mut ui, pc), blank, "{tool}");
        assert!(ui.get::<PaintCanvas>(pc).unwrap().can_redo(), "{tool}: o refazer continua");
    }
    // A alça da borda também: o tamanho fica.
    ui.control_mut(pc).unwrap().set_rect(0.0, 0.0, 212.0, 112.0);
    ui.pointer_down(form, press(203.0, 103.0));
    ui.pointer_move(form, press(260.0, 140.0));
    ui.key_down(form, KeyEvent { key: Key::Escape, ..Default::default() });
    ui.pointer_up(form, press(260.0, 140.0));
    assert_eq!(checksum(&mut ui, pc), blank);
    assert_eq!(ui.invoke(pc, "redo", &[]).unwrap(), PropValue::Bool(true));
    assert_ne!(checksum(&mut ui, pc), blank);
}

/// Desfazer e refazer tudo passa pelos mesmos pixels, com todas as operações (traço, forma,
/// balde, seleção movida, tamanho, imagem nova).
#[test]
fn undo_and_redo_go_through_the_same_images() {
    let (mut ui, form, pc) = scene();
    let mut seen = vec![checksum(&mut ui, pc)];
    let steps: [&dyn Fn(&mut Ui); 7] = [
        &|ui| {
            set_tool(ui, pc, "brush");
            drag(ui, form, (5.0, 5.0), (150.0, 80.0), PointerButton::Primary);
        },
        &|ui| {
            set_tool(ui, pc, "ellipse");
            drag(ui, form, (60.0, 20.0), (120.0, 70.0), PointerButton::Primary);
        },
        &|ui| {
            set_tool(ui, pc, "fill");
            ui.pointer_down(form, press(90.0, 30.0));
            ui.pointer_up(form, press(90.0, 30.0));
        },
        &|ui| {
            set_tool(ui, pc, "select");
            drag(ui, form, (55.0, 15.0), (100.0, 60.0), PointerButton::Primary);
            drag(ui, form, (70.0, 30.0), (120.0, 50.0), PointerButton::Primary);
            ui.invoke(pc, "deselect", &[]).unwrap();
        },
        &|ui| {
            ui.invoke(pc, "resize", &[PropValue::Int(130), PropValue::Int(150)]).unwrap();
        },
        &|ui| {
            ui.set_prop(pc, "back_color", "#336699").unwrap();
            ui.invoke(pc, "new", &[PropValue::Int(70), PropValue::Int(65)]).unwrap();
        },
        &|ui| {
            set_tool(ui, pc, "pencil");
            drag(ui, form, (2.0, 2.0), (60.0, 60.0), PointerButton::Primary);
        },
    ];
    for step in steps {
        step(&mut ui);
        ui.layout();
        let now = checksum(&mut ui, pc);
        assert_ne!(seen.last(), Some(&now));
        seen.push(now);
    }
    for _ in 0..2 {
        for expected in seen.iter().rev().skip(1) {
            assert_eq!(ui.invoke(pc, "undo", &[]).unwrap(), PropValue::Bool(true));
            assert_eq!(checksum(&mut ui, pc), *expected);
        }
        for expected in &seen[1..] {
            assert_eq!(ui.invoke(pc, "redo", &[]).unwrap(), PropValue::Bool(true));
            assert_eq!(checksum(&mut ui, pc), *expected);
        }
    }
}

/// 25 traços numa imagem 4K: antes, 20 cópias inteiras (663 MB); agora, só os blocos mudados.
#[test]
fn the_undo_of_a_4k_image_keeps_only_what_changed() {
    let (mut ui, form, pc) = scene();
    ui.invoke(pc, "new", &[PropValue::Int(3840), PropValue::Int(2160)]).unwrap();
    ui.layout();
    set_tool(&mut ui, pc, "brush");
    for i in 0..25 {
        drag(&mut ui, form, (10.0, 10.0 + i as f32 * 10.0), (380.0, 280.0), PointerButton::Primary);
    }
    let canvas = ui.get::<PaintCanvas>(pc).unwrap();
    println!("desfazer de 20 traços em 4K: {:.2} MB (antes: 663 MB)", canvas.history_bytes() as f64 / 1e6);
    assert!(canvas.history_bytes() < 10_000_000, "{}", canvas.history_bytes());
    let mut count = 0;
    while ui.invoke(pc, "undo", &[]).unwrap() == PropValue::Bool(true) {
        count += 1;
    }
    assert_eq!(count, 20, "o limite de passos");
}

#[test]
fn the_shape_preview_is_kept_between_frames() {
    let (mut ui, form, pc) = scene();
    set_tool(&mut ui, pc, "ellipse");
    ui.pointer_down(form, press(20.0, 20.0));
    ui.pointer_move(form, press(80.0, 60.0));
    let paint = |ui: &mut Ui| {
        let mut canvas = pages::RecordingCanvas::new(None);
        ui.paint(form, &mut canvas);
        canvas.ops.iter().filter(|op| matches!(op, pages::Op::Image { .. })).count()
    };
    let images = paint(&mut ui);
    assert_eq!(paint(&mut ui), images);
    assert_eq!(paint(&mut ui), images);
    assert_eq!(ui.get::<PaintCanvas>(pc).unwrap().shape_renders(), 1);
    ui.pointer_move(form, press(90.0, 60.0));
    assert_eq!(paint(&mut ui), images);
    assert_eq!(ui.get::<PaintCanvas>(pc).unwrap().shape_renders(), 2);
}

#[test]
fn ctrl_wheel_and_pinch_zoom_around_the_pointer_when_zoomable() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("p", 400.0, 300.0));
    let mut host = aylis_controls::ScrollBox::default();
    host.both = true;
    let scroll = ui.add(host, form);
    ui.control_mut(scroll).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    let pc = ui.add(PaintCanvas::default(), scroll);
    ui.invoke(pc, "new", &[PropValue::Int(800), PropValue::Int(600)]).unwrap();
    ui.layout();
    let wheel = |ui: &mut Ui, up: f32, ctrl: bool| {
        ui.wheel(form, WheelEvent { position: PointF::new(200.0, 150.0), delta: PointF::new(0.0, up), modifiers: Modifiers { ctrl, ..Default::default() }, ..Default::default() });
        ui.process_posted();
        ui.layout();
    };
    let zoom = |ui: &Ui| ui.get_prop(pc, "zoom").unwrap().to_f64().unwrap();
    wheel(&mut ui, 100.0, true);
    assert_eq!(zoom(&ui), 1.0, "nasce desligado");
    ui.set_prop(scroll, "scroll_position", 0.0).unwrap();
    ui.set_prop(pc, "zoomable", true).unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = seen.clone();
    ui.on(pc, "on_zoom_change", move |_, _, args| log.borrow_mut().push(args.clone()));
    // O pixel da imagem debaixo do ponteiro.
    let under = |ui: &Ui| {
        let z = zoom(ui) as f32;
        let at = |name: &str| ui.get_prop(scroll, name).unwrap().to_f32().unwrap();
        ((200.0 + at("scroll_x")) / z, (150.0 + at("scroll_position")) / z)
    };
    let before = under(&ui);
    for _ in 0..5 {
        wheel(&mut ui, 100.0, true);
    }
    assert!((zoom(&ui) - 1.1f64.powi(5)).abs() < 1e-3, "{}", zoom(&ui));
    let after = under(&ui);
    assert!((before.0 - after.0).abs() < 1.5 && (before.1 - after.1).abs() < 1.5, "{before:?} {after:?}");
    assert_eq!(seen.borrow().len(), 5);
    // A pinça.
    ui.gesture(form, GestureEvent { phase: GesturePhase::Update, center: PointF::new(100.0, 100.0), scale: 2.0, delta_scale: 2.0, ..Default::default() });
    assert!((zoom(&ui) - 2.0 * 1.1f64.powi(5)).abs() < 1e-3, "{}", zoom(&ui));
    // A roda sem o Ctrl continua rolando a caixa.
    let z = zoom(&ui);
    wheel(&mut ui, -100.0, false);
    assert_eq!(zoom(&ui), z);
}
