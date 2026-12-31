//! A pesquisa na lista aberta do ComboBox (`search`) e o texto livre (`free_text`): o filtro
//! por palavras, o teclado, os grupos, as opções desligadas e o `item_index` na lista inteira.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::{ComponentId, EventArgs, Key, KeyEvent, Modifiers, Ui};

use super::{ComboBox, ComboPopup, ComboSearch, search_items};
use crate::{Edit, Form};

/// Nomes inventados no formato "código-APELIDO — NOME".
const PEOPLE: [&str; 5] = ["10001-ADELIA — ADELIA SOUZA DE LIMA", "20002-BRUNO — BRUNO ALVES", "30003-CARLA — CARLA DIAS", "admin — Administrador", "Câmera do Açougue"];

const CITIES: &str = "Belo Horizonte;Brasília;Curitiba;Florianópolis;Fortaleza;Porto Alegre;Recife;Rio de Janeiro;Salvador;São Paulo";

struct Test {
    ui: Ui,
    form: ComponentId,
    combo: ComponentId,
    other: ComponentId,
    changes: Rc<RefCell<Vec<String>>>,
}

fn setup_with(combo: ComboBox) -> Test {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("teste", 400.0, 500.0));
    let combo = ui.add(combo, form);
    ui.control_mut(combo).unwrap().set_rect(10.0, 10.0, 200.0, 32.0);
    let other = ui.add(Edit::default(), form);
    ui.control_mut(other).unwrap().set_rect(10.0, 450.0, 200.0, 32.0);
    ui.layout();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    ui.on(combo, "on_change", move |_, _, args| {
        if let EventArgs::Text(t) = args {
            log.borrow_mut().push(t.clone());
        }
    });
    ui.set_focus(combo);
    Test { ui, form, combo, other, changes }
}

/// Um combo com `items` e a pesquisa sempre ligada.
fn searching(items: &str) -> Test {
    setup_with(ComboBox { items: aylis_core::texts(items.split(';')), search: ComboSearch::Always, ..Default::default() })
}

impl Test {
    fn combo(&self) -> &ComboBox {
        self.ui.get::<ComboBox>(self.combo).unwrap()
    }

    fn key(&mut self, key: Key) {
        self.ui.key_down(self.form, KeyEvent { key, ..Default::default() });
    }

    /// A tecla como vem do teclado: a tecla e, se ela escreve, o texto.
    fn press(&mut self, key: Key, text: &str) {
        self.key(key);
        self.ui.text_input(self.form, text);
    }

    fn type_text(&mut self, text: &str) {
        self.ui.text_input(self.form, text);
    }

    fn popup(&self) -> Option<&ComboPopup> {
        self.ui.get::<ComboPopup>(self.combo().popup?)
    }

    /// As linhas da lista aberta (`None`: fechada): o texto, com `#` na cabeça de grupo e `-`
    /// na opção desligada.
    fn rows(&self) -> Option<Vec<String>> {
        Some(
            self.popup()?
                .items
                .iter()
                .map(|r| match (r.item, r.enabled) {
                    (None, _) => format!("# {}", r.text),
                    (Some(_), false) => format!("- {}", r.text),
                    _ => r.text.clone(),
                })
                .collect(),
        )
    }

    /// O texto da linha marcada na lista aberta.
    fn marked(&self) -> Option<String> {
        let popup = self.popup()?;
        popup.hovered.map(|h| popup.items[h].text.clone())
    }

    fn height(&mut self) -> f32 {
        let popup = self.combo().popup.unwrap();
        self.ui.bounds(popup).unwrap().height
    }

    fn changes(&self) -> Vec<String> {
        self.changes.borrow().clone()
    }

    fn leave(&mut self) {
        self.ui.set_focus(self.other);
    }
}

