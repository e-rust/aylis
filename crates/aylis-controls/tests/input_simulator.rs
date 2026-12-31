//! O `InputSimulator` com um serviço de mentira: nada chega ao teclado nem ao mouse de verdade.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aylis_controls::*;
use aylis_core::input_simulation::*;
use aylis_core::*;

type State = Arc<Mutex<Option<Box<dyn Fn(InputSimulationState) + Send>>>>;

#[derive(Clone, Default)]
struct Fake {
    sent: Rc<RefCell<Vec<SimulatedInput>>>,
    state: State,
}

struct FakeSession(Rc<RefCell<Vec<SimulatedInput>>>);

impl InputSimulation for FakeSession {
    fn send(&self, events: Vec<SimulatedInput>) {
        self.0.borrow_mut().extend(events);
    }
}

impl InputSimulationService for Fake {
    fn open(&mut self, state: Box<dyn Fn(InputSimulationState) + Send>) -> Result<Box<dyn InputSimulation>, String> {
        *self.state.lock().unwrap() = Some(state);
        Ok(Box::new(FakeSession(self.sent.clone())))
    }
}

fn setup() -> (Ui, ComponentId, Fake, Rc<RefCell<Vec<String>>>) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 100.0, 100.0));
    let id = ui.add(InputSimulator::default(), form);
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_ready", "on_error"] {
        let log = log.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push(format!("{event} {}", if let EventArgs::Text(t) = args { t } else { "" })));
    }
    (ui, id, Fake::default(), log)
}

fn tell(ui: &mut Ui, fake: &Fake, state: InputSimulationState) {
    fake.state.lock().unwrap().as_ref().expect("aberta")(state);
    ui.process_posted();
}

fn key(code: KeyCode, down: bool) -> SimulatedInput {
    SimulatedInput::Key { code, down }
}

#[test]
fn it_opens_when_the_service_comes_and_sends_after_ready() {
    let (mut ui, id, fake, log) = setup();
    ui.set_prop(id, "active", PropValue::Bool(true)).unwrap();
    assert!(ui.invoke(id, "press_shortcut", &["Ctrl+C".into()]).is_err(), "ainda não abriu");
    ui.install_input_simulation(Box::new(fake.clone()));
    tell(&mut ui, &fake, InputSimulationState::Ready);
    assert_eq!(*log.borrow(), ["on_ready "]);
    ui.invoke(id, "press_shortcut", &["Ctrl+Shift+S".into()]).unwrap();
    let (ctrl, shift, s) = (KeyCode::ControlLeft, KeyCode::ShiftLeft, KeyCode::Letter('S'));
    assert_eq!(*fake.sent.borrow(), [key(ctrl, true), key(shift, true), key(s, true), key(s, false), key(shift, false), key(ctrl, false)]);
    fake.sent.borrow_mut().clear();
    assert!(ui.invoke(id, "press_shortcut", &["Ctrl+Nada".into()]).is_err());
    assert!(fake.sent.borrow().is_empty(), "nada pela metade");
    ui.invoke(id, "native_key", &[PropValue::Int(0xE05B), PropValue::Bool(true)]).unwrap();
    ui.invoke(id, "native_key", &[PropValue::Int(0xE05B), PropValue::Bool(false)]).unwrap();
    let native = |down| SimulatedInput::NativeKey { code: 0xE05B, down };
    assert_eq!(fake.sent.take(), [native(true), native(false)]);
    ui.invoke(id, "click", &["secondary".into()]).unwrap();
    ui.invoke(id, "type_text", &["olá".into()]).unwrap();
    let button = |down| SimulatedInput::Button { button: PointerButton::Secondary, down };
    assert_eq!(*fake.sent.borrow(), [button(true), button(false), SimulatedInput::Text("olá".into())]);
}

#[test]
fn what_is_held_is_released_at_the_end() {
    let (mut ui, id, fake, log) = setup();
    ui.install_input_simulation(Box::new(fake.clone()));
    ui.set_prop(id, "active", PropValue::Bool(true)).unwrap();
    tell(&mut ui, &fake, InputSimulationState::Ready);
    ui.invoke(id, "key_down", &["MetaLeft".into()]).unwrap();
    fake.sent.borrow_mut().clear();
    ui.set_prop(id, "active", PropValue::Bool(false)).unwrap();
    assert_eq!(*fake.sent.borrow(), [key(KeyCode::MetaLeft, false)]);
    // Aberta de novo, o sistema encerra: avisa e desliga.
    ui.set_prop(id, "active", PropValue::Bool(true)).unwrap();
    tell(&mut ui, &fake, InputSimulationState::Failed("negado".into()));
    assert_eq!(*log.borrow(), ["on_ready ", "on_error negado"]);
    assert_eq!(ui.get_prop(id, "active").unwrap(), PropValue::Bool(false));
}
