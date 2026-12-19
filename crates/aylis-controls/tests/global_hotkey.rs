//! GlobalHotkey: o atalho que vale com o app fora de foco. Aqui com um serviço falso (o do
//! sistema fica nos testes do `aylis-platform-winit`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::{Form, GlobalHotkey};
use aylis_core::keys::GlobalHotkeyService;
use aylis_core::*;

/// O que o serviço falso registrou: o atalho e o aviso de cada registro vivo.
type Registered = Arc<Mutex<Vec<(u32, Modifiers, Key, bool, Arc<dyn Fn() + Send + Sync>)>>>;

#[derive(Clone, Default)]
struct FakeHotkeys {
    registered: Registered,
    next: Arc<Mutex<u32>>,
    /// Quantos pedidos de registro chegaram.
    calls: Arc<Mutex<u32>>,
    /// O aviso de recusa do último pedido (o portal que responde depois).
    failed: Arc<Mutex<Option<Arc<dyn Fn(String) + Send + Sync>>>>,
}

/// Solta o registro `0` da lista quando sai de cena.
struct Registration(u32, Registered);

impl Drop for Registration {
    fn drop(&mut self) {
        self.1.lock().unwrap().retain(|r| r.0 != self.0);
    }
}

impl GlobalHotkeyService for FakeHotkeys {
    fn register(&mut self, modifiers: Modifiers, key: Key, swallow: bool, pressed: Box<dyn Fn() + Send + Sync>, failed: Box<dyn Fn(String) + Send + Sync>) -> Result<Box<dyn std::any::Any>, String> {
        *self.calls.lock().unwrap() += 1;
        *self.failed.lock().unwrap() = Some(Arc::from(failed));
        let mut list = self.registered.lock().unwrap();
        if list.iter().any(|r| r.1 == modifiers && r.2 == key) {
            return Err("o atalho já é usado por outro programa".into());
        }
        let mut next = self.next.lock().unwrap();
        *next += 1;
        list.push((*next, modifiers, key, swallow, Arc::from(pressed)));
        Ok(Box::new(Registration(*next, self.registered.clone())))
    }
}

fn scene() -> (Ui, ComponentId, FakeHotkeys) {
    let mut ui = Ui::new();
    let fake = FakeHotkeys::default();
    ui.install_global_hotkeys(Box::new(fake.clone()));
    let form = ui.add_root(Form::new("app", 200.0, 100.0));
    (ui, form, fake)
}

fn log_events(ui: &mut Ui, id: ComponentId) -> Rc<RefCell<Vec<String>>> {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_press", "on_error"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| {
            log.borrow_mut().push(match args {
                EventArgs::Text(t) => format!("{event}:{t}"),
                _ => event.to_string(),
            })
        });
    }
    log
}

#[test]
fn registers_presses_and_unregisters_when_freed() {
    let (mut ui, form, fake) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    let log = log_events(&mut ui, hk);
    ui.set_prop(hk, "shortcut", "Ctrl+Shift+F9").unwrap();
    ui.process_posted();
    {
        let list = fake.registered.lock().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].1, Modifiers { ctrl: true, shift: true, ..Default::default() });
        assert_eq!(list[0].2, Key::F(9));
        assert!(!list[0].3, "sem swallow");
    }
    // O aviso vem de outra thread e chega à tela pelo `post`.
    let pressed = fake.registered.lock().unwrap()[0].4.clone();
    std::thread::spawn(move || pressed()).join().unwrap();
    ui.process_posted();
    assert_eq!(log.borrow().as_slice(), ["on_press"]);
    // Trocar o atalho refaz o registro; o `swallow` vai ao serviço.
    ui.set_prop(hk, "swallow", true).unwrap();
    ui.process_posted();
    ui.set_prop(hk, "shortcut", "Alt+Space").unwrap();
    ui.process_posted();
    {
        let list = fake.registered.lock().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].2, list[0].3), (Key::Space, true));
    }
    ui.free(hk);
    assert!(fake.registered.lock().unwrap().is_empty(), "liberar desregistra");
}

#[test]
fn an_invalid_shortcut_fires_on_error() {
    let (mut ui, form, fake) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    let log = log_events(&mut ui, hk);
    ui.set_prop(hk, "shortcut", "Ctrl+NaoExiste").unwrap();
    ui.process_posted();
    assert_eq!(log.borrow().len(), 1);
    assert!(log.borrow()[0].starts_with("on_error:") && log.borrow()[0].contains("Ctrl+NaoExiste"), "{:?}", log.borrow());
    assert!(fake.registered.lock().unwrap().is_empty());
}

#[test]
fn disabled_does_not_register() {
    let (mut ui, form, fake) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    ui.set_prop(hk, "enabled", false).unwrap();
    ui.process_posted();
    ui.set_prop(hk, "shortcut", "Ctrl+Alt+K").unwrap();
    ui.process_posted();
    assert!(fake.registered.lock().unwrap().is_empty());
    assert!(!ui.get::<GlobalHotkey>(hk).unwrap().is_registered());
    ui.set_prop(hk, "enabled", true).unwrap();
    ui.process_posted();
    assert_eq!(fake.registered.lock().unwrap().len(), 1);
    ui.set_prop(hk, "enabled", false).unwrap();
    ui.process_posted();
    assert!(fake.registered.lock().unwrap().is_empty(), "desligar desregistra");
}

