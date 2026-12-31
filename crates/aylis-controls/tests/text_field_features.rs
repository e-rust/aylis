//! Os recursos dos campos de texto: as sugestões por gatilho no `Memo` comum, os destaques
//! pelo tema e as `highlight_words`, o `suggestions_open`, o colar que o app decide (o
//! `on_paste` antes de colar, os atalhos antigos e os métodos `cut`/`copy`/`paste`) e o
//! `BlockEditor` (texto com cartões entre os parágrafos).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

/// Guarda o texto (com a cor e o peso), os retângulos preenchidos e as linhas desenhadas.
#[derive(Default)]
struct Record {
    texts: Vec<(String, RectF, Color, FontWeight)>,
    fonts: Vec<(String, FontSpec)>,
    fills: Vec<(RectF, Color)>,
    lines: Vec<(PointF, PointF)>,
    at: PointF,
    saved: Vec<PointF>,
}

impl Canvas for Record {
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
    fn fill_rect(&mut self, rect: RectF, _: f32, brush: &Brush) {
        if let Brush::Solid(c) = brush {
            self.fills.push((rect.offset(self.at.x, self.at.y), *c));
        }
    }
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, a: PointF, b: PointF, _: &Stroke) {
        self.lines.push((PointF::new(a.x + self.at.x, a.y + self.at.y), PointF::new(b.x + self.at.x, b.y + self.at.y)));
    }
    fn draw_text(&mut self, text: &str, rect: RectF, style: &TextStyle) {
        self.fonts.push((text.to_string(), style.font.clone()));
        self.texts.push((text.to_string(), rect.offset(self.at.x, self.at.y), style.color, style.font.weight));
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("x", 600.0, 400.0));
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

fn key(ui: &mut Ui, form: ComponentId, key: Key, modifiers: Modifiers) {
    let event = KeyEvent { key, modifiers, ..Default::default() };
    ui.key_down(form, event);
    ui.key_up(form, event);
    ui.process_events();
}

fn plain() -> Modifiers {
    Modifiers::default()
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, ..Default::default() }
}

fn shift() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

fn type_text(ui: &mut Ui, form: ComponentId, text: &str) {
    for c in text.chars() {
        ui.text_input(form, &c.to_string());
    }
    ui.process_events();
}

fn memo_in(ui: &mut Ui, form: ComponentId, text: &str) -> ComponentId {
    let memo = ui.add(Memo::new(text), form);
    if let Some(cb) = ui.control_mut(memo) {
        cb.set_rect(10.0, 10.0, 400.0, 200.0);
    }
    ui.layout();
    ui.set_focus(memo);
    memo
}

fn text_of(ui: &Ui, id: ComponentId) -> String {
    match ui.get_prop(id, "text").unwrap() {
        PropValue::String(s) => s,
        other => panic!("texto: {other:?}"),
    }
}

// ---------------------------------------------------------------- 1. o gatilho das sugestões

#[test]
fn a_trigger_at_a_word_start_asks_for_suggestions_and_the_pick_is_reported() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "");
    ui.set_prop(memo, "suggest_triggers", "@#").unwrap();
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let a = asked.clone();
    ui.on(memo, "on_suggest", move |_, _, args| a.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let picked = Rc::new(RefCell::new(None::<SuggestionPick>));
    let p = picked.clone();
    ui.on(memo, "on_suggestion_pick", move |_, _, args| *p.borrow_mut() = SuggestionPick::from_args(args));
    // O `@` de um e-mail não pede.
    type_text(&mut ui, form, "ana@x ");
    assert!(asked.borrow().is_empty(), "no meio da palavra não pede: {:?}", asked.borrow());
    type_text(&mut ui, form, "oi @an");
    assert_eq!(*asked.borrow(), ["@", "@a", "@an"], "o trecho do gatilho até o cursor, a cada mudança");
    // O app responde; a lista já vem filtrada pelo que foi digitado depois do gatilho.
    let items = r#"[{"label":"ana"},{"label":"bruno"},{"label":"anabela"}]"#;
    ui.invoke(memo, "show_suggestions", &[PropValue::from(items), PropValue::Int(-1)]).unwrap();
    assert_eq!(ui.get_prop(memo, "suggestions_open").unwrap(), PropValue::Bool(true));
    assert!(ui.set_prop(memo, "suggestions_open", false).is_err(), "só de leitura");
    let shown = |ui: &Ui| ui.get::<Memo>(memo).unwrap().visible_suggestions().iter().map(|s| s.label.clone()).collect::<Vec<_>>();
    assert_eq!(shown(&ui), ["ana", "anabela"]);
    // A lista acompanha o digitado fora do modo código.
    type_text(&mut ui, form, "ab");
    assert_eq!(shown(&ui), ["anabela"]);
    key(&mut ui, form, Key::Enter, plain());
    assert_eq!(text_of(&ui, memo), "ana@x oi @anabela");
    let pick = picked.borrow().clone().expect("on_suggestion_pick");
    assert_eq!((pick.index, pick.text.as_str()), (2, "anabela"), "o índice na lista do app e o texto");
    assert_eq!(ui.get_prop(memo, "suggestions_open").unwrap(), PropValue::Bool(false));
    let before = asked.borrow().len();
    // A escolha não pede de novo; sair do trecho avisa com vazio.
    type_text(&mut ui, form, " ");
    assert_eq!(asked.borrow()[before..], [""], "saiu do trecho do gatilho");
}

// ---------------------------------------------------------------- 2. os destaques

