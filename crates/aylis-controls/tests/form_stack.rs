//! O `FormStack` (issue 14 do GitHub): uma pilha de telas por aba, com a barra de abas sempre à
//! vista.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_controls::{BottomNavigation, Form, FormStack};
use aylis_core::platform::FormFactory;
use aylis_core::*;

/// Cria os forms pelo nome, como a fábrica do projeto.
struct Factory(Rc<RefCell<Vec<String>>>);

impl FormFactory for Factory {
    fn form_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn create_form(&mut self, ui: &mut Ui, name: &str) -> std::result::Result<ComponentId, String> {
        if name == "frmNada" {
            return Err("não existe".into());
        }
        self.0.borrow_mut().push(name.into());
        let form = ui.add_root(Form::new(name, 200.0, 200.0));
        ui.set_name(form, name).map_err(|e| e.to_string())?;
        let edit = ui.create("Edit", Some(form)).map_err(|e| e.to_string())?;
        ui.set_name(edit, "edtCampo").map_err(|e| e.to_string())?;
        Ok(form)
    }
}

struct Scene {
    ui: Ui,
    main: ComponentId,
    stack: ComponentId,
    nav: ComponentId,
    created: Rc<RefCell<Vec<String>>>,
}

impl Scene {
    fn new() -> Self {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let created = Rc::new(RefCell::new(Vec::new()));
        ui.services_mut().forms = Some(Box::new(Factory(created.clone())));
        let main = ui.add_root(Form::new("app", 360.0, 640.0));
        let nav = ui.add(BottomNavigation::default(), main);
        let stack = ui.add(FormStack::default(), main);
        ui.set_prop(stack, "tab_forms", ["frmInicio", "frmLista"]).unwrap();
        ui.set_prop(nav, "items", ["Início", "Lista"]).unwrap();
        ui.set_prop(nav, "form_stack", PropValue::Component(Some(stack))).unwrap();
        ui.show(main).unwrap();
        let mut s = Self { ui, main, stack, nav, created };
        s.settle();
        s
    }

    fn settle(&mut self) {
        self.ui.advance(0.01);
        self.ui.layout();
    }

    fn call(&mut self, method: &str, args: &[PropValue]) -> PropValue {
        let r = self.ui.invoke(self.stack, method, args).unwrap();
        self.settle();
        r
    }

    fn push(&mut self, form: &str) -> ComponentId {
        match self.call("push", &[form.into()]) {
            PropValue::Component(Some(id)) => id,
            other => panic!("{other:?}"),
        }
    }

    fn tap(&mut self, tab: usize) {
        let r = self.ui.absolute_rect(self.nav).unwrap();
        let p = PointF::new(r.x + r.width * (0.25 + 0.5 * tab as f32), r.center().y);
        let e = PointerEvent { position: p, ..Default::default() };
        self.ui.pointer_down(self.main, e);
        self.ui.pointer_up(self.main, e);
        self.settle();
    }

    /// Os forms à vista na pilha.
    fn visible(&self) -> Vec<String> {
        self.ui.children(self.stack).iter().filter(|&&c| self.ui.control(c).unwrap().visible()).map(|&c| self.ui.name(c).unwrap().to_string()).collect()
    }
}

#[test]
fn each_tab_keeps_its_stack_and_the_tab_bar_stays() {
    let mut s = Scene::new();
    assert_eq!(s.visible(), ["frmInicio"]);
    assert_eq!(*s.created.borrow(), ["frmInicio"], "a outra aba só nasce ao ser escolhida");
    s.tap(1);
    assert_eq!(s.visible(), ["frmLista"]);
    let detail = s.push("frmDetalhe");
    assert_eq!(s.visible(), ["frmDetalhe"]);
    // O detalhe ocupa a pilha, e a barra de abas continua embaixo.
    let (r, nav) = (s.ui.absolute_rect(detail).unwrap(), s.ui.absolute_rect(s.nav).unwrap());
    assert_eq!((r.width, r.bottom()), (360.0, nav.y));
    assert!(nav.bottom() == 640.0 && s.ui.control(s.nav).unwrap().visible());
    assert_eq!(s.ui.open_forms(), [s.main], "nenhuma janela nova");
    // Outra aba e de volta: a pilha ficou.
    s.tap(0);
    assert_eq!((s.visible(), s.call("depth", &[])), (vec!["frmInicio".to_string()], PropValue::Int(1)));
    s.tap(1);
    assert_eq!((s.visible(), s.call("depth", &[])), (vec!["frmDetalhe".to_string()], PropValue::Int(2)));
    // De novo na mesma aba: a primeira tela.
    s.push("frmItem");
    s.tap(1);
    assert_eq!((s.visible(), s.call("depth", &[])), (vec!["frmLista".to_string()], PropValue::Int(1)));
    assert_eq!(s.ui.parent(detail), None);
    assert_eq!(s.call("pop", &[]), PropValue::Bool(false), "a primeira não sai");
}