#[test]
fn the_filter_matches_words_in_any_order_without_case_or_accents() {
    let find = |q: &str| search_items(&PEOPLE, &[], q);
    assert_eq!(find(""), [0, 1, 2, 3, 4], "vazio: todas");
    assert_eq!(find("souza"), [0]);
    assert_eq!(find("SOUZA adelia"), [0], "as palavras em qualquer ordem");
    assert_eq!(find("acougue"), [4], "sem acento");
    assert_eq!(find("30003"), [2]);
    assert_eq!(find("ad"), [3, 0], "a que começa com o digitado primeiro");
    assert!(find("xyz").is_empty());
    // Com grupos, cada trecho de grupo fica no lugar (e, dentro dele, as que começam primeiro).
    let groups = ["B", "A", "A", "B", "B"];
    assert_eq!(search_items(&PEOPLE, &groups, "a"), [0, 1, 2, 3, 4]);
    assert_eq!(search_items(&PEOPLE, &groups, "ad"), [0, 3]);
}

#[test]
fn auto_searches_only_above_the_threshold() {
    let c = ComboBox { items: aylis_core::texts(["a", "b", "c"]), ..Default::default() };
    assert_eq!(c.search, ComboSearch::Auto);
    assert!(!c.searching(), "3 opções: como era");
    let many = ComboBox { items: (0..11).map(|i| i.to_string()).collect(), ..Default::default() };
    assert!(many.searching(), "11 opções: pesquisa");
    assert!(!ComboBox { search: ComboSearch::Never, ..many }.searching());
    // Com 3 opções, uma letra não abre a lista: pula para a opção que começa com ela.
    let mut t = setup_with(ComboBox { items: aylis_core::texts(["Ana", "Beto", "Caio"]), ..Default::default() });
    t.type_text("b");
    assert!(!t.combo().is_open());
    assert_eq!(t.combo().item_index, 1);
}

#[test]
fn a_letter_opens_the_search_and_enter_picks() {
    let mut t = searching(CITIES);
    t.type_text("r");
    assert!(t.combo().is_open(), "a letra abre a lista já pesquisando");
    assert_eq!(t.combo().search_text(), "r");
    let rows = t.rows().unwrap();
    assert_eq!(&rows[..2], ["Recife", "Rio de Janeiro"], "as que começam com o digitado primeiro");
    assert!(!rows.contains(&"São Paulo".to_string()));
    assert_eq!(t.marked().as_deref(), Some("Recife"), "a primeira que casa fica marcada");
    t.key(Key::Down);
    assert_eq!(t.marked().as_deref(), Some("Rio de Janeiro"));
    t.key(Key::Enter);
    assert_eq!(t.combo().item_index, 7, "o índice na lista inteira");
    assert_eq!(t.combo().text(), "Rio de Janeiro");
    assert!(!t.combo().is_open(), "fechou");
    assert_eq!(t.combo().search_text(), "", "a pesquisa recomeça vazia");
    assert_eq!(t.changes(), ["Rio de Janeiro"]);
    // Aberta de novo pelo Enter: a escolhida marcada, todas à vista.
    t.key(Key::Enter);
    assert_eq!(t.rows().unwrap().len(), 10);
    assert_eq!(t.marked().as_deref(), Some("Rio de Janeiro"));
}

#[test]
fn the_height_stays_while_filtering_and_nothing_found_shows() {
    let mut t = searching(CITIES);
    t.key(Key::Enter);
    let open = t.height();
    t.type_text("sa");
    assert_eq!(t.rows().unwrap(), ["Salvador", "São Paulo"]);
    assert_eq!(t.height(), open, "a lista não encolhe enquanto filtra");
    t.type_text("x");
    assert!(t.rows().unwrap().is_empty(), "nenhuma casa");
    assert_eq!(t.marked(), None);
    t.key(Key::Enter);
    assert!(t.combo().is_open(), "o Enter sem marca não escolhe nem fecha");
    // O Backspace apaga a última letra e filtra de novo.
    t.key(Key::Backspace);
    assert_eq!(t.combo().search_text(), "sa");
    assert_eq!(t.rows().unwrap().len(), 2);
    // Esc fecha sem escolher.
    t.key(Key::Escape);
    assert!(!t.combo().is_open());
    assert_eq!(t.combo().item_index, -1);
    assert!(t.changes().is_empty());
}

/// O Tab aceita a opção marcada (quem digitou e viu a marcada espera que ela fique) e o foco
/// segue (decisão D4 do lote texto-entrada).
#[test]
fn tab_picks_the_marked_one_and_leaves() {
    let mut t = searching(CITIES);
    t.type_text("r");
    t.key(Key::Tab);
    assert!(!t.combo().is_open());
    assert_eq!(t.ui.focused(t.form), Some(t.other), "o foco seguiu");
    assert_eq!(t.combo().item_index, 6, "Recife, a marcada");
    assert_eq!(t.combo().search_text(), "");
}