#[test]
fn highlights_use_the_theme_style_and_highlight_words_mark_whole_words() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "um gato e outro gatoX gato");
    ui.set_focus(form);
    let yellow = ui.theme().color("warning").with_opacity(0.35);
    // Sem o estilo no tema: o amarelo de sempre, nas palavras inteiras.
    ui.set_prop(memo, "highlight_words", r#"["gato"]"#).unwrap();
    let marks = paint(&mut ui, form).fills.iter().filter(|(_, c)| *c == yellow).count();
    assert_eq!(marks, 2, "\"gatoX\" não é a palavra inteira");
    // O `set_highlights` e a leitura pelo nome.
    ui.set_prop(memo, "highlight_words", "").unwrap();
    ui.invoke(memo, "set_highlights", &[PropValue::from(r#"[{"start":3,"end":7}]"#)]).unwrap();
    let read = ui.invoke(memo, "highlights", &[]).unwrap();
    assert_eq!(read, PropValue::String(r#"[{"start":3,"end":7}]"#.into()));
    // O estilo `Memo.highlight` do tema: o fundo, a cor e o peso do texto destacado.
    let (fill, text) = (Color::rgb(0x11, 0x22, 0x33), Color::rgb(0xAA, 0x00, 0x55));
    ui.theme_mut().styles.insert(
        "Memo.highlight".into(),
        Style::new(StyleProps { fill: Some(ColorRef::Value(fill)), text: Some(ColorRef::Value(text)), font_weight: Some(FontWeight::Bold), ..Default::default() }),
    );
    let canvas = paint(&mut ui, form);
    assert!(canvas.fills.iter().any(|(_, c)| *c == fill), "o fundo do estilo");
    assert!(!canvas.fills.iter().any(|(_, c)| *c == yellow), "sem o amarelo");
    assert!(canvas.texts.iter().any(|(t, _, c, w)| t == "gato" && *c == text && *w == FontWeight::Bold), "o trecho na cor e no peso do estilo: {:?}", canvas.texts);
}

/// O estilo de cada tipo de trecho no tema (`Memo.syntax.keyword`...): a cor e o peso, com a
/// palavra desenhada uma vez só, no mesmo lugar e com as mesmas medidas (o pedido de 17/12: o
/// negrito simulado com o `set_highlights` desenhava a linha duas vezes a cada quadro).
#[test]
fn the_theme_gives_weight_to_the_kinds_of_code_drawing_each_piece_once() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "select @x, nolock from t -- fim");
    ui.set_prop(memo, "syntax", "sql").unwrap();
    ui.set_prop(memo, "syntax_tokens", r##"[{"name": "dica", "words": ["nolock"]}, {"name": "variavel", "prefix": "@", "color": "#AA00AA"}]"##).unwrap();
    let plain = paint(&mut ui, form);
    let pink = Color::rgb(0xC5, 0x86, 0xC0);
    let green = Color::rgb(1, 120, 2);
    ui.theme_mut().styles.insert("Memo.syntax.keyword".into(), Style::new(StyleProps { text: Some(ColorRef::Value(pink)), font_weight: Some(FontWeight::Bold), ..Default::default() }));
    ui.theme_mut().styles.insert("Memo.syntax.dica".into(), Style::new(StyleProps { text: Some(ColorRef::Value(green)), font_weight: Some(FontWeight::Bold), ..Default::default() }));
    ui.theme_mut().styles.insert("Memo.syntax.comment".into(), Style::new(StyleProps { italic: Some(true), underline: Some(true), strikeout: Some(true), ..Default::default() }));
    let styled = paint(&mut ui, form);
    let of = |r: &Record, text: &str| r.texts.iter().find(|(t, ..)| t == text).map(|(_, _, c, w)| (*c, *w)).unwrap_or_else(|| panic!("sem {text}: {:?}", r.texts));
    assert_eq!(of(&styled, "select"), (pink, FontWeight::Bold));
    assert_eq!(of(&styled, "from"), (pink, FontWeight::Bold));
    assert_eq!(of(&styled, "nolock"), (green, FontWeight::Bold), "o token com o estilo do nome dele");
    assert_eq!(of(&styled, "@x"), of(&plain, "@x"), "o token sem estilo fica como estava");
    let places = |r: &Record| r.texts.iter().map(|(t, at, ..)| (t.clone(), at.x, at.y)).collect::<Vec<_>>();
    assert_eq!(places(&styled), places(&plain), "os mesmos trechos, uma vez cada, no mesmo lugar");
    // O itálico, o sublinhado e o tachado também chegam ao desenho.
    let fonts = &styled.fonts;
    assert!(fonts.iter().any(|(t, f)| t == "-- fim" && f.italic && f.underline && f.strikeout), "{fonts:?}");
    assert!(fonts.iter().any(|(t, f)| t == "select" && !f.italic && !f.underline && !f.strikeout), "{fonts:?}");
    // A cor do controle passa na frente; o peso do tema continua.
    ui.set_prop(memo, "keyword_color", Color::rgb(9, 8, 7)).unwrap();
    assert_eq!(of(&paint(&mut ui, form), "select"), (Color::rgb(9, 8, 7), FontWeight::Bold));
    // Selecionado num tema com a cor do texto selecionado: o trecho volta a ser desenhado com o
    // peso dele, sem o negrito de baixo aparecer em volta de letras normais.
    ui.theme_mut().colors.insert("selection_text".into(), Color::rgb(250, 251, 252));
    ui.set_focus(memo);
    ui.invoke(memo, "select_all", &[]).unwrap();
    let selected = paint(&mut ui, form);
    let again: Vec<_> = selected.texts.iter().filter(|(_, _, c, _)| *c == Color::rgb(250, 251, 252)).map(|(t, _, _, w)| (t.as_str(), *w)).collect();
    assert!(again.contains(&("select", FontWeight::Bold)), "{again:?}");
    assert!(!again.iter().any(|(t, _)| t.contains("select @x")), "a linha inteira no peso normal: {again:?}");
}

/// A distância entre as linhas (`line_height`) e o vão da seleção (`selection_gap`): o padrão é o
/// de sempre, e com 0 a seleção de uma linha encosta na da seguinte.
#[test]
fn the_memo_sets_the_line_height_and_the_gap_between_selected_lines() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "um\ndois\ntres");
    ui.set_focus(memo);
    ui.invoke(memo, "select_all", &[]).unwrap();
    let selection = ui.theme().color("selection");
    let bands = |ui: &mut Ui| -> Vec<RectF> { paint(ui, form).fills.iter().filter(|(_, c)| *c == selection).map(|(r, _)| *r).collect() };
    let step = |b: &[RectF]| b[1].y - b[0].y;
    let usual = bands(&mut ui);
    assert_eq!(usual.len(), 3);
    assert_eq!(usual[1].y - usual[0].bottom(), 2.0, "o vão de sempre");
    ui.set_prop(memo, "selection_gap", 0.0).unwrap();
    let joined = bands(&mut ui);
    assert_eq!((joined[1].y, joined[2].y), (joined[0].bottom(), joined[1].bottom()), "contínua");
    assert_eq!(step(&joined), step(&usual), "a distância entre as linhas não muda");
    ui.set_prop(memo, "line_height", 2.0).unwrap();
    let size = ui.font_of(memo).size;
    let wide = bands(&mut ui);
    assert_eq!(step(&wide), (size * 2.0).round());
    assert_eq!(wide[1].y, wide[0].bottom(), "contínua também com as linhas afastadas");
    ui.set_prop(memo, "selection_gap", 6.0).unwrap();
    let apart = bands(&mut ui);
    assert_eq!(apart[1].y - apart[0].bottom(), 6.0);
    // O clique acha a linha pela altura nova.
    let y = apart[2].y + 3.0;
    ui.pointer_down(form, PointerEvent { position: PointF::new(apart[2].x + 1.0, y), ..Default::default() });
    ui.pointer_up(form, PointerEvent { position: PointF::new(apart[2].x + 1.0, y), ..Default::default() });
    assert_eq!(ui.get_prop(memo, "caret_line").unwrap(), PropValue::Int(3));
}

/// O fundo das linhas e da seleção no próprio controle: a cor da linha do cursor, a da seleção
/// (com a transparência dela) e as cores por linha, que andam com o texto.
#[test]
fn the_memo_sets_the_selection_current_line_and_line_colors() {
    let (mut ui, form) = setup();
    let memo = ui.create("CodeEditor", Some(form)).unwrap();
    ui.control_mut(memo).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    ui.set_prop(memo, "syntax", "sql").unwrap();
    ui.set_prop(memo, "color_theme", "Dracula").unwrap();
    ui.set_prop(memo, "text", "um\ndois\ntres\nquatro").unwrap();
    ui.set_focus(memo);
    let (selection, current, red) = (Color::rgb(10, 20, 200).with_opacity(0.3), Color::rgb(1, 2, 3), Color::rgb(200, 0, 0).with_opacity(0.5));
    let rows = |ui: &mut Ui, color: Color| paint(ui, form).fills.iter().filter(|(_, c)| *c == color).map(|(r, _)| *r).collect::<Vec<_>>();
    ui.set_prop(memo, "current_line_color", current).unwrap();
    assert_eq!(rows(&mut ui, current).len(), 1, "a linha do cursor, também com o color_theme");
    let line = rows(&mut ui, current)[0];
    ui.set_prop(memo, "selection_color", selection).unwrap();
    ui.invoke(memo, "select_all", &[]).unwrap();
    assert_eq!(rows(&mut ui, selection).len(), 4, "a transparência como veio");
    // As cores por linha: a 2 e a 4.
    let hex = "#C8000080";
    let red = Color::from_hex(hex).unwrap_or(red);
    ui.invoke(memo, "set_line_colors", &[PropValue::from(format!(r#"[{{"line":2,"color":"{hex}"}},{{"line":4,"color":"{hex}"}}]"#))]).unwrap();
    let top = line.y - 3.0 * line.height;
    let lines_of = |ui: &mut Ui| rows(ui, red).iter().map(|r| ((r.y - top) / r.height).round() as i32 + 1).collect::<Vec<_>>();
    assert_eq!(lines_of(&mut ui), [2, 4]);
    let edit = |ui: &mut Ui, start: i64, end: i64, text: &str| {
        ui.invoke(memo, "select", &[start.into(), end.into()]).unwrap();
        ui.invoke(memo, "insert_text", &[text.into()]).unwrap();
    };
    // Editar a linha mantém a cor; uma linha nova acima empurra; apagar a linha tira.
    edit(&mut ui, 3, 3, "x");
    assert_eq!(lines_of(&mut ui), [2, 4], "editada");
    edit(&mut ui, 0, 0, "zero\n");
    assert_eq!(lines_of(&mut ui), [3, 5], "uma linha a mais acima");
    let text = ui.get_prop(memo, "text").unwrap();
    assert_eq!(text, PropValue::from("zero\num\nxdois\ntres\nquatro"));
    edit(&mut ui, 8, 14, "");
    assert_eq!(lines_of(&mut ui), [4], "a linha 3 foi apagada com a cor dela");
    assert_eq!(ui.invoke(memo, "line_colors", &[]).unwrap(), PropValue::String(format!(r#"[{{"line":4,"color":"{hex}"}}]"#)));
    ui.invoke(memo, "set_line_colors", &[PropValue::from("[]")]).unwrap();
    assert!(lines_of(&mut ui).is_empty());
}

/// Outra família num tipo de trecho: a `font` do estilo `Memo.syntax.comment`, no tamanho do
/// controle.
#[test]
fn a_kind_of_code_can_use_another_font_family() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "select 1 -- fim");
    ui.set_prop(memo, "syntax", "sql").unwrap();
    ui.theme_mut().fonts.insert("comentario".into(), FontSpec { family: "Georgia".into(), size: 40.0, ..Default::default() });
    ui.theme_mut().styles.insert("Memo.syntax.comment".into(), Style::new(StyleProps { font: Some("comentario".into()), ..Default::default() }));
    let fonts = paint(&mut ui, form).fonts;
    let of = |text: &str| fonts.iter().find(|(t, _)| t == text).map(|(_, f)| f.clone()).unwrap();
    assert_eq!(of("-- fim").family, "Georgia");
    assert_ne!(of("select").family, "Georgia");
    assert_eq!(of("-- fim").size, of("select").size, "a altura das linhas é uma só");
}

/// Trechos com estilo próprio (`set_text_styles`): na frente do realce, cada pedaço desenhado uma
/// vez, com e sem linguagem, e andando com o texto.
#[test]
fn text_styles_restyle_exact_ranges_and_follow_the_edits() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "select nome from t");
    let styles = r##"[{"start":7,"end":11,"color":"#C80032","bold":true,"fill":"#0A0B0C40"},{"start":9,"end":14,"underline":true,"style":"parametro"}]"##;
    ui.theme_mut().styles.insert("Memo.syntax.parametro".into(), Style::new(StyleProps { text: Some(ColorRef::Value(Color::rgb(1, 99, 2))), italic: Some(true), ..Default::default() }));
    let pieces = |ui: &mut Ui| {
        let r = paint(ui, form);
        let at = r.texts.iter().map(|(t, b, c, w)| (t.clone(), *c, *w, b.x)).collect::<Vec<_>>();
        (at, r.fonts, r.fills)
    };
    for syntax in ["", "sql"] {
        ui.set_prop(memo, "syntax", syntax).unwrap();
        ui.invoke(memo, "set_text_styles", &[styles.into()]).unwrap();
        let (texts, fonts, fills) = pieces(&mut ui);
        assert_eq!(texts.iter().map(|t| t.0.as_str()).collect::<String>().replace(' ', ""), "selectnomefromt", "{syntax}: cada pedaço uma vez só: {texts:?}");
        let no = texts.iter().find(|t| t.0 == "no").unwrap();
        assert_eq!((no.1, no.2), (Color::rgb(0xC8, 0, 0x32), FontWeight::Bold));
        // Onde os dois se cruzam, vale o último da lista; o estilo do tema entra pelo nome.
        let me = texts.iter().find(|t| t.0.starts_with("me")).unwrap();
        assert_eq!((me.1, me.2), (Color::rgb(1, 99, 2), FontWeight::Normal));
        let font = &fonts.iter().find(|(t, _)| t.starts_with("me")).unwrap().1;
        assert!(font.italic && font.underline);
        assert!(fills.iter().any(|(_, c)| *c == Color::from_hex("#0A0B0C40").unwrap()), "o fundo");
    }
    // As posições depois das edições: antes empurra, dentro estica, por cima tira.
    let spans = |ui: &mut Ui| ui.get::<Memo>(memo).unwrap().text_styles().iter().map(|r| (r.start, r.end)).collect::<Vec<_>>();
    let edit = |ui: &mut Ui, start: i64, end: i64, text: &str| {
        ui.invoke(memo, "select", &[start.into(), end.into()]).unwrap();
        ui.invoke(memo, "insert_text", &[text.into()]).unwrap();
    };
    ui.invoke(memo, "set_text_styles", &[r#"[{"start":7,"end":11,"bold":true}]"#.into()]).unwrap();
    edit(&mut ui, 0, 0, "ab");
    assert_eq!(spans(&mut ui), [(9, 13)]);
    edit(&mut ui, 10, 11, "xyz");
    assert_eq!(spans(&mut ui), [(9, 15)], "dentro");
    edit(&mut ui, 15, 15, "!");
    edit(&mut ui, 9, 9, "!");
    assert_eq!(spans(&mut ui), [(10, 16)], "colado nas beiradas fica fora");
    edit(&mut ui, 8, 12, "");
    assert_eq!(spans(&mut ui), [(8, 12)], "o começo apagado");
    edit(&mut ui, 7, 13, "");
    assert!(spans(&mut ui).is_empty(), "apagado inteiro");
    ui.invoke(memo, "set_text_styles", &[r#"[{"start":0,"end":2,"bold":true}]"#.into()]).unwrap();
    ui.set_prop(memo, "text", "outro texto").unwrap();
    assert!(spans(&mut ui).is_empty(), "outro texto não herda as posições");
}

/// Onde o texto está na tela, em pixels do controle: bate com o que foi desenhado, com a rolagem,
/// e o que não está à vista não tem posição.
#[test]
fn the_memo_tells_where_each_character_is() {
    let (mut ui, form) = setup();
    let text: String = (0..60).map(|i| format!("linha {i} select\n")).collect();
    let memo = memo_in(&mut ui, form, &text);
    ui.set_prop(memo, "syntax", "sql").unwrap();
    let drawn = paint(&mut ui, form);
    let origin = ui.absolute_rect(memo).unwrap().origin();
    let word = drawn.texts.iter().find(|(t, ..)| t == "select").map(|(_, r, ..)| *r).expect("a palavra desenhada");
    let rects = |ui: &mut Ui, a: i64, b: i64| -> Vec<TextRect> { serde_json::from_str(ui.invoke(memo, "text_rects", &[a.into(), b.into()]).unwrap().to_str().unwrap()).unwrap() };
    let found = rects(&mut ui, 8, 14);
    assert_eq!(found.len(), 1);
    assert!((found[0].left + origin.x - word.x).abs() < 0.01 && (found[0].top + origin.y - word.y).abs() < 0.01, "{found:?} {word:?}");
    // O primeiro caractere, por `Bounds`, e de volta pelo ponto.
    let PropValue::Bounds(b) = ui.invoke(memo, "char_rect", &[8.into()]).unwrap() else { panic!() };
    assert_eq!((b.left, b.top), (found[0].left, found[0].top));
    assert_eq!(ui.invoke(memo, "index_at_point", &[f64::from(b.left + 1.0).into(), f64::from(b.top + 2.0).into()]).unwrap(), PropValue::Int(8));
    // Um trecho de várias linhas: um retângulo por linha, só das que aparecem.
    assert_eq!(rects(&mut ui, 0, 20).len(), 2);
    let all = rects(&mut ui, 0, text.chars().count() as i64);
    assert!(all.len() > 3 && all.len() < 40, "{}", all.len());
    assert_eq!(ui.invoke(memo, "char_rect", &[(text.chars().count() as i64 - 3).into()]).unwrap(), PropValue::Null, "fora da vista");
    assert_eq!(ui.invoke(memo, "char_rect", &[99_999.into()]).unwrap(), PropValue::Null);
}

/// A pintura do app embaixo do texto: depois do fundo e antes das letras e da seleção, com a
/// posição delas; e, por cima, o `on_paint`, que também acha o texto.
#[test]
fn the_app_paints_under_and_over_the_text() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "um fogo aqui");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (under, over) = (seen.clone(), seen.clone());
    ui.get_mut::<Memo>(memo).unwrap().paint_under_text(move |canvas, ctx, memo| {
        let r = memo.char_rect(ctx.ui, 3).unwrap();
        under.borrow_mut().push(("under", r));
        canvas.fill_rect(r, 0.0, &Brush::Solid(Color::rgb(255, 120, 0)));
    });
    ui.on_paint(memo, move |canvas, ctx, base| {
        base(canvas, ctx);
        let r = ctx.ui.get::<Memo>(ctx.id).unwrap().char_rect(ctx.ui, 3).unwrap();
        over.borrow_mut().push(("over", r));
    });
    let r = paint(&mut ui, form);
    assert_eq!(seen.borrow().iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["under", "over"]);
    assert_eq!(seen.borrow()[0].1, seen.borrow()[1].1, "a mesma posição nos dois");
    assert!(r.fills.iter().any(|(_, c)| *c == Color::rgb(255, 120, 0)));
    ui.get_mut::<Memo>(memo).unwrap().clear_paint_under_text();
    assert!(!paint(&mut ui, form).fills.iter().any(|(_, c)| *c == Color::rgb(255, 120, 0)));
}

/// O editor sobre uma imagem de fundo: o `fill` do controle vale também com o `color_theme`, que
/// sem ele continua com o fundo do tema de cores.
#[test]
fn the_controls_fill_wins_over_the_color_theme() {
    let (mut ui, form) = setup();
    let editor = ui.create("CodeEditor", Some(form)).unwrap();
    ui.control_mut(editor).unwrap().set_rect(10.0, 10.0, 400.0, 200.0);
    ui.set_prop(editor, "text", "select 1").unwrap();
    ui.layout();
    for (k, v) in [("syntax", "sql"), ("color_theme", "Dracula")] {
        ui.set_prop(editor, k, v).unwrap();
    }
    let whole = ui.absolute_rect(editor).unwrap().size();
    let back = |ui: &mut Ui| paint(ui, form).fills.iter().rev().find(|(r, _)| r.size() == whole).map(|(_, c)| *c);
    let dracula = back(&mut ui).expect("o fundo");
    assert_eq!(dracula.a, 255);
    ui.set_prop(editor, "fill", "#28283680").unwrap();
    assert_eq!(back(&mut ui), Color::from_hex("#28283680"));
    ui.set_prop(editor, "fill", "#00000000").unwrap();
    assert!(back(&mut ui).is_none_or(|c| c.is_transparent()));
    ui.set_prop(editor, "fill", "").unwrap();
    assert_eq!(back(&mut ui), Some(dracula));
}

// ---------------------------------------------------------------- 3. suggestions_open

#[test]
fn suggestions_open_tells_the_app_the_list_is_up_in_on_key_down() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "");
    let seen = Rc::new(RefCell::new(Vec::<bool>::new()));
    let s = seen.clone();
    // O app que envia com o Enter olha a lista antes.
    ui.on(memo, "on_key_down", move |ui, sender, args| {
        if matches!(args, EventArgs::Key(k) if k.key == Key::Enter) {
            s.borrow_mut().push(ui.get_prop(sender, "suggestions_open").unwrap() == PropValue::Bool(true));
        }
    });
    key(&mut ui, form, Key::Enter, plain());
    // A lista aberta no cursor (a palavra que ela completa começa ali).
    let m = ui.get_mut::<Memo>(memo).unwrap();
    let at = m.caret_index();
    m.show_suggestions(vec![Suggestion { label: "olá".into(), ..Default::default() }], at);
    key(&mut ui, form, Key::Enter, plain());
    assert_eq!(*seen.borrow(), [false, true]);
}

// ---------------------------------------------------------------- 4. o colar

#[test]
fn on_paste_asks_before_pasting_with_the_clipboard_kind() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        if let Some(cb) = ui.control_mut(id) {
            cb.set_rect(10.0, 10.0, 300.0, 120.0);
        }
        ui.layout();
        ui.set_focus(id);
        let kinds = Rc::new(RefCell::new(Vec::<String>::new()));
        let k = kinds.clone();
        // Recusa a imagem (o app trata) e aceita o texto.
        ui.on(id, "on_paste", move |ui, _, args| {
            let kind = args.text().unwrap_or_default().to_string();
            if kind == "image" {
                ui.refuse("");
            }
            k.borrow_mut().push(kind);
        });
        clipboard::set(&mut ui, clipboard::ClipboardContent::image(Image::rgba(1, 1, vec![0, 0, 0, 255])).with_text("legenda"));
        key(&mut ui, form, Key::Char('v'), ctrl());
        assert_eq!(text_of(&ui, id), "", "{field}: recusado, nada entra");
        clipboard::set_text(&mut ui, "olá");
        key(&mut ui, form, Key::Char('v'), ctrl());
        assert_eq!(text_of(&ui, id), "olá", "{field}: aceito, cola");
        assert_eq!(*kinds.borrow(), ["image", "text"], "{field}: perguntou antes, com o tipo");
        ui.free(id);
    }
}

#[test]
fn shift_insert_ctrl_insert_and_shift_delete_paste_copy_and_cut() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        if let Some(cb) = ui.control_mut(id) {
            cb.set_rect(10.0, 10.0, 300.0, 120.0);
        }
        ui.set_prop(id, "text", "abc").unwrap();
        ui.layout();
        ui.set_focus(id);
        ui.set_prop(id, "sel_start", 0).unwrap();
        ui.set_prop(id, "sel_length", 2).unwrap();
        key(&mut ui, form, Key::Insert, ctrl());
        assert_eq!(clipboard::text(&mut ui).as_deref(), Some("ab"), "{field}: Ctrl+Insert copia");
        key(&mut ui, form, Key::Delete, shift());
        assert_eq!(text_of(&ui, id), "c", "{field}: Shift+Delete recorta");
        key(&mut ui, form, Key::Insert, shift());
        key(&mut ui, form, Key::Insert, shift());
        assert_eq!(text_of(&ui, id), "ababc", "{field}: Shift+Insert cola no cursor");
        ui.free(id);
    }
}

#[test]
fn cut_copy_and_paste_are_methods_by_name() {
    let (mut ui, form) = setup();
    for field in ["Memo", "Edit"] {
        let id = ui.create(field, Some(form)).unwrap();
        ui.set_prop(id, "text", "um dois").unwrap();
        let asked = Rc::new(RefCell::new(0));
        let a = asked.clone();
        ui.on(id, "on_paste", move |ui, _, _| {
            *a.borrow_mut() += 1;
            ui.refuse("");
        });
        ui.set_prop(id, "sel_start", 3).unwrap();
        ui.set_prop(id, "sel_length", 4).unwrap();
        ui.invoke(id, "copy", &[]).unwrap();
        assert_eq!(clipboard::text(&mut ui).as_deref(), Some("dois"));
        ui.invoke(id, "cut", &[]).unwrap();
        assert_eq!(text_of(&ui, id), "um ");
        // O app que chama o `paste` já decidiu: o `on_paste` não pergunta.
        ui.invoke(id, "paste", &[]).unwrap();
        assert_eq!(text_of(&ui, id), "um dois", "{field}");
        assert_eq!(*asked.borrow(), 0);
        let names: Vec<&str> = ui.component(id).unwrap().methods().iter().map(|m| m.name).collect();
        for m in ["cut", "copy", "paste"] {
            assert!(names.contains(&m), "{field} lista {m}");
        }
        ui.free(id);
    }
}

// ---------------------------------------------------------------- 5. o BlockEditor

/// Um editor com "abc", o cartão "a" e "def" (o cursor no fim de "def").
fn block_editor(ui: &mut Ui, form: ComponentId) -> (ComponentId, ComponentId) {
    let editor = ui.add(BlockEditor::new(), form);
    if let Some(cb) = ui.control_mut(editor) {
        cb.set_rect(10.0, 10.0, 400.0, 300.0);
    }
    ui.layout();
    ui.invoke(editor, "insert_text", &[PropValue::from("abc")]).unwrap();
    let card = ui.add(Panel::default(), form);
    ui.invoke(editor, "insert_object", &[PropValue::from("a"), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
    ui.invoke(editor, "insert_text", &[PropValue::from("def")]).unwrap();
    ui.layout();
    (editor, card)
}

fn document(ui: &mut Ui, editor: ComponentId) -> Vec<(String, String)> {
    let PropValue::String(json) = ui.invoke(editor, "document", &[]).unwrap() else { panic!() };
    let parts: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    parts.iter().map(|p| (p["kind"].as_str().unwrap().to_string(), format!("{}{}", p["text"].as_str().unwrap(), p["key"].as_str().unwrap()))).collect()
}

fn doc(parts: &[(&str, &str)]) -> Vec<(String, String)> {
    parts.iter().map(|(k, t)| (k.to_string(), t.to_string())).collect()
}

fn memos(ui: &Ui, editor: ComponentId) -> Vec<ComponentId> {
    ui.children(editor).iter().copied().filter(|&c| ui.class_name(c) == Some("Memo")).collect()
}

#[test]
fn block_editor_keeps_objects_between_paragraphs_with_methods_by_name() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    assert_eq!(ui.parent(card), Some(editor), "o cartão passa a ser filho do editor");
    assert_eq!(ui.control(card).unwrap().accessible_name(), "a", "o leitor de tela lê o cartão pela chave");
    // Um cartão no meio de um parágrafo divide o texto (sempre um bloco, sozinho na linha).
    let m = memos(&ui, editor)[1];
    ui.get_mut::<Memo>(m).unwrap().select(1, 1);
    ui.set_focus(m);
    let second = ui.add(Panel::default(), form);
    ui.invoke(editor, "insert_object", &[PropValue::from("b"), PropValue::Component(Some(second)), PropValue::Float(30.0)]).unwrap();
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "d"), ("object", "b"), ("text", "ef")]));
    assert_eq!(ui.invoke(editor, "object_keys", &[]).unwrap(), PropValue::List(vec!["a".into(), "b".into()]));
    assert!(ui.invoke(editor, "insert_object", &[PropValue::from("a"), PropValue::Component(Some(form)), PropValue::Float(10.0)]).is_err(), "chave repetida");
    assert_eq!(ui.invoke(editor, "remove_object", &[PropValue::from("a")]).unwrap(), PropValue::Bool(true));
    assert!(!ui.contains(card), "o componente sai");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\nd"), ("object", "b"), ("text", "ef")]));
    let names: Vec<&str> = ui.component(editor).unwrap().methods().iter().map(|m| m.name).collect();
    for m in ["insert_object", "remove_object", "object_keys", "document"] {
        assert!(names.contains(&m), "{m}");
    }
}

