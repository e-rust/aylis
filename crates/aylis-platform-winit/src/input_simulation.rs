//! O teclado e o mouse simulados (o `InputSimulator`), com a feature `input-simulation`. Cada
//! simulação aberta é uma thread dona do que o sistema dá: o `SendInput` do Windows, o XTEST do
//! X11, o portal `RemoteDesktop` do Wayland e os eventos do Quartz no macOS. Quem manda não
//! espera, e a ordem se mantém.

use std::sync::mpsc;

use aylis_core::input_simulation::{HeldInput, InputSimulation, InputSimulationService, InputSimulationState, SimulatedInput};
use aylis_core::{KeyCode, Ui};
use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;

#[cfg(all(target_os = "linux", not(target_os = "android")))]
#[path = "input_simulation_linux.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "input_simulation_mac.rs"]
mod imp;
#[cfg(windows)]
#[path = "input_simulation_win.rs"]
mod imp;

/// Põe o serviço da plataforma (e abre os dos forms carregados antes).
pub(crate) fn install(ui: &mut Ui) {
    if ui.services().input_simulation.is_none() {
        ui.install_input_simulation(Box::new(Service));
    }
}

/// O que cada sistema faz: abre (pode esperar o usuário, na thread) e entrega.
trait Backend: Sized {
    fn open() -> Result<Self, String>;
    /// O erro é o motivo da recusa, para o usuário.
    fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String>;
    /// O sistema encerrou a simulação (o usuário parou o compartilhamento, a tela bloqueou).
    fn closed(&self) -> bool {
        false
    }
}

/// O teclado e o mouse simulados sem `Ui`: para o processo sem tela ou a thread própria (o serviço
/// que comanda a máquina de longe). Com tela, o componente `InputSimulator` faz o mesmo sem esperar.
///
/// Tudo acontece **na thread que chama**. No Windows, a entrada vai para a área de trabalho dela
/// (`SetThreadDesktop`): a tela de bloqueio e a do UAC só aceitam de uma thread ligada à área delas.
/// Soltar o valor solta as teclas e os botões que ficaram apertados.
pub struct InputInjector {
    system: imp::System,
    held: HeldInput,
}

impl InputInjector {
    /// Abre a simulação. No Wayland, espera o usuário permitir na tela.
    pub fn open() -> Result<Self, String> {
        Ok(Self { system: Backend::open()?, held: HeldInput::default() })
    }

    /// Manda os eventos, na ordem, e volta com eles entregues. O erro é o motivo da recusa, para o
    /// usuário; depois dele, a simulação continua aberta.
    pub fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
        let events: Vec<SimulatedInput> = events.iter().filter(|e| self.held.track(e)).cloned().collect();
        if events.is_empty() { Ok(()) } else { self.system.send(&events) }
    }

    /// Solta o que ficou apertado.
    pub fn release_all(&mut self) -> Result<(), String> {
        let events = self.held.release_all();
        if events.is_empty() { Ok(()) } else { self.system.send(&events) }
    }

    /// O sistema encerrou a simulação (o usuário parou o compartilhamento no Wayland): abra outra.
    pub fn is_closed(&self) -> bool {
        self.system.closed()
    }
}

impl Drop for InputInjector {
    fn drop(&mut self) {
        let _ = self.release_all();
    }
}

struct Service;

struct Session(mpsc::Sender<Vec<SimulatedInput>>);

impl InputSimulation for Session {
    fn send(&self, events: Vec<SimulatedInput>) {
        let _ = self.0.send(events);
    }
}

impl InputSimulationService for Service {
    fn open(&mut self, state: Box<dyn Fn(InputSimulationState) + Send>) -> Result<Box<dyn InputSimulation>, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("aylis-input".into())
            .spawn(move || run::<imp::System>(&rx, &*state))
            .map_err(|e| e.to_string())?;
        // Soltar o `Session` fecha o canal: a thread entrega o que falta e termina.
        Ok(Box::new(Session(tx)))
    }
}

/// De quanto em quanto tempo conferir, parado, se o sistema encerrou a simulação.
const CLOSED_CHECK: std::time::Duration = std::time::Duration::from_secs(2);