#[test]
fn a_screen_closes_like_a_form() {
    let mut s = Scene::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    s.ui.on(s.stack, "on_navigate", move |_, _, args| l.borrow_mut().push(format!("{args:?}")));
    let detail = s.push("frmDetalhe");
    let refuse = Rc::new(RefCell::new(true));
    let (r, l) = (refuse.clone(), log.clone());
    s.ui.on(detail, "on_close_query", move |ui, _, _| {
        if *r.borrow() {
            ui.cancel_close();
        }
    });
    s.ui.on(detail, "on_close", move |_, _, _| l.borrow_mut().push("on_close".into()));
    assert_eq!(s.call("pop", &[]), PropValue::Bool(false), "recusou");
    assert_eq!(s.visible(), ["frmDetalhe"]);
    *refuse.borrow_mut() = false;
    assert!(s.ui.close(detail), "o close da própria tela");
    s.settle();
    assert_eq!(s.visible(), ["frmInicio"]);
    assert_eq!(*log.borrow(), ["Value(Int(2))", "on_close", "Value(Int(1))"]);
    // A mesma tela volta (o form fechado é reaproveitado), e o campo dela também.
    assert_eq!(s.push("frmDetalhe"), detail);
    assert!(s.ui.find_in(detail, "edtCampo").is_some());
    // O `close_action` `free`.
    s.ui.set_prop(detail, "close_action", "free").unwrap();
    s.call("pop", &[]);
    s.settle();
    assert!(!s.ui.contains(detail));
}

#[test]
fn the_back_key_closes_the_top_screen_before_leaving_the_app() {
    let mut s = Scene::new();
    let left = Rc::new(RefCell::new(0));
    let back = |s: &mut Scene| {
        let l = left.clone();
        s.ui.back_pressed(move |_| *l.borrow_mut() += 1);
        s.settle();
    };
    s.push("frmDetalhe");
    back(&mut s);
    assert_eq!((s.visible(), *left.borrow()), (vec!["frmInicio".to_string()], 0));
    back(&mut s);
    assert_eq!((s.visible(), *left.borrow()), (vec!["frmInicio".to_string()], 1), "na primeira tela, o de sempre");
}

#[test]
fn the_same_screen_fits_in_two_tabs_and_the_focus_leaves_the_hidden_one() {
    let mut s = Scene::new();
    let first = s.push("frmDetalhe");
    let field = s.ui.find_in(first, "edtCampo").unwrap();
    s.ui.set_focus(field);
    s.tap(1);
    assert_ne!(s.ui.focused(s.main), Some(field), "o campo escondido não fica com o foco");
    let second = s.push("frmDetalhe");
    assert_ne!(first, second);
    assert_eq!(s.visible(), ["frmDetalhe2"]);
    assert_eq!(s.ui.form_class(second), Some("frmDetalhe"), "os handlers são os do frmDetalhe");
    s.call("pop", &[]);
    assert_eq!(s.ui.name(second), Some("frmDetalhe"));
    assert_eq!(s.push("frmDetalhe"), second, "reaproveitado");
    // A pilha liberada leva as telas.
    s.ui.free(s.stack);
    assert!(!s.ui.contains(first) && !s.ui.contains(second));
    s.settle();
}

#[test]
fn the_screens_slide_and_a_missing_form_is_an_error() {
    let mut s = Scene::new();
    let detail = s.ui.create_form("frmDetalhe").unwrap();
    s.ui.set_prop(detail, "transition", "slide_left").unwrap();
    FormStack::push_form(&mut s.ui, s.stack, detail).unwrap();
    s.settle();
    assert_eq!(s.visible(), ["frmInicio", "frmDetalhe"], "as duas enquanto desliza");
    s.ui.advance(1.0);
    s.ui.tick();
    assert_eq!(s.visible(), ["frmDetalhe"]);
    s.call("pop", &[]);
    assert_eq!((s.visible().len(), s.call("depth", &[])), (2, PropValue::Int(1)));
    s.ui.advance(1.0);
    s.ui.tick();
    assert_eq!(s.visible(), ["frmInicio"]);
    assert_eq!(s.ui.parent(detail), None);
    assert!(s.ui.invoke(s.stack, "push", &["frmNada".into()]).is_err());
    assert!(FormStack::push_form(&mut s.ui, s.stack, s.main).is_err());
    assert_eq!(s.visible(), ["frmInicio"]);
}
