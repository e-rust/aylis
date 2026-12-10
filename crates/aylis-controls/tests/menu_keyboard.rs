//! Os menus pelo teclado: o `&` e Alt+letra na barra, F10, Home/End e a letra no menu aberto,
//! e o atalho de um item dentro de um submenu desligado ou escondido (achados B30, B31, B33 e
//! B34 da auditoria de 10/12).

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::*;
use aylis_core::*;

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

fn paint(ui: &mut Ui, f: ComponentId) -> Vec<String> {
    let mut p = Probe::default();
    ui.layout();
    ui.paint(f, &mut p);
    p.texts
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
}

fn key_mod(ui: &mut Ui, f: ComponentId, key: Key, modifiers: Modifiers) {
    ui.key_down(f, KeyEvent { key, modifiers, ..Default::default() });
}

fn clicks(ui: &mut Ui, id: ComponentId) -> Rc<RefCell<usize>> {
    let n = Rc::new(RefCell::new(0));
    let c = n.clone();
    ui.on(id, "on_click", move |_, _, _| *c.borrow_mut() += 1);
    n
}

fn overlay(ui: &Ui, f: ComponentId) -> Option<ComponentId> {
    ui.children(f).iter().copied().find(|&c| ui.class_name(c) == Some("MenuOverlay"))
}

#[test]
fn main_menu_ampersand_is_underlined_and_alt_letter_opens() {
    let (mut ui, f) = setup();
    let bar = ui.add(MainMenu::default(), f);
    let file = ui.add(MenuItem::new("&Arquivo"), bar);
    let open = ui.add(MenuItem::new("A&brir"), file);
    ui.add(MenuItem::new("&Sair"), file);
    let opened = clicks(&mut ui, open);
    let texts = paint(&mut ui, f);
    assert!(texts.contains(&"Arquivo".to_string()) && !texts.iter().any(|t| t.contains('&')), "o & não aparece: {texts:?}");
    assert_eq!(ui.access_items(bar)[0].name, "Arquivo", "nem para o leitor de tela");
    key_mod(&mut ui, f, Key::Char('a'), Modifiers { alt: true, ..Default::default() });
    let o = overlay(&ui, f).expect("Alt+A abre o Arquivo");
    let texts = paint(&mut ui, f);
    assert!(texts.contains(&"Abrir".to_string()), "os itens também sem o &: {texts:?}");
    assert_eq!(ui.access_items(o)[0].name, "Abrir");
    key(&mut ui, f, Key::Char('b'));
    assert_eq!(*opened.borrow(), 1, "B escolhe o Abrir");
    assert!(overlay(&ui, f).is_none(), "e fecha o menu");
}

#[test]
fn main_menu_f10_opens_the_first_menu() {
    let (mut ui, f) = setup();
    let bar = ui.add(MainMenu::default(), f);
    let file = ui.add(MenuItem::new("Arquivo"), bar);
    let open = ui.add(MenuItem::new("Abrir"), file);
    let opened = clicks(&mut ui, open);
    paint(&mut ui, f);
    key(&mut ui, f, Key::F(10));
    assert!(overlay(&ui, f).is_some(), "F10 abre o primeiro menu da barra");
    key(&mut ui, f, Key::Down);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*opened.borrow(), 1);
}

#[test]
fn main_menu_f10_of_an_item_wins_over_the_bar() {
    let (mut ui, f) = setup();
    let bar = ui.add(MainMenu::default(), f);
    let run = ui.add(MenuItem::new("Executar"), bar);
    let step = ui.add(MenuItem::new("Passo").with_shortcut("F10"), run);
    let stepped = clicks(&mut ui, step);
    paint(&mut ui, f);
    key(&mut ui, f, Key::F(10));
    assert_eq!(*stepped.borrow(), 1, "o app que usa F10 num item continua com ele");
    assert!(overlay(&ui, f).is_none());
}

#[test]
fn shortcut_of_an_item_in_a_disabled_or_hidden_submenu() {
    let (mut ui, f) = setup();
    let bar = ui.add(MainMenu::default(), f);
    let edit = ui.add(MenuItem::new("Editar"), bar);
    let more = ui.add(MenuItem::new("Mais"), edit);
    let copy = ui.add(MenuItem::new("Copiar").with_shortcut("Ctrl+K"), more);
    let copied = clicks(&mut ui, copy);
    let ctrl = Modifiers { ctrl: true, ..Default::default() };
    key_mod(&mut ui, f, Key::Char('k'), ctrl);
    assert_eq!(*copied.borrow(), 1, "com tudo ligado, o atalho vale");
    ui.set_prop(edit, "enabled", false).unwrap();
    key_mod(&mut ui, f, Key::Char('k'), ctrl);
    assert_eq!(*copied.borrow(), 1, "o menu de cima desligado desliga o atalho de dentro");
    ui.set_prop(edit, "enabled", true).unwrap();
    ui.set_prop(more, "visible", false).unwrap();
    key_mod(&mut ui, f, Key::Char('k'), ctrl);
    assert_eq!(*copied.borrow(), 1, "o submenu escondido também");
}

fn popup_with(ui: &mut Ui, f: ComponentId, texts: &[&str]) -> (ComponentId, Vec<ComponentId>) {
    let menu = ui.add(PopupMenu::default(), f);
    let items = texts.iter().map(|t| ui.add(MenuItem::new(*t), menu)).collect();
    (menu, items)
}

#[test]
fn open_menu_home_end_and_first_letter() {
    let (mut ui, f) = setup();
    let (menu, items) = popup_with(&mut ui, f, &["Abrir", "Copiar", "Salvar", "Sair", "Zoom"]);
    let picked: Vec<_> = items.iter().map(|&i| clicks(&mut ui, i)).collect();
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*picked[4].borrow(), 1, "End marca o último");
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    key(&mut ui, f, Key::End);
    key(&mut ui, f, Key::Home);
    key(&mut ui, f, Key::Enter);
    assert_eq!(*picked[0].borrow(), 1, "Home marca o primeiro");
    // Sem `&`, a letra só marca o próximo que começa com ela (S: Salvar, depois Sair).
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    key(&mut ui, f, Key::Char('s'));
    key(&mut ui, f, Key::Char('s'));
    assert!(overlay(&ui, f).is_some(), "a letra sem & não escolhe sozinha");
    key(&mut ui, f, Key::Enter);
    assert_eq!((*picked[2].borrow(), *picked[3].borrow()), (0, 1), "a segunda vez vai ao Sair");
}

#[test]
fn open_menu_ampersand_letter_picks_the_item() {
    let (mut ui, f) = setup();
    let (menu, items) = popup_with(&mut ui, f, &["Abrir", "Sa&lvar", "Sair"]);
    let saved = clicks(&mut ui, items[1]);
    PopupMenu::popup(&mut ui, menu, PointF::new(20.0, 20.0));
    key(&mut ui, f, Key::Char('l'));
    assert_eq!(*saved.borrow(), 1, "a letra do & escolhe na hora");
    assert!(overlay(&ui, f).is_none());
}