fn run<B: Backend>(rx: &mpsc::Receiver<Vec<SimulatedInput>>, state: &dyn Fn(InputSimulationState)) {
    let mut backend = match B::open() {
        Ok(b) => b,
        Err(message) => return state(InputSimulationState::Failed(message)),
    };
    state(InputSimulationState::Ready);
    // A mesma recusa não se repete a cada evento (o mouse manda dezenas por segundo).
    let mut refused = String::new();
    loop {
        let events = match rx.recv_timeout(CLOSED_CHECK) {
            Ok(events) => events,
            Err(mpsc::RecvTimeoutError::Timeout) => Vec::new(),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        if backend.closed() {
            return state(InputSimulationState::Failed(aylis_core::messages::t("O sistema encerrou a simulação de teclado e mouse.")));
        }
        if events.is_empty() {
            continue;
        }
        match backend.send(&events) {
            Ok(()) => refused.clear(),
            Err(message) if message != refused => {
                refused.clone_from(&message);
                state(InputSimulationState::Refused(message));
            }
            Err(_) => {}
        }
    }
}

/// O código nativo de uma tecla (o scancode do Windows, com o `0xE000` da estendida; o evdev do
/// Linux; o `kVK_` do macOS), pela tabela do winit, a mesma dos eventos que chegam.
fn native_code(code: KeyCode) -> Option<u32> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CODES: OnceLock<HashMap<KeyCode, u32>> = OnceLock::new();
    CODES
        .get_or_init(|| {
            let mut out = HashMap::new();
            for native in (0..0x300).chain(0xE000..0xE100) {
                let physical = PhysicalKey::from_scancode(native);
                let code = crate::input::code(physical);
                if code != KeyCode::Unidentified {
                    // O código de volta: dois nativos podem dar na mesma tecla.
                    out.entry(code).or_insert_with(|| physical.to_scancode().unwrap_or(native));
                }
            }
            out
        })
        .get(&code)
        .copied()
}

fn unknown_key(code: KeyCode) -> String {
    aylis_core::messages::tf("A tecla '{0}' não existe.", &[&code.name()])
}

/// Junta os pedaços da roda (touchpad) em dentes inteiros, para o sistema que só aceita dentes.
#[derive(Default)]
#[cfg_attr(windows, allow(dead_code))]
struct WheelSteps {
    x: f32,
    y: f32,
}

#[cfg_attr(windows, allow(dead_code))]
impl WheelSteps {
    fn add(&mut self, x: f32, y: f32) -> (i32, i32) {
        self.x += x;
        self.y += y;
        let steps = (self.x.trunc(), self.y.trunc());
        self.x -= steps.0;
        self.y -= steps.1;
        (steps.0 as i32, steps.1 as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_common_key_has_a_native_code() {
        for name in ["KeyA", "KeyZ", "Digit0", "Digit9", "Enter", "Escape", "Space", "Tab", "Backspace", "ControlLeft", "ControlRight", "ShiftLeft", "AltLeft", "AltRight", "MetaLeft", "ArrowUp", "ArrowLeft", "Delete", "Home", "PageDown", "F1", "F12", "Numpad5", "NumpadEnter", "Slash", "IntlBackslash", "CapsLock"] {
            let code = KeyCode::from_name(name).unwrap();
            let native = native_code(code).unwrap_or_else(|| panic!("{name} sem código"));
            // Ida e volta: o código dado é o da mesma tecla.
            assert_eq!(crate::input::code(PhysicalKey::from_scancode(native)), code, "{name}: {native:#x}");
        }
    }

    #[test]
    fn wheel_pieces_add_up_to_steps() {
        let mut w = WheelSteps::default();
        assert_eq!(w.add(0.0, 0.5), (0, 0));
        assert_eq!(w.add(0.0, 0.75), (0, 1));
        assert_eq!(w.add(-1.5, 0.75), (-1, 1));
    }

    /// Uma simulação falsa: o que foi mandado antes de fechar sai na ordem, e a mesma recusa é
    /// avisada uma vez só.
    #[test]
    fn events_leave_in_order_and_a_refusal_is_told_once() {
        use std::sync::Mutex;
        static SENT: Mutex<Vec<SimulatedInput>> = Mutex::new(Vec::new());
        struct Fake;
        impl Backend for Fake {
            fn open() -> Result<Self, String> {
                Ok(Fake)
            }
            fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
                SENT.lock().unwrap().extend_from_slice(events);
                if matches!(events[0], SimulatedInput::MoveBy { .. }) { Err("não".into()) } else { Ok(()) }
            }
        }
        let (tx, rx) = mpsc::channel();
        let text = SimulatedInput::Text("a".into());
        let by = SimulatedInput::MoveBy { dx: 1, dy: 0 };
        tx.send(vec![text.clone()]).unwrap();
        tx.send(vec![by.clone()]).unwrap();
        tx.send(vec![by.clone()]).unwrap();
        drop(tx);
        let states = Mutex::new(Vec::new());
        run::<Fake>(&rx, &|s| states.lock().unwrap().push(s));
        assert_eq!(*SENT.lock().unwrap(), [text, by.clone(), by]);
        assert_eq!(*states.lock().unwrap(), [InputSimulationState::Ready, InputSimulationState::Refused("não".into())]);
    }
}