#[test]
fn block_editor_arrows_cross_segments_and_backspace_delete_remove_cards() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    let removed = Rc::new(RefCell::new(Vec::<String>::new()));
    let r = removed.clone();
    ui.on(editor, "on_object_remove", move |_, _, args| r.borrow_mut().push(args.text().unwrap_or_default().to_string()));
    let [first, second] = memos(&ui, editor)[..] else { panic!() };
    // O cursor no começo de "def": a seta para a esquerda vai para o fim de "abc".
    ui.get_mut::<Memo>(second).unwrap().select(0, 0);
    ui.set_focus(second);
    key(&mut ui, form, Key::Left, plain());
    assert_eq!(ui.focused(form), Some(first));
    assert_eq!(ui.get::<Memo>(first).unwrap().selection(), (3, 3));
    key(&mut ui, form, Key::Right, plain());
    assert_eq!(ui.focused(form), Some(second), "e a da direita volta");
    // O Backspace no começo apaga o cartão de cima; os trechos se juntam.
    key(&mut ui, form, Key::Backspace, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]));
    assert_eq!(*removed.borrow(), ["a"]);
    assert!(!ui.control(card).unwrap().visible(), "escondido (o desfazer traz de volta)");
    // O desfazer vale para o conjunto: o cartão volta.
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    assert!(ui.control(card).unwrap().visible());
    // O Delete no fim de "abc" apaga o de baixo.
    let first = memos(&ui, editor)[0];
    ui.get_mut::<Memo>(first).unwrap().select(3, 3);
    ui.set_focus(first);
    key(&mut ui, form, Key::Delete, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]));
    key(&mut ui, form, Key::Char('y'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc\ndef")]), "nada a refazer");
}

#[test]
fn block_editor_undo_covers_typing_and_cards_together() {
    let (mut ui, form) = setup();
    let (editor, _) = block_editor(&mut ui, form);
    let second = memos(&ui, editor)[1];
    ui.set_focus(second);
    type_text(&mut ui, form, "!");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def!")]));
    // Ctrl+Z no trecho desfaz o digitado, depois o "def", depois o cartão.
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "def")]));
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "")]));
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc")]));
    key(&mut ui, form, Key::Char('z'), ctrl().with_shift());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "abc"), ("object", "a"), ("text", "")]), "Ctrl+Shift+Z refaz");
}

