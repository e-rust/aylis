//! O texto da direita para a esquerda (hebraico, árabe) com o Skia e o Direct2D: a primeira letra
//! sai na ponta direita nos dois, e o cursor, o clique, as setas e a seleção do `Edit`, do `Memo`,
//! do `RichEditor` e do `ComboBox` seguem o desenho. O texto comum não pergunta nada a mais ao
//! serviço de texto.
#![cfg(windows)]

use std::cell::Cell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

const W: u32 = 260;
const H: u32 = 80;

fn style() -> TextStyle {
    let mut s = TextStyle::default();
    s.font.size = 40.0;
    s.color = Color::BLACK;
    s
}

/// O meio da tinta entre as linhas `top` e `bottom`, em colunas.
fn ink_center(px: &[u8], top: u32, bottom: u32) -> f32 {
    let (mut sum, mut count) = (0.0, 0.0);
    for y in top..bottom {
        for x in 0..W {
            if px[((y * W + x) * 4) as usize] < 100 {
                sum += x as f32;
                count += 1.0;
            }
        }
    }
    assert!(count > 0.0, "nenhuma tinta entre {top} e {bottom}");
    sum / count
}

fn paint(c: &mut dyn Canvas, text: &str) {
    c.draw_text(text, RectF::new(10.0, 0.0, W as f32 - 20.0, H as f32), &style());
}

/// Só a primeira letra tem tinta numa faixa (a perna do shin entre os yod; o alto do lam entre os
/// beh): ela fica à direita do meio do texto nos dois renderizadores.
#[test]
fn the_first_letter_is_painted_at_the_right_end() {
    let d2d = aylis_d2d::D2dRenderer::new().unwrap();
    let skia = aylis_skia::SkiaRenderer::new();
    for (name, text) in [("hebraico", "שיייי"), ("árabe", "لبببب")] {
        for renderer in ["Direct2D", "Skia"] {
            let mut width = 0.0;
            let draw = |c: &mut dyn Canvas, w: &mut f32| {
                *w = c.measure_text(text, &style()).width;
                paint(c, text);
            };
            let px = if renderer == "Skia" {
                skia.render_rgba(W, H, 1.0, Color::WHITE, |c| draw(c, &mut width)).unwrap()
            } else {
                d2d.render_rgba(W, H, 1.0, Color::WHITE, |c| draw(c, &mut width)).unwrap()
            };
            let rows: Vec<u32> = (0..H).filter(|y| (0..W).any(|x| px[((y * W + x) * 4) as usize] < 100)).collect();
            let (top, bottom) = (rows[0], *rows.last().unwrap() + 1);
            let span = bottom - top;
            // Hebraico: o pé das letras; árabe: o alto.
            let first = if name == "hebraico" { ink_center(&px, bottom - span / 6, bottom) } else { ink_center(&px, top, top + span / 6) };
            println!("{renderer}, {name}: a 1a letra em {first:.0}, o texto de 10 a {:.0}", 10.0 + width);
            assert!(first > 10.0 + width / 2.0, "{renderer}, {name}: {first} de {width}");
        }
    }
}

/// Os dois renderizadores do Windows, com o mesmo teste em cada um.
enum Renderer {
    Direct2D(aylis_d2d::D2dRenderer),
    Skia(aylis_skia::SkiaRenderer),
}

const FW: u32 = 600;
const FH: u32 = 160;

impl Renderer {
    fn both() -> [Self; 2] {
        [Self::Direct2D(aylis_d2d::D2dRenderer::new().unwrap()), Self::Skia(aylis_skia::SkiaRenderer::new())]
    }
    fn name(&self) -> &'static str {
        match self {
            Self::Direct2D(_) => "Direct2D",
            Self::Skia(_) => "Skia",
        }
    }
    fn service(&self) -> Box<dyn TextService> {
        match self {
            Self::Direct2D(r) => Box::new(r.text_service()),
            Self::Skia(r) => Box::new(r.text_service()),
        }
    }
    fn draw(&self, mut paint: impl FnMut(&mut dyn Canvas)) -> Vec<u8> {
        match self {
            Self::Direct2D(r) => r.render_rgba(FW, FH, 1.0, Color::WHITE, |c| paint(c)).unwrap(),
            Self::Skia(r) => r.render_rgba(FW, FH, 1.0, Color::WHITE, |c| paint(c)).unwrap(),
        }
    }
}