#[test]
fn space_opens_and_then_separates_words() {
    let mut t = searching(CITIES);
    t.press(Key::Space, " ");
    assert!(t.combo().is_open(), "o Espaço abre");
    assert_eq!(t.combo().search_text(), "", "o espaço que abriu não entra na pesquisa");
    t.type_text("rio");
    t.press(Key::Space, " ");
    t.type_text("jan");
    assert_eq!(t.combo().search_text(), "rio jan");
    assert_eq!(t.rows().unwrap(), ["Rio de Janeiro"]);
}

#[test]
fn closed_arrows_change_the_choice_and_page_keys_walk_the_open_list() {
    let mut t = searching(CITIES);
    t.key(Key::Down);
    assert_eq!(t.combo().text(), "Belo Horizonte", "fechada, a seta troca a opção (como antes)");
    assert!(!t.combo().is_open());
    t.ui.key_down(t.form, KeyEvent { key: Key::Down, modifiers: Modifiers { alt: true, ..Default::default() }, ..Default::default() });
    assert!(t.combo().is_open(), "Alt+↓ abre");
    t.key(Key::Escape);
    t.ui.set_prop(t.combo, "drop_down_count", 4i64).unwrap();
    t.key(Key::F(4));
    assert!(t.combo().is_open(), "F4 abre");
    t.key(Key::PageDown);
    assert_eq!(t.marked().as_deref(), Some("Fortaleza"), "uma página (4 linhas) adiante");
    t.key(Key::PageUp);
    assert_eq!(t.marked().as_deref(), Some("Belo Horizonte"));
}

#[test]
fn groups_and_disabled_items_in_the_search() {
    let mut t = setup_with(ComboBox {
        items: aylis_core::texts(["Arroz", "Feijão", "Maçã", "Banana", "Alface"]),
        groups: aylis_core::texts(["Grãos", "Grãos", "Frutas", "Frutas", "Verduras"]),
        disabled_items: aylis_core::texts(["0"]),
        search: ComboSearch::Always,
        ..Default::default()
    });
    // A cabeça fica quando o grupo tem opção que casa.
    t.type_text("f");
    assert_eq!(t.rows().unwrap(), ["# Grãos", "Feijão", "# Verduras", "Alface"]);
    t.key(Key::Escape);
    // A opção desligada aparece, mas não se marca nem se escolhe.
    t.type_text("arroz");
    assert_eq!(t.rows().unwrap(), ["# Grãos", "- Arroz"]);
    assert_eq!(t.marked(), None);
    t.key(Key::Down);
    assert_eq!(t.marked(), None);
    t.key(Key::Enter);
    assert_eq!(t.combo().item_index, -1);
    t.key(Key::Escape);
    // O índice é o da lista inteira.
    t.type_text("alf");
    t.key(Key::Enter);
    assert_eq!(t.combo().item_index, 4);
    assert_eq!(t.changes(), ["Alface"]);
    // A acessibilidade lista todas.
    let items = aylis_core::AccessibleItems::access_items(t.combo(), &t.ui, t.combo);
    assert_eq!(items.len(), 5);
}