trait WithShift {
    fn with_shift(self) -> Self;
}

impl WithShift for Modifiers {
    fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }
}

#[test]
fn block_editor_selection_crosses_segments() {
    let (mut ui, form) = setup();
    let (editor, card) = block_editor(&mut ui, form);
    let [first, second] = memos(&ui, editor)[..] else { panic!() };
    ui.get_mut::<Memo>(first).unwrap().select(1, 3);
    ui.set_focus(first);
    // Shift+→ no fim de "abc" atravessa o cartão e entra em "def".
    key(&mut ui, form, Key::Right, shift());
    key(&mut ui, form, Key::Right, shift());
    key(&mut ui, form, Key::Right, shift());
    assert_eq!(ui.focused(form), Some(second));
    assert_eq!(ui.get::<Memo>(first).unwrap().selection(), (1, 3), "o de cima mostra a parte dele");
    assert_eq!(ui.get::<Memo>(second).unwrap().selection(), (0, 2));
    // O cartão no meio aparece marcado.
    let card_rect = ui.absolute_rect(card).unwrap();
    let selection = ui.theme().color("selection").with_opacity(0.45);
    assert!(paint(&mut ui, form).fills.iter().any(|(r, c)| *c == selection && (r.y - card_rect.y).abs() < 1.0), "o cartão selecionado");
    // Copiar leva só o texto.
    key(&mut ui, form, Key::Char('c'), ctrl());
    assert_eq!(clipboard::text(&mut ui).as_deref(), Some("bc\nde"));
    // Apagar tira o pedaço dos dois trechos e o cartão do meio.
    key(&mut ui, form, Key::Backspace, plain());
    assert_eq!(document(&mut ui, editor), doc(&[("text", "af")]));
    // Ctrl+A seleciona tudo, e o digitado troca a seleção.
    key(&mut ui, form, Key::Char('z'), ctrl());
    key(&mut ui, form, Key::Char('a'), ctrl());
    type_text(&mut ui, form, "x");
    assert_eq!(document(&mut ui, editor), doc(&[("text", "x")]));
}