/// Um form com um campo da classe `class` e o texto em `prop`, com o foco e já pintado.
struct Field<'a> {
    renderer: &'a Renderer,
    ui: Ui,
    form: ComponentId,
    id: ComponentId,
}

impl<'a> Field<'a> {
    fn new(renderer: &'a Renderer, class: &str, prop: &str, text: &str) -> Self {
        Self::with(renderer, renderer.service(), class, prop, text, &[])
    }

    fn with(renderer: &'a Renderer, service: Box<dyn TextService>, class: &str, prop: &str, text: &str, more: &[(&str, PropValue)]) -> Self {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        ui.services_mut().text = Some(service);
        let form = ui.add_root(Form::new("teste", FW as f64 as f32, FH as f32));
        ui.show(form).unwrap();
        let id = ui.create(class, Some(form)).unwrap();
        ui.control_mut(id).unwrap().set_rect(10.0, 10.0, 560.0, 140.0);
        ui.set_prop(id, "font_size", 28.0).unwrap();
        for (name, value) in more {
            ui.set_prop(id, name, value.clone()).unwrap();
        }
        ui.set_prop(id, prop, text).unwrap();
        ui.layout();
        ui.set_focus(id);
        let mut field = Self { renderer, ui, form, id };
        field.paint();
        field
    }

    fn paint(&mut self) -> Vec<u8> {
        let (ui, form) = (&mut self.ui, self.form);
        self.renderer.draw(|c| ui.paint(form, c))
    }

    fn press(&mut self, key: Key, shift: bool, ctrl: bool) {
        self.ui.key_down(self.form, KeyEvent { key, modifiers: Modifiers { shift, ctrl, ..Default::default() }, ..Default::default() });
        self.paint();
    }

    /// O x do cursor, no form.
    fn caret(&self) -> f32 {
        self.ui.text_caret_rect(self.id).unwrap().x
    }

    fn caret_y(&self) -> f32 {
        let r = self.ui.text_caret_rect(self.id).unwrap();
        r.y + r.height / 2.0
    }

    fn click(&mut self, x: f32, y: f32) {
        // O tempo anda: dois cliques perto não viram um duplo.
        let now = self.ui.time() + 5.0;
        self.ui.set_time(now);
        let event = PointerEvent { position: PointF::new(x, y), ..Default::default() };
        self.ui.pointer_down(self.form, event.clone());
        self.ui.pointer_up(self.form, event);
        self.paint();
    }

    /// O x do cursor em cada índice do texto, andando no próprio texto (e não na tela).
    fn stops(&mut self, count: usize) -> Vec<f32> {
        (0..=count)
            .map(|i| {
                self.ui.set_prop(self.id, "sel_start", i as i64).unwrap();
                self.ui.set_prop(self.id, "sel_length", 0i64).unwrap();
                self.paint();
                self.caret()
            })
            .collect()
    }

    fn index(&self) -> i64 {
        match self.ui.get_prop(self.id, "sel_start").unwrap() {
            PropValue::Int(i) => i,
            other => panic!("{other:?}"),
        }
    }

    /// As faixas de colunas pintadas como seleção na altura `y`: o que muda na tela com ela.
    fn selected(&mut self, start: usize, length: usize, y: u32) -> Vec<(u32, u32)> {
        let mut shot = |length: usize| {
            self.ui.set_prop(self.id, "sel_start", start as i64).unwrap();
            self.ui.set_prop(self.id, "sel_length", length as i64).unwrap();
            self.paint()
        };
        let (plain, selected) = (shot(0), shot(length));
        let mut out: Vec<(u32, u32)> = Vec::new();
        for x in 0..FW {
            let at = ((y * FW + x) * 4) as usize;
            if plain[at..at + 3] != selected[at..at + 3] {
                match out.last_mut() {
                    // Uma falha estreita é uma letra na cor do texto, que não muda.
                    Some(run) if x - run.1 <= 5 => run.1 = x,
                    _ => out.push((x, x)),
                }
            }
        }
        // A coluna do cursor.
        out.retain(|(a, b)| b - a > 3);
        out
    }
}

