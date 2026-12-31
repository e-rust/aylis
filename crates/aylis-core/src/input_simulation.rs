//! Teclado e mouse simulados para o sistema inteiro: o que o app manda chega ao programa em foco
//! como se alguém tivesse digitado e clicado (acesso remoto, automação, teclado virtual, atalhos
//! que escrevem um texto). Quem usa é o `InputSimulator`; a plataforma implementa o
//! [`InputSimulationService`], e só o app que liga o recurso leva o código.

use crate::{ComponentId, KeyCode, PointerButton, Ui};

/// Um evento simulado.
#[derive(Clone, Debug, PartialEq)]
pub enum SimulatedInput {
    /// O mouse na posição, em pixels da área de trabalho (todos os monitores; o canto do
    /// principal é o 0,0).
    Move { x: i32, y: i32 },
    /// O mouse a partir de onde está, em pixels.
    MoveBy { dx: i32, dy: i32 },
    Button { button: PointerButton, down: bool },
    /// A roda, em dentes: `y` positivo rola para baixo, `x` positivo para a direita. Um pedaço
    /// de dente (touchpad) vale.
    Wheel { x: f32, y: f32 },
    /// Uma tecla pela posição física, seja qual for o layout.
    Key { code: KeyCode, down: bool },
    /// Uma tecla pelo código do sistema em que o app roda, como o teclado a manda: o scancode do
    /// Windows (com o `0xE000` da estendida), o do evdev no Linux e o `kVK_` do macOS. É a tecla que
    /// veio de outra máquina, sem passar pelo [`KeyCode`].
    NativeKey { code: u32, down: bool },
    /// Um texto, caractere por caractere, seja qual for o layout do teclado.
    Text(String),
}

/// O que a plataforma avisa sobre a simulação aberta.
#[derive(Clone, Debug, PartialEq)]
pub enum InputSimulationState {
    /// Pronta: o que for mandado entra. (No Wayland, depois que o usuário permitiu.)
    Ready,
    /// Não abriu ou parou de valer, com o motivo para o usuário.
    Failed(String),
    /// O sistema recusou uma parte, com o motivo; a simulação continua aberta.
    Refused(String),
}

/// Uma simulação aberta. Soltar o valor encerra.
pub trait InputSimulation {
    /// Manda os eventos, na ordem. Não espera.
    fn send(&self, events: Vec<SimulatedInput>);
}

/// A entrada simulada da plataforma.
pub trait InputSimulationService {
    /// Abre a simulação. `state` é chamado em outra thread. O erro é a mensagem para o usuário.
    fn open(&mut self, state: Box<dyn Fn(InputSimulationState) + Send>) -> Result<Box<dyn InputSimulation>, String>;
}

/// O que está apertado por causa do app, para soltar tudo no fim: uma tecla Windows presa
/// transformaria cada `+` digitado depois em Win+`+`.
#[derive(Clone, Debug, Default)]
pub struct HeldInput {
    keys: Vec<KeyCode>,
    native: Vec<u32>,
    buttons: Vec<PointerButton>,
}

impl HeldInput {
    /// Anota `event`. `false`: não há o que mandar (soltar o que não está apertado). A tecla
    /// apertada de novo sem soltar é a repetição de quem segura, e vai.
    pub fn track(&mut self, event: &SimulatedInput) -> bool {
        fn change<T: PartialEq + Copy>(list: &mut Vec<T>, item: T, down: bool) -> bool {
            let held = list.iter().position(|i| *i == item);
            match (held, down) {
                (None, true) => list.push(item),
                (Some(i), false) => {
                    list.remove(i);
                }
                (None, false) => return false,
                (Some(_), true) => {}
            }
            true
        }
        match event {
            SimulatedInput::Key { code, down } => change(&mut self.keys, *code, *down),
            SimulatedInput::NativeKey { code, down } => change(&mut self.native, *code, *down),
            SimulatedInput::Button { button, down } => change(&mut self.buttons, *button, *down),
            _ => true,
        }
    }

    /// O que falta soltar, do último para o primeiro.
    pub fn release_all(&mut self) -> Vec<SimulatedInput> {
        let keys = std::mem::take(&mut self.keys).into_iter().rev().map(|code| SimulatedInput::Key { code, down: false });
        let buttons = std::mem::take(&mut self.buttons).into_iter().rev().map(|button| SimulatedInput::Button { button, down: false });
        let native = std::mem::take(&mut self.native).into_iter().rev().map(|code| SimulatedInput::NativeKey { code, down: false });
        keys.chain(native).chain(buttons).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.native.is_empty() && self.buttons.is_empty()
    }
}

/// A mensagem que o `InputSimulator` recebe quando o serviço chega (o form carregado antes do
/// `run`): abre agora.
#[derive(Clone, Copy, Debug)]
pub struct InputSimulationRetry;

#[derive(Default)]
struct Waiting(Vec<ComponentId>);

impl Ui {
    /// Põe o serviço da entrada simulada e avisa quem esperava por ele.
    pub fn install_input_simulation(&mut self, service: Box<dyn InputSimulationService>) {
        self.services_mut().input_simulation = Some(service);
        for id in std::mem::take(&mut self.extension::<Waiting>().0) {
            if self.contains(id) {
                self.send_message(id, &InputSimulationRetry);
            }
        }
    }

    /// O componente `id` quer simular e ainda não há serviço: recebe o [`InputSimulationRetry`]
    /// quando ele chegar.
    pub fn wait_for_input_simulation(&mut self, id: ComponentId) {
        let waiting = &mut self.extension::<Waiting>().0;
        if !waiting.contains(&id) {
            waiting.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_held_is_released() {
        let mut held = HeldInput::default();
        let key = |code, down| SimulatedInput::Key { code, down };
        let button = |down| SimulatedInput::Button { button: PointerButton::Secondary, down };
        assert!(held.track(&key(KeyCode::ControlLeft, true)));
        assert!(held.track(&key(KeyCode::Letter('A'), true)));
        assert!(held.track(&key(KeyCode::Letter('A'), true)), "a repetição de quem segura vai");
        assert!(held.track(&key(KeyCode::Letter('A'), false)));
        assert!(!held.track(&key(KeyCode::Letter('A'), false)), "soltar o que não está apertado, não");
        assert!(held.track(&button(true)));
        assert!(held.track(&SimulatedInput::NativeKey { code: 0xE05B, down: true }));
        assert_eq!(held.release_all(), vec![key(KeyCode::ControlLeft, false), SimulatedInput::NativeKey { code: 0xE05B, down: false }, button(false)]);
        assert!(held.is_empty());
    }
}