#[test]
fn block_editor_moves_a_dragged_card_between_paragraphs() {
    let (mut ui, form) = setup();
    let editor = ui.add(BlockEditor::new(), form);
    if let Some(cb) = ui.control_mut(editor) {
        cb.set_rect(10.0, 10.0, 400.0, 360.0);
    }
    ui.layout();
    ui.invoke(editor, "insert_text", &[PropValue::from("um\ndois\ntrês")]).unwrap();
    let card = ui.add(Panel::default(), form);
    let first = memos(&ui, editor)[0];
    ui.get_mut::<Memo>(first).unwrap().select(0, 0);
    ui.set_focus(first);
    ui.invoke(editor, "insert_object", &[PropValue::from("c"), PropValue::Component(Some(card)), PropValue::Float(40.0)]).unwrap();
    ui.layout();
    assert_eq!(document(&mut ui, editor), doc(&[("text", ""), ("object", "c"), ("text", "um\ndois\ntrês")]));
    // Arrasta o cartão para a linha de "três".
    let from = ui.absolute_rect(card).unwrap();
    let text = ui.absolute_rect(memos(&ui, editor)[1]).unwrap();
    let line = text.height / 3.0;
    let start = PointF::new(from.x + 20.0, from.y + 10.0);
    let end = PointF::new(text.x + 5.0, text.y + line * 2.0 + 2.0);
    let at = |p: PointF| PointerEvent { position: p, ..Default::default() };
    ui.pointer_down(form, at(start));
    ui.pointer_move(form, at(PointF::new(start.x, start.y + 20.0)));
    ui.pointer_move(form, at(end));
    assert!(!paint(&mut ui, form).lines.is_empty(), "a linha de onde o cartão cai");
    ui.pointer_up(form, at(end));
    ui.process_events();
    assert_eq!(document(&mut ui, editor), doc(&[("text", "um\ndois"), ("object", "c"), ("text", "três")]));
    // E o desfazer devolve.
    let m = memos(&ui, editor)[0];
    ui.set_focus(m);
    key(&mut ui, form, Key::Char('z'), ctrl());
    assert_eq!(document(&mut ui, editor), doc(&[("text", ""), ("object", "c"), ("text", "um\ndois\ntrês")]));
}