/// Os lugares por onde uma seta passa até não sair mais do lugar.
fn walk(field: &mut Field<'_>, key: Key) -> Vec<f32> {
    let mut xs = vec![field.caret()];
    loop {
        field.press(key, false, false);
        let x = field.caret();
        if (x - xs.last().unwrap()).abs() < 0.01 {
            return xs;
        }
        xs.push(x);
        assert!(xs.len() < 60, "a seta não para: {xs:?}");
    }
}

fn descending(xs: &[f32]) -> bool {
    xs.windows(2).all(|w| w[1] < w[0])
}

/// O cursor conta da direita, e a primeira letra pintada fica entre os dois primeiros lugares dele.
#[test]
fn the_caret_of_an_edit_follows_the_painted_letters() {
    for renderer in Renderer::both() {
        for (name, text) in [("hebraico", "שיייי"), ("árabe", "لبببب")] {
            let what = format!("{}, {name}", renderer.name());
            let mut f = Field::new(&renderer, "Edit", "text", text);
            let stops = f.stops(5);
            assert!(descending(&stops), "{what}: {stops:?}");
            f.ui.set_focus(f.id);
            // Sem o foco do cursor na conta: a tinta com o cursor no fim, longe da primeira letra.
            f.press(Key::End, false, false);
            let px = f.paint();
            let dark = |x: u32, y: u32| px[((y * FW + x) * 4) as usize] < 110;
            let (from, to) = (stops[5] as u32 + 4, stops[0] as u32 + 1);
            let middle = f.caret_y() as u32;
            let rows: Vec<u32> = (middle - 24..middle + 24).filter(|&y| (from..to).any(|x| dark(x, y))).collect();
            let (top, bottom) = (rows[0], *rows.last().unwrap() + 1);
            let band = if name == "hebraico" { bottom - (bottom - top) / 6..bottom } else { top..top + (bottom - top) / 6 };
            let ink: Vec<u32> = band.flat_map(|y| (from..to).filter(move |&x| dark(x, y)).collect::<Vec<_>>()).collect();
            let center = ink.iter().sum::<u32>() as f32 / ink.len() as f32;
            assert!(center > stops[1] && center < stops[0], "{what}: a tinta em {center}, o cursor em {stops:?}");
        }
    }
}

/// Hebraico, árabe ligado, os dois com latino e números: clicar na metade em que a letra começa
/// põe o cursor antes dela, e na outra metade, depois.
#[test]
fn a_click_lands_on_the_letter_under_the_mouse() {
    let cases = ["שלום עולם", "مرحبا بالعالم", "abc שלום 12.5 def", "سعر 250 ريال fim", "لا سلام"];
    for renderer in Renderer::both() {
        for (class, prop) in [("Edit", "text"), ("Memo", "text")] {
            for text in cases {
                let mut f = Field::new(&renderer, class, prop, text);
                let y = f.caret_y();
                let count = text.chars().count();
                let service = f.ui.bidi_line(text, &TextStyle { font: f.ui.font_of(f.id), ..Default::default() }, 0).unwrap();
                f.stops(0);
                let origin = f.caret() - service.x_of(0);
                for (range, at) in service.boxes() {
                    let quarter = (at.right - at.left) / 4.0;
                    let (begin, end) = if at.rtl { (at.right - quarter, at.left + quarter) } else { (at.left + quarter, at.right - quarter) };
                    for (x, wanted) in [(begin, range.start), (end, range.end)] {
                        f.click(origin + x, y);
                        assert_eq!(f.index(), wanted as i64, "{}, {class}, {text}: {range:?} em {x}", renderer.name());
                    }
                }
                assert_eq!(service.boxes().last().unwrap().0.end, count);
            }
        }
    }
}