#[test]
fn free_text_accepts_typed_text_and_suggests() {
    let mut t = setup_with(ComboBox { items: aylis_core::texts(CITIES.split(';')), free_text: true, ..Default::default() });
    assert!(aylis_core::Component::accepts_text(t.combo()));
    t.type_text("Natal");
    assert!(!t.combo().is_open(), "nada casa");
    t.key(Key::Enter);
    assert_eq!(t.combo().item_index, -1);
    assert_eq!(t.combo().text(), "Natal");
    assert_eq!(t.combo().value(), "Natal");
    assert_eq!(t.ui.get_prop(t.combo, "value").unwrap(), aylis_core::PropValue::String("Natal".into()));
    assert_eq!(t.changes(), ["Natal"]);
    // As sugestões pela mesma regra (palavras em qualquer ordem): nenhuma marcada, o Enter
    // aceita o digitado; as setas escolhem.
    t.type_text("janeiro rio");
    assert_eq!(t.rows().unwrap(), ["Rio de Janeiro"]);
    assert_eq!(t.marked(), None);
    t.key(Key::Down);
    t.key(Key::Enter);
    assert_eq!(t.combo().item_index, 7);
    assert_eq!(t.combo().text(), "Rio de Janeiro");
    // O nome inteiro, sem acento nem maiúscula, vira a opção ao sair.
    t.type_text("sao paulo");
    t.leave();
    assert_eq!(t.combo().item_index, 9);
    assert_eq!(t.changes(), ["Natal", "Rio de Janeiro", "São Paulo"]);
    // Pelo código: um valor que não é opção vira o texto.
    t.ui.set_prop(t.combo, "value", "Goiânia").unwrap();
    assert_eq!(t.combo().item_index, -1);
    assert_eq!(t.combo().text(), "Goiânia");
    assert_eq!(t.combo().edit.text, "Goiânia");
}

/// Guarda os textos desenhados e conta os traços (a seta "v" são dois).
#[derive(Default)]
struct Texts {
    drawn: Vec<String>,
    lines: usize,
}

impl aylis_core::Canvas for Texts {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: aylis_core::RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: aylis_core::RectF, _: f32, _: &aylis_core::Brush) {}
    fn stroke_rect(&mut self, _: aylis_core::RectF, _: f32, _: &aylis_core::Stroke) {}
    fn fill_ellipse(&mut self, _: aylis_core::RectF, _: &aylis_core::Brush) {}
    fn stroke_ellipse(&mut self, _: aylis_core::RectF, _: &aylis_core::Stroke) {}
    fn draw_line(&mut self, _: aylis_core::PointF, _: aylis_core::PointF, _: &aylis_core::Stroke) {
        self.lines += 1;
    }
    fn draw_text(&mut self, text: &str, _: aylis_core::RectF, _: &aylis_core::TextStyle) {
        self.drawn.push(text.to_string());
    }
    fn measure_text(&mut self, text: &str, style: &aylis_core::TextStyle) -> aylis_core::SizeF {
        aylis_core::SizeF::new(text.chars().count() as f32 * style.font.size * 0.55, style.font.size * 1.3)
    }
}

fn paint(t: &mut Test) -> Texts {
    let mut canvas = Texts::default();
    t.ui.layout();
    t.ui.paint(t.form, &mut canvas);
    canvas
}

#[test]
fn the_search_line_paints_the_invite_the_text_and_nothing_found() {
    let mut t = searching(CITIES);
    t.ui.show(t.form).unwrap();
    t.key(Key::Enter);
    let c = paint(&mut t);
    assert!(c.drawn.iter().any(|s| s == super::SEARCH_PLACEHOLDER), "o convite: {:?}", c.drawn);
    t.type_text("zz");
    let c = paint(&mut t);
    assert!(c.drawn.iter().any(|s| s == "zz"));
    assert!(c.drawn.iter().any(|s| s == super::NOTHING_FOUND), "{:?}", c.drawn);
    // O convite próprio.
    t.key(Key::Escape);
    t.ui.set_prop(t.combo, "search_placeholder", "Nome ou código").unwrap();
    t.key(Key::Enter);
    assert!(paint(&mut t).drawn.iter().any(|s| s == "Nome ou código"));
}

#[test]
fn the_free_text_field_paints_inside_the_combo() {
    let mut t = setup_with(ComboBox { items: aylis_core::texts(CITIES.split(';')), free_text: true, placeholder: "Cidade".into(), ..Default::default() });
    t.ui.show(t.form).unwrap();
    // Com foco: o campo de texto (vazio, com o placeholder) e a seta por cima.
    let c = paint(&mut t);
    assert!(c.drawn.iter().any(|s| s == "Cidade"), "{:?}", c.drawn);
    assert!(c.lines >= 2, "a seta");
    t.type_text("Natal");
    t.key(Key::Enter);
    // Sem foco: o combo desenha o texto aceito.
    t.leave();
    let c = paint(&mut t);
    assert!(c.drawn.iter().any(|s| s == "Natal"), "{:?}", c.drawn);
    assert!(!t.combo().editing(false));
}
