//! O Markdown pelo teclado: as teclas que rolam a página, o Tab pelos links (`tab_to_links`), e o
//! miolo do `<script>` fora da página.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{Edit, Form};
use aylis_core::{ComponentId, EventArgs, Key, KeyEvent, Modifiers, Ui};
use aylis_markdown::{Block, Inline, Markdown, parse};

struct Page {
    ui: Ui,
    form: ComponentId,
    md: ComponentId,
    renderer: aylis_skia::SkiaRenderer,
}

impl Page {
    fn new(text: &str) -> Self {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        aylis_markdown::register(&mut ui);
        let form = ui.add_root(Form::new("md", 500.0, 400.0));
        let md = ui.add(Markdown::new(text), form);
        ui.control_mut(md).unwrap().set_rect(0.0, 0.0, 500.0, 300.0);
        let edit = ui.add(Edit::default(), form);
        ui.control_mut(edit).unwrap().set_rect(0.0, 320.0, 200.0, 32.0);
        let renderer = aylis_skia::SkiaRenderer::new();
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        ui.show(form).unwrap();
        let mut page = Page { ui, form, md, renderer };
        page.ui.layout();
        page.paint();
        page.ui.set_focus(md);
        page
    }

    fn paint(&mut self) -> Vec<u8> {
        self.ui.layout();
        let (ui, form) = (&mut self.ui, self.form);
        self.renderer.render_png(500, 400, 1.0, aylis_core::Color::WHITE, |c| ui.paint(form, c)).unwrap()
    }

    /// Aperta e devolve se a tela mudou.
    fn key(&mut self, key: Key, modifiers: Modifiers) -> bool {
        let before = self.paint();
        self.ui.key_down(self.form, KeyEvent { key, modifiers, ..Default::default() });
        self.ui.process_events();
        self.paint() != before
    }

    fn press(&mut self, key: Key) -> bool {
        self.key(key, Modifiers::default())
    }

    fn focused(&self) -> bool {
        self.ui.focused(self.form) == Some(self.md)
    }

    fn links(&mut self, event: &str) -> Rc<RefCell<Vec<String>>> {
        let seen: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = seen.clone();
        self.ui.on(self.md, event, move |_, _, args| {
            log.borrow_mut().push(match args {
                EventArgs::Text(t) => t.clone(),
                EventArgs::List(l) => l.join("|"),
                other => format!("{other:?}"),
            })
        });
        seen
    }
}

fn shift() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, ..Default::default() }
}

fn long_text() -> String {
    let mut text = String::from("[primeiro](https://a.dev) e @[Ana](mention:42)\n\n");
    for i in 0..60 {
        text.push_str(&format!("Parágrafo número {i}.\n\n"));
    }
    text.push_str("[último](https://z.dev)\n");
    text
}

#[test]
fn keys_scroll_the_page() {
    let mut p = Page::new(&long_text());
    assert!(p.press(Key::PageDown) && p.press(Key::Down));
    assert!(p.press(Key::Up) && p.press(Key::PageUp));
    assert!(!p.press(Key::PageUp), "no começo não há para onde rolar");
    assert!(p.key(Key::End, ctrl()));
    assert!(!p.press(Key::PageDown), "o Ctrl+End não foi ao fim");
    assert!(p.press(Key::Home));
    assert!(!p.press(Key::Up));
}

/// Por padrão o Tab sai do controle; com `tab_to_links`, passa por cada link e rola até ele.
#[test]
fn tab_goes_through_the_links() {
    let mut p = Page::new(&long_text());
    p.press(Key::Tab);
    assert!(!p.focused(), "sem a propriedade, o Tab sai");
    p.ui.set_prop(p.md, "tab_to_links", true).unwrap();
    p.ui.set_prop(p.md, "spans", aylis_core::PropValue::List(vec!["mention".into()])).unwrap();
    p.ui.set_focus(p.md);
    let (links, spans) = (p.links("on_link"), p.links("on_span_click"));
    // Sem link no foco, o Enter não é daqui.
    p.press(Key::Enter);
    assert!(links.borrow().is_empty());
    assert!(p.press(Key::Tab), "o link não ficou marcado");
    p.press(Key::Enter);
    assert_eq!(*links.borrow(), ["https://a.dev"]);
    p.press(Key::Tab);
    p.press(Key::Enter);
    assert_eq!(*spans.borrow(), ["mention|42"]);
    // O último está no fim da página: rola até ele.
    assert!(p.press(Key::Tab));
    p.press(Key::Enter);
    assert_eq!(links.borrow().last().unwrap(), "https://z.dev");
    assert!(p.press(Key::Home), "a página não tinha rolado até o link");
    p.key(Key::Tab, shift());
    p.press(Key::Enter);
    assert_eq!(spans.borrow().len(), 2, "o Shift+Tab não voltou um link");
    for _ in 0..2 {
        assert!(p.focused());
        p.press(Key::Tab);
    }
    assert!(!p.focused(), "depois do último link, o Tab sai do controle");
}

fn shown(text: &str) -> String {
    fn inlines(v: &[Inline]) -> String {
        v.iter().map(|i| if let Inline::Text { text, .. } = i { text.as_str() } else { "" }).collect()
    }
    parse(text)
        .iter()
        .map(|b| match b {
            Block::Paragraph(v) | Block::Heading(_, v) => inlines(v),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// O miolo do `<script>` e do `<style>` no meio do texto some, como as marcas.
#[test]
fn script_content_is_not_text() {
    assert_eq!(shown("antes <script>alert('oi')</script> depois"), "antes  depois");
    assert_eq!(shown("a <STYLE type=\"x\">p { color: red }</STYLE> b"), "a  b");
    assert_eq!(shown("a <script>x\n`y` z</script> b"), "a  b");
    // Sem fechar, some até o fim do parágrafo; o próximo aparece.
    assert_eq!(shown("a <script>x\n\nb"), "a \nb");
    // As outras marcas somem, e o texto delas fica.
    assert_eq!(shown("a <b>forte</b> c <scripted>d</scripted>"), "a forte c d");
    assert_eq!(shown("`<script>` é código"), "<script> é código");
}