/// O texto misturado: os números dentro do hebraico correm da esquerda para a direita.
#[test]
fn numbers_inside_hebrew_run_left_to_right() {
    for renderer in Renderer::both() {
        // Na tela: `abc לקש 123 ריחמ def`.
        let text = "abc מחיר 123 שקל def";
        let mut f = Field::new(&renderer, "Edit", "text", text);
        let x = f.stops(text.chars().count());
        let what = format!("{}: {x:?}", renderer.name());
        assert!(x[0] < x[1] && x[1] < x[2] && x[2] < x[3], "{what}");
        // `מחיר` conta da direita, à direita do número; `שקל`, à esquerda dele.
        assert!(descending(&x[4..8]), "{what}");
        assert!(x[9] < x[10] && x[10] < x[11] && x[11] < x[7], "{what}");
        assert!(descending(&x[13..16]) && x[13] <= x[9] + 0.5, "{what}");
        assert!(x[17] > x[4] && x[18] > x[17], "{what}");
    }
}

#[test]
fn the_arrows_walk_the_screen_in_both_directions() {
    for renderer in Renderer::both() {
        for (class, prop) in [("Edit", "text"), ("Memo", "text"), ("RichEditor", "html")] {
            for text in ["שלום עולם", "مرحبا", "abc שלום 123 def"] {
                let mut f = Field::new(&renderer, class, prop, text);
                let what = format!("{}, {class}, {text}", renderer.name());
                f.press(Key::Home, false, false);
                let start = f.caret();
                let rtl = !text.starts_with('a');
                let there = walk(&mut f, if rtl { Key::Left } else { Key::Right });
                let mut back = walk(&mut f, if rtl { Key::Right } else { Key::Left });
                assert!((there[0] - start).abs() < 0.01);
                assert!(there.len() >= text.chars().count() - 1, "{what}: {there:?}");
                assert!(there.windows(2).all(|w| (w[1] < w[0]) == rtl), "{what}: {there:?}");
                back.reverse();
                assert!(back.iter().zip(&there).all(|(a, b)| (a - b).abs() < 0.01), "{what}: {there:?} {back:?}");
            }
        }
    }
}

/// Com a seleção, a seta sem o Shift vai para a ponta do lado dela; com o Ctrl, anda por palavra
/// para o lado dela.
#[test]
fn the_arrows_leave_a_selection_and_jump_words_to_their_side() {
    for renderer in Renderer::both() {
        for class in ["Edit", "Memo"] {
            let mut f = Field::new(&renderer, class, "text", "שלום עולם");
            f.press(Key::Home, false, false);
            f.press(Key::Left, true, false);
            f.press(Key::Left, true, false);
            assert_eq!(f.ui.get_prop(f.id, "sel_text").unwrap(), PropValue::String("של".into()), "{class}");
            f.press(Key::Left, false, false);
            assert_eq!(f.index(), 2, "{class}");
            f.press(Key::Left, true, false);
            f.press(Key::Right, false, false);
            assert_eq!(f.index(), 2, "{class}");
            f.press(Key::Home, false, false);
            f.press(Key::Left, false, true);
            assert_eq!(f.index(), 5, "{class}");
            f.press(Key::Right, false, true);
            assert_eq!(f.index(), 0, "{class}");
        }
    }
}

/// Um trecho seguido do texto que cruza a divisa das direções aparece em dois lugares, e só neles.
#[test]
fn a_selection_across_the_two_directions_is_painted_in_two_places() {
    for renderer in Renderer::both() {
        for class in ["Edit", "Memo"] {
            let text = "abcd שלום";
            let mut f = Field::new(&renderer, class, "text", text);
            let x = f.stops(text.chars().count());
            let y = (f.caret_y() - 14.0) as u32;
            // `cd ` e as duas primeiras letras do hebraico.
            let runs = f.selected(2, 5, y);
            let wanted = [(x[2], x[9]), (x[7], x[5])];
            assert_eq!(runs.len(), 2, "{}, {class}: {runs:?} {wanted:?}", renderer.name());
            for (run, want) in runs.iter().zip(wanted) {
                assert!((run.0 as f32 - want.0).abs() <= 2.0 && (run.1 as f32 + 1.0 - want.1).abs() <= 2.0, "{}, {class}: {runs:?} {wanted:?}", renderer.name());
            }
            // Só o hebraico: um lugar.
            assert_eq!(f.selected(5, 4, y).len(), 1);
        }
    }
}