#[test]
fn the_same_shortcut_twice_fires_on_error_on_the_second() {
    let (mut ui, form, _fake) = scene();
    let a = ui.add(GlobalHotkey::default(), form);
    let b = ui.add(GlobalHotkey::default(), form);
    let log = log_events(&mut ui, b);
    ui.set_prop(a, "shortcut", "Ctrl+Alt+Shift+F24").unwrap();
    ui.process_posted();
    ui.set_prop(b, "shortcut", "Ctrl+Alt+Shift+F24").unwrap();
    ui.process_posted();
    assert!(ui.get::<GlobalHotkey>(a).unwrap().is_registered());
    assert_eq!(log.borrow().as_slice(), ["on_error:o atalho já é usado por outro programa"]);
}

/// O form carregado antes de a plataforma pôr o serviço: registra quando ele chega.
#[test]
fn registers_when_the_service_arrives() {
    let mut ui = Ui::new();
    let form = ui.add_root(Form::new("app", 200.0, 100.0));
    let hk = ui.add(GlobalHotkey::default(), form);
    ui.set_prop(hk, "shortcut", "Ctrl+F12").unwrap();
    ui.process_posted();
    assert!(!ui.get::<GlobalHotkey>(hk).unwrap().is_registered());
    let fake = FakeHotkeys::default();
    ui.install_global_hotkeys(Box::new(fake.clone()));
    assert!(ui.get::<GlobalHotkey>(hk).unwrap().is_registered());
    assert_eq!(fake.registered.lock().unwrap().len(), 1);
}

/// No designer nada é registrado.
#[test]
fn the_designer_does_not_register() {
    let (mut ui, form, fake) = scene();
    ui.set_design_mode(true);
    let hk = ui.add(GlobalHotkey::default(), form);
    ui.set_prop(hk, "shortcut", "Ctrl+Alt+J").unwrap();
    ui.process_posted();
    assert!(fake.registered.lock().unwrap().is_empty());
}

/// A plataforma sem o recurso (celular, navegador) recusa com a mensagem dela.
#[test]
fn an_unsupported_platform_fires_on_error() {
    let mut ui = Ui::new();
    ui.install_global_hotkeys(Box::new(aylis_core::keys::NoGlobalHotkeys("atalho global sem suporte nesta plataforma")));
    let form = ui.add_root(Form::new("app", 200.0, 100.0));
    let hk = ui.add(GlobalHotkey::default(), form);
    let log = log_events(&mut ui, hk);
    ui.set_prop(hk, "shortcut", "Ctrl+F1").unwrap();
    ui.process_posted();
    assert_eq!(log.borrow().as_slice(), ["on_error:atalho global sem suporte nesta plataforma"]);
}

#[test]
fn the_properties_and_events_are_in_the_registry() {
    let (mut ui, form, _) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    for (name, kind) in [("shortcut", PropKind::String), ("enabled", PropKind::Bool), ("swallow", PropKind::Bool)] {
        assert_eq!(ui.prop_info(hk, name).map(|p| p.kind), Some(kind), "{name}");
    }
    assert_eq!(ui.get_prop(hk, "enabled").unwrap(), PropValue::Bool(true));
    assert_eq!(ui.get_prop(hk, "swallow").unwrap(), PropValue::Bool(false));
    assert!(ui.prop_info(hk, "on_press").is_some() && ui.prop_info(hk, "on_error").is_some());
}

/// O form carregado (ou o código que muda várias propriedades seguidas) registra uma vez só, com
/// todas postas: no Wayland cada registro é uma pergunta ao usuário, e o atalho sem `swallow`
/// podia dar um `on_error` falso antes de o `swallow` chegar.
#[test]
fn several_properties_register_once() {
    let (mut ui, form, fake) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    ui.set_prop(hk, "enabled", true).unwrap();
    ui.set_prop(hk, "shortcut", "Ctrl+Alt+F7").unwrap();
    ui.set_prop(hk, "swallow", true).unwrap();
    assert_eq!(*fake.calls.lock().unwrap(), 0, "nada antes das propriedades da vez");
    ui.process_posted();
    assert_eq!(*fake.calls.lock().unwrap(), 1);
    let list = fake.registered.lock().unwrap();
    assert_eq!((list.len(), list[0].2, list[0].3), (1, Key::F(7), true));
}

/// O sistema que recusa depois do pedido (o portal do Wayland): o registro sai e o `on_error`
/// chega; a recusa de um registro antigo não conta.
#[test]
fn a_late_refusal_fires_on_error() {
    let (mut ui, form, fake) = scene();
    let hk = ui.add(GlobalHotkey::default(), form);
    let log = log_events(&mut ui, hk);
    ui.set_prop(hk, "shortcut", "Ctrl+Alt+F6").unwrap();
    ui.process_posted();
    let old = fake.failed.lock().unwrap().clone().unwrap();
    ui.set_prop(hk, "shortcut", "Ctrl+Alt+F5").unwrap();
    ui.process_posted();
    // A recusa do registro anterior chega atrasada: não derruba o de agora.
    std::thread::spawn(move || old("recusado".into())).join().unwrap();
    ui.process_posted();
    assert!(ui.get::<GlobalHotkey>(hk).unwrap().is_registered());
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    let failed = fake.failed.lock().unwrap().clone().unwrap();
    std::thread::spawn(move || failed("o usuário recusou o atalho".into())).join().unwrap();
    ui.process_posted();
    assert!(!ui.get::<GlobalHotkey>(hk).unwrap().is_registered());
    assert_eq!(log.borrow().as_slice(), ["on_error:o usuário recusou o atalho"]);
}