/// Num campo baixo, a lista de sugestões sai por cima do form (o `overlay`), em vez de ser
/// cortada pelo controle; embaixo do cursor, ou em cima quando falta lugar embaixo. O clique na
/// parte de fora do controle escolhe o item.
#[test]
fn the_suggestion_list_leaves_a_short_memo() {
    let (mut ui, form) = setup();
    let memo = memo_in(&mut ui, form, "oi @a");
    ui.control_mut(memo).unwrap().set_rect(10.0, 10.0, 400.0, 30.0);
    ui.set_prop(memo, "suggest_triggers", "@").unwrap();
    let picked = Rc::new(RefCell::new(None::<SuggestionPick>));
    let p = picked.clone();
    ui.on(memo, "on_suggestion_pick", move |_, _, args| *p.borrow_mut() = SuggestionPick::from_args(args));
    key(&mut ui, form, Key::End, plain());
    let items = r#"[{"label":"ana"},{"label":"anabela"},{"label":"antonio"}]"#;
    ui.invoke(memo, "show_suggestions", &[PropValue::from(items), PropValue::Int(-1)]).unwrap();
    let record = paint(&mut ui, form);
    let antonio = record.texts.iter().find(|(t, ..)| t == "antonio").map(|(_, r, ..)| *r).expect("a lista pintada");
    assert!(antonio.bottom() > 40.0, "embaixo do campo, fora dele: {antonio:?}");
    // O clique na lista, fora do retângulo do campo.
    let at = PointF::new(antonio.x + 4.0, antonio.y + antonio.height / 2.0);
    ui.pointer_down(form, PointerEvent { position: at, ..Default::default() });
    ui.pointer_up(form, PointerEvent { position: at, ..Default::default() });
    ui.process_events();
    assert_eq!(text_of(&ui, memo), "oi @antonio");
    assert_eq!(picked.borrow().as_ref().map(|p| p.index), Some(2));

    // Perto do fim do form, a lista abre em cima.
    let memo = memo_in(&mut ui, form, "oi @a");
    ui.control_mut(memo).unwrap().set_rect(10.0, 360.0, 400.0, 30.0);
    ui.set_prop(memo, "suggest_triggers", "@").unwrap();
    key(&mut ui, form, Key::End, plain());
    ui.invoke(memo, "show_suggestions", &[PropValue::from(items), PropValue::Int(-1)]).unwrap();
    let record = paint(&mut ui, form);
    let ana = record.texts.iter().find(|(t, ..)| t == "ana").map(|(_, r, ..)| *r).expect("a lista pintada");
    assert!(ana.y < 330.0, "em cima do campo: {ana:?}");
}