/// O arrasto do mouse seleciona as letras por onde passou.
#[test]
fn dragging_selects_the_letters_under_the_mouse() {
    for renderer in Renderer::both() {
        for class in ["Edit", "Memo"] {
            let mut f = Field::new(&renderer, class, "text", "مرحبا");
            let x = f.stops(5);
            let y = f.caret_y();
            let at = |x: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };
            f.ui.pointer_down(f.form, at(x[0] - 1.0));
            f.ui.pointer_move(f.form, at(x[3] + 1.0));
            f.ui.pointer_up(f.form, at(x[3] + 1.0));
            assert_eq!(f.ui.get_prop(f.id, "sel_text").unwrap(), PropValue::String("مرح".into()), "{}, {class}", renderer.name());
        }
    }
}

/// A ligadura do lam com o alef é um desenho só: o cursor para no meio dela.
#[test]
fn the_caret_stops_inside_a_ligature() {
    for renderer in Renderer::both() {
        let mut f = Field::new(&renderer, "Edit", "text", "بلاد");
        let x = f.stops(4);
        assert!(descending(&x), "{}: {x:?}", renderer.name());
        // O acento (haraca, niqqud) anda com a letra dele.
        let mut f = Field::new(&renderer, "Edit", "text", "שָׁלוֹם");
        f.press(Key::Home, false, false);
        assert_eq!(walk(&mut f, Key::Left).len(), 5, "{}", renderer.name());
    }
}

/// No Memo: a seta passa da ponta para a linha vizinha, a tabulação conta como quatro espaços, e o
/// `text_rects` dá os dois lugares.
#[test]
fn the_memo_walks_between_lines_and_answers_the_rects() {
    for renderer in Renderer::both() {
        let mut f = Field::new(&renderer, "Memo", "text", "שלום\n\tab עולם\nfim");
        f.press(Key::Home, false, true);
        for _ in 0..4 {
            f.press(Key::Left, false, false);
        }
        assert_eq!(f.index(), 4, "{}", renderer.name());
        f.press(Key::Left, false, false);
        assert_eq!(f.index(), 5);
        f.press(Key::Left, false, false);
        assert_eq!(f.index(), 4);
        let memo = f.ui.get::<Memo>(f.id).unwrap();
        let tab = memo.char_rect(&f.ui, 5).unwrap();
        let space = memo.char_rect(&f.ui, 8).unwrap();
        assert!((tab.width - space.width * 4.0).abs() < 1.0, "{}: {tab:?} {space:?}", renderer.name());
        // `b ` e `עו`.
        let rects = memo.text_rects(&f.ui, 7, 11);
        assert_eq!(rects.len(), 2, "{}: {rects:?}", renderer.name());
        assert!(rects[0].left + rects[0].width < rects[1].left);
    }
}

/// No RichEditor, os trechos de formatos diferentes ficam na ordem da tela: a primeira palavra
/// em hebraico à direita da que está em negrito, e o cursor junto.
#[test]
fn the_rich_editor_orders_the_formats_on_the_screen() {
    for renderer in Renderer::both() {
        let mut f = Field::new(&renderer, "RichEditor", "html", "<p>שלום <b>עולם</b> טוב</p>");
        f.press(Key::Home, false, false);
        let xs = walk(&mut f, Key::Left);
        assert_eq!(xs.len(), 14, "{}: {xs:?}", renderer.name());
        assert!(descending(&xs));
        // O clique no meio da segunda palavra e o que é digitado ali.
        let y = f.caret_y();
        f.click((xs[7] + xs[7]) / 2.0, y);
        f.ui.text_input(f.form, "ש");
        f.paint();
        assert_eq!(f.ui.get_prop(f.id, "html").unwrap(), PropValue::String("שלום <b>עושלם</b> טוב".into()), "{}", renderer.name());
        // Alinhado à direita, a linha encosta na direita e o cursor vai junto.
        let mut left = Field::new(&renderer, "RichEditor", "html", "<p>abc שלום</p>");
        let mut right = Field::new(&renderer, "RichEditor", "html", "<p style=\"text-align: right\">abc שלום</p>");
        left.press(Key::Home, false, false);
        right.press(Key::Home, false, false);
        let (a, b) = (walk(&mut left, Key::Right), walk(&mut right, Key::Right));
        assert_eq!(a.len(), b.len());
        assert!(b.last().unwrap() > &540.0 && (b[0] - a[0]) > 200.0, "{}: {a:?} {b:?}", renderer.name());
    }
}

/// O ComboBox que digita usa o mesmo campo.
#[test]
fn the_combo_box_follows_the_same_caret() {
    for renderer in Renderer::both() {
        let mut f = Field::with(&renderer, renderer.service(), "ComboBox", "value", "שלום", &[("free_text", true.into())]);
        f.press(Key::Home, false, false);
        let home = f.caret();
        f.press(Key::Left, false, false);
        let one = f.caret();
        f.press(Key::End, false, false);
        assert!(home > one && one > f.caret(), "{}: {home} {one} {}", renderer.name(), f.caret());
    }
}

/// Um serviço que conta quantas vezes pediram as caixas das letras.
struct Counting(Box<dyn TextService>, Rc<Cell<usize>>);

impl TextService for Counting {
    fn measure(&self, text: &str, style: &TextStyle, max_width: Option<f32>) -> SizeF {
        self.0.measure(text, style, max_width)
    }
    fn grapheme_boxes(&self, text: &str, style: &TextStyle, ranges: &[std::ops::Range<usize>]) -> Option<Vec<bidi::CharBox>> {
        self.1.set(self.1.get() + 1);
        self.0.grapheme_boxes(text, style, ranges)
    }
}

/// O texto da esquerda para a direita não pergunta nada; o hebraico, uma vez por texto, e não a
/// cada quadro.
#[test]
fn plain_text_never_asks_for_the_boxes() {
    let renderer = Renderer::Skia(aylis_skia::SkiaRenderer::new());
    for (class, prop) in [("Edit", "text"), ("Memo", "text"), ("RichEditor", "html")] {
        for (text, asked) in [("ação €12 日本 👨‍👩‍👧 fim", false), ("שלום", true)] {
            let count = Rc::new(Cell::new(0));
            let mut f = Field::with(&renderer, Box::new(Counting(renderer.service(), count.clone())), class, prop, text, &[]);
            f.press(Key::Home, false, false);
            for key in [Key::Right, Key::Left, Key::End] {
                f.press(key, true, false);
            }
            let y = f.caret_y();
            f.click(60.0, y);
            for _ in 0..5 {
                f.paint();
            }
            assert_eq!(count.get(), usize::from(asked), "{class}, {text}");
            f.ui.text_input(f.form, "a");
            f.paint();
            assert!(count.get() <= if asked { 3 } else { 0 }, "{class}, {text}: {}", count.get());
        }
    }
}

/// Uma linha comprida em hebraico: quanto custa perguntar o lugar das letras.
#[test]
#[ignore = "mede, não confere: rode com --ignored --nocapture"]
fn measure_a_long_hebrew_line() {
    for renderer in Renderer::both() {
        let mut ui = Ui::new();
        ui.services_mut().text = Some(renderer.service());
        // A primeira abre as fontes.
        ui.bidi_line("שלום 1", &TextStyle::default(), 0);
        for words in [5, 20, 60, 180] {
            let text = "שלום עולם 123 ".repeat(words);
            let t = std::time::Instant::now();
            let line = ui.bidi_line(&text, &TextStyle::default(), 0);
            println!("{}: {} caracteres em {:.1} ms ({})", renderer.name(), text.chars().count(), t.elapsed().as_secs_f64() * 1000.0, line.is_some());
        }
    }
}