/// O `insert_text` por nome (e o `sel_text`) vale como o digitado: dispara o `on_change` e o
/// `auto_size` mede de novo. Dentro do próprio `on_change`, o texto entra sem disparar outra vez
/// (a trava contra o laço).
#[test]
fn insert_text_fires_on_change_and_resizes_without_looping() {
    let (mut ui, form) = setup();
    for class in ["Edit", "Memo"] {
        let field = ui.create(class, Some(form)).unwrap();
        ui.control_mut(field).unwrap().set_rect(10.0, 250.0, 300.0, 30.0);
        ui.layout();
        let changes = Rc::new(RefCell::new(Vec::<String>::new()));
        let c = changes.clone();
        ui.on(field, "on_change", move |ui, id, args| {
            c.borrow_mut().push(args.text().unwrap_or_default().to_string());
            // O app completa o que entrou: sem a trava, cada inserção dispararia outra.
            let _ = ui.invoke(id, "insert_text", &[PropValue::from("!")]);
        });
        ui.invoke(field, "insert_text", &[PropValue::from("oi")]).unwrap();
        for _ in 0..5 {
            ui.process_events();
        }
        assert_eq!(*changes.borrow(), ["oi"], "{class}: um on_change, sem laço");
        assert_eq!(text_of(&ui, field), "oi!", "{class}");
    }
    // O `auto_size` do Memo acompanha o texto inserido.
    let memo = memo_in(&mut ui, form, "");
    ui.control_mut(memo).unwrap().set_auto_size(true);
    ui.layout();
    let before = ui.control(memo).unwrap().height();
    ui.invoke(memo, "insert_text", &[PropValue::from("um\ndois\ntrês\nquatro\ncinco")]).unwrap();
    ui.layout();
    assert!(ui.control(memo).unwrap().height() > before, "o auto_size mediu de novo");
}
