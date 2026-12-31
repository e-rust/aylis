//! O [`InputSimulator`]: digitar e clicar em qualquer programa, no lugar do usuário.

use std::any::Any;

use aylis_core::input_simulation::{HeldInput, InputSimulation, InputSimulationRetry, InputSimulationState, SimulatedInput};
use aylis_core::prop::{PropEnum, PropKind};
use aylis_core::{Component, EventArgs, EventCtx, KeyCode, MethodInfo, PointerButton, PropValue, properties};

/// Teclado e mouse simulados no sistema inteiro: o que o app manda chega ao programa em foco como
/// se o usuário tivesse digitado e clicado. É a peça de quem controla outra máquina, automatiza
/// um programa que não tem API ou faz um teclado virtual. Dentro do próprio app, não precisa
/// dele: use o acesso tipado e, nos testes, os roteiros.
///
/// Nasce desligado, e só o app que usa a classe leva o código (a feature `input-simulation`).
/// Ligue o `active`, espere o `on_ready` e mande:
///
/// - `move_to(x, y)` em pixels da área de trabalho (os do `Screen.cursor_pos`), `move_by(dx, dy)`;
/// - `button_down`, `button_up` e `click` com o botão (`primary`, `secondary`, `middle`, `back`,
///   `forward`);
/// - `wheel(x, y)` em dentes: `y` positivo rola para baixo;
/// - `key_down`, `key_up` e `key_press` com a tecla física pelo nome do [`KeyCode`] (`KeyA`,
///   `Enter`, `ControlLeft`): a posição no teclado, seja qual for o layout;
/// - `native_key(code, down)`: a tecla pelo código do sistema (o scancode), como outra máquina a mandou;
/// - `press_shortcut("Ctrl+Shift+S")`: a combinação inteira;
/// - `type_text("Olá")`: o texto, seja qual for o layout.
///
/// Nada disso espera: os eventos saem na ordem, por uma thread. O que ficou apertado é solto ao
/// desligar o `active`, ao liberar o componente e no `release_all()`.
///
/// | Plataforma | Como |
/// |---|---|
/// | Windows | o `SendInput`. Um programa aberto como administrador só aceita de um app também elevado, e a tela do UAC e a de bloqueio não aceitam |
/// | Linux X11 | a extensão XTEST |
/// | Linux Wayland | o portal `RemoteDesktop`: o sistema pergunta ao usuário, e o Aylis guarda a resposta para não perguntar de novo. Sem o portal (alguns compositores), o `on_error` |
/// | macOS | os eventos do Quartz; o app precisa da permissão de Acessibilidade, que o sistema pede na primeira vez |
/// | Celular e navegador | nada (`available` falso) |
#[derive(Default)]
pub struct InputSimulator {
    /// Abre a simulação; desligar solta o que ficou apertado e fecha.
    pub active: bool,
    ready: bool,
    held: HeldInput,
    session: Option<Box<dyn InputSimulation>>,
    /// Muda a cada abertura: a resposta de uma já fechada não vale.
    generation: u64,
}

impl InputSimulator {
    /// A simulação está aberta e aceita eventos.
    pub fn is_ready(&self) -> bool {
        self.ready && self.session.is_some()
    }

    /// Manda os eventos, na ordem. O erro, sem a simulação aberta.
    pub fn send(&mut self, events: Vec<SimulatedInput>) -> Result<(), String> {
        let ready = self.ready;
        let Some(session) = self.session.as_ref().filter(|_| ready) else {
            return Err(aylis_core::messages::t("A simulação de teclado e mouse não está aberta: ligue o active e espere o on_ready."));
        };
        let events: Vec<SimulatedInput> = events.into_iter().filter(|e| self.held.track(e)).collect();
        if !events.is_empty() {
            session.send(events);
        }
        Ok(())
    }

    /// O mouse na posição, em pixels da área de trabalho.
    pub fn move_to(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.send(vec![SimulatedInput::Move { x, y }])
    }

    /// O mouse a partir de onde está.
    pub fn move_by(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        self.send(vec![SimulatedInput::MoveBy { dx, dy }])
    }

    pub fn button_down(&mut self, button: PointerButton) -> Result<(), String> {
        self.send(vec![SimulatedInput::Button { button, down: true }])
    }

    pub fn button_up(&mut self, button: PointerButton) -> Result<(), String> {
        self.send(vec![SimulatedInput::Button { button, down: false }])
    }

    /// Aperta e solta o botão, onde o mouse está. Duas vezes seguidas são o duplo clique.
    pub fn click(&mut self, button: PointerButton) -> Result<(), String> {
        self.send(vec![SimulatedInput::Button { button, down: true }, SimulatedInput::Button { button, down: false }])
    }

    /// A roda, em dentes: `y` positivo rola para baixo; `x` positivo, para a direita.
    pub fn wheel(&mut self, x: f32, y: f32) -> Result<(), String> {
        self.send(vec![SimulatedInput::Wheel { x, y }])
    }

    pub fn key_down(&mut self, code: KeyCode) -> Result<(), String> {
        self.send(vec![SimulatedInput::Key { code, down: true }])
    }

    pub fn key_up(&mut self, code: KeyCode) -> Result<(), String> {
        self.send(vec![SimulatedInput::Key { code, down: false }])
    }

    /// A tecla pelo código do sistema (o scancode do Windows, com o `0xE000` da estendida; o do evdev
    /// no Linux; o `kVK_` do macOS): a que veio assim de outra máquina.
    pub fn native_key(&mut self, code: u32, down: bool) -> Result<(), String> {
        self.send(vec![SimulatedInput::NativeKey { code, down }])
    }

    /// Aperta e solta a tecla.
    pub fn key_press(&mut self, code: KeyCode) -> Result<(), String> {
        self.send(vec![SimulatedInput::Key { code, down: true }, SimulatedInput::Key { code, down: false }])
    }

    /// Uma combinação inteira (`Ctrl+C`, `Alt+F4`, `Win+R`): aperta na ordem e solta ao contrário.
    pub fn press_shortcut(&mut self, shortcut: &str) -> Result<(), String> {
        let codes = shortcut_codes(shortcut)?;
        let key = |down| move |code: KeyCode| SimulatedInput::Key { code, down };
        let events = codes.iter().copied().map(key(true)).chain(codes.iter().rev().copied().map(key(false))).collect();
        self.send(events)
    }

    /// Digita o texto, seja qual for o layout. A quebra de linha é o Enter.
    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        self.send(vec![SimulatedInput::Text(text.to_string())])
    }

    /// Solta as teclas e os botões que ficaram apertados.
    pub fn release_all(&mut self) {
        let events = self.held.release_all();
        if let Some(session) = self.session.as_ref().filter(|_| !events.is_empty()) {
            session.send(events);
        }
    }

    fn available(&self) -> bool {
        cfg!(any(windows, target_os = "macos", all(target_os = "linux", not(target_os = "android"))))
    }

    fn set_b(&mut self, _: bool) {}

    fn close(&mut self) {
        self.release_all();
        self.session = None;
        self.ready = false;
        self.generation += 1;
    }

    fn open(&mut self, ctx: &mut EventCtx<'_>) {
        self.close();
        let (id, generation, poster) = (ctx.id, self.generation, ctx.ui.poster());
        let state = Box::new(move |state: InputSimulationState| {
            poster.post(move |ui| {
                let current = ui.contains(id)
                    && ui.get_mut::<InputSimulator>(id).is_some_and(|s| {
                        let current = s.generation == generation && s.session.is_some();
                        if current {
                            match &state {
                                InputSimulationState::Ready => s.ready = true,
                                InputSimulationState::Failed(_) => {
                                    s.close();
                                    s.active = false;
                                }
                                InputSimulationState::Refused(_) => {}
                            }
                        }
                        current
                    });
                if current {
                    match state {
                        InputSimulationState::Ready => ui.fire(id, "on_ready", &EventArgs::None),
                        InputSimulationState::Failed(m) | InputSimulationState::Refused(m) => ui.fire(id, "on_error", &EventArgs::Text(m)),
                    };
                }
            })
        });
        match ctx.ui.services_mut().input_simulation.as_mut() {
            Some(service) => match service.open(state) {
                Ok(session) => self.session = Some(session),
                Err(message) => {
                    self.active = false;
                    ctx.fire("on_error", EventArgs::Text(message));
                }
            },
            None => ctx.ui.wait_for_input_simulation(ctx.id),
        }
    }
}

impl Drop for InputSimulator {
    fn drop(&mut self) {
        self.release_all();
    }
}

/// As teclas de um atalho escrito (`Ctrl+Shift+S`), na ordem de apertar.
fn shortcut_codes(text: &str) -> Result<Vec<KeyCode>, String> {
    let unknown = |part: &str| aylis_core::messages::tf("A tecla '{0}' não existe.", &[&part]);
    // O `+` como tecla (`Ctrl++`) fica no fim, depois do separador.
    let (head, plus) = match text.trim().strip_suffix("++") {
        Some(head) => (head, true),
        None => (text.trim(), false),
    };
    let mut out = Vec::new();
    for part in head.split('+').map(str::trim) {
        out.push(key_code(part).ok_or_else(|| unknown(part))?);
    }
    if plus {
        out.push(KeyCode::NumpadAdd);
    }
    Ok(out)
}

/// Uma tecla pelo nome do [`KeyCode`] ou pelo que se escreve num atalho (`Ctrl`, `S`, `5`, `Esc`).
fn key_code(name: &str) -> Option<KeyCode> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => Some(KeyCode::Letter(c)),
            c @ '0'..='9' => Some(KeyCode::Digit(c as u8 - b'0')),
            '-' => Some(KeyCode::Minus),
            '=' => Some(KeyCode::Equal),
            ',' => Some(KeyCode::Comma),
            '.' => Some(KeyCode::Period),
            _ => None,
        };
    }
    Some(match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => KeyCode::ControlLeft,
        "shift" => KeyCode::ShiftLeft,
        "alt" | "option" => KeyCode::AltLeft,
        "altgr" => KeyCode::AltRight,
        "win" | "meta" | "super" | "cmd" | "command" => KeyCode::MetaLeft,
        "esc" => KeyCode::Escape,
        "del" => KeyCode::Delete,
        "ins" => KeyCode::Insert,
        "left" => KeyCode::ArrowLeft,
        "right" => KeyCode::ArrowRight,
        "up" => KeyCode::ArrowUp,
        "down" => KeyCode::ArrowDown,
        _ => {
            // `enter`, `f5` e `pageup` valem como `Enter`, `F5` e `PageUp`.
            return KeyCode::from_name(name).or_else(|| KeyCode::all().into_iter().find(|k| k.name().eq_ignore_ascii_case(name)));
        }
    })
}

impl Component for InputSimulator {
    fn class_name(&self) -> &'static str {
        "InputSimulator"
    }

    properties! {
        active: bool => "Behavior";
        events: on_ready: (), on_error: String;
        computed: available: bool => available / set_b
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_ready")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const BUTTON: PropKind = PropKind::Enum(PointerButton::NAMES);
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("is_ready", &[], Some(PropKind::Bool)),
            MethodInfo::new("move_to", &[PropKind::Int, PropKind::Int], None).params(&["x", "y"]),
            MethodInfo::new("move_by", &[PropKind::Int, PropKind::Int], None).params(&["dx", "dy"]),
            MethodInfo::new("button_down", &[BUTTON], None).params(&["button"]).types(&["PointerButton"], ""),
            MethodInfo::new("button_up", &[BUTTON], None).params(&["button"]).types(&["PointerButton"], ""),
            MethodInfo::new("click", &[BUTTON], None).params(&["button"]).types(&["PointerButton"], ""),
            MethodInfo::new("wheel", &[PropKind::Float, PropKind::Float], None).params(&["x", "y"]),
            MethodInfo::new("key_down", &[PropKind::String], None).params(&["key"]),
            MethodInfo::new("key_up", &[PropKind::String], None).params(&["key"]),
            MethodInfo::new("key_press", &[PropKind::String], None).params(&["key"]),
            MethodInfo::new("native_key", &[PropKind::Int, PropKind::Bool], None).params(&["code", "down"]),
            MethodInfo::new("press_shortcut", &[PropKind::String], None).params(&["shortcut"]),
            MethodInfo::new("type_text", &[PropKind::String], None).params(&["text"]),
            MethodInfo::new("release_all", &[], None),
        ];
        METHODS
    }

    fn invoke(&mut self, _ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let number = |i: usize| args.get(i).and_then(|v| v.to_f32().ok()).unwrap_or(0.0);
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        let int = |i: usize| number(i).round() as i32;
        let button = || args.first().unwrap_or(&PropValue::Null).to_enum::<PointerButton>().map_err(|e| e.to_string());
        let key = || {
            let name = text(0);
            key_code(&name).ok_or_else(|| aylis_core::messages::tf("A tecla '{0}' não existe.", &[&name]))
        };
        match method {
            "is_ready" => return Ok(PropValue::Bool(self.is_ready())),
            "move_to" => self.move_to(int(0), int(1))?,
            "move_by" => self.move_by(int(0), int(1))?,
            "button_down" => self.button_down(button()?)?,
            "button_up" => self.button_up(button()?)?,
            "click" => self.click(button()?)?,
            "wheel" => self.wheel(number(0), number(1))?,
            "key_down" => self.key_down(key()?)?,
            "key_up" => self.key_up(key()?)?,
            "key_press" => self.key_press(key()?)?,
            "native_key" => self.native_key(int(0).max(0) as u32, args.get(1).and_then(|v| v.to_bool().ok()).unwrap_or(false))?,
            "press_shortcut" => self.press_shortcut(&text(0))?,
            "type_text" => self.type_text(&text(0))?,
            "release_all" => self.release_all(),
            _ => return Err(format!("InputSimulator não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        // No designer, nunca: a IDE digitaria nos outros programas.
        if name != "active" || ctx.ui.design_mode() {
            return;
        }
        if self.active { self.open(ctx) } else { self.close() }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if message.downcast_ref::<InputSimulationRetry>().is_some() && self.active && self.session.is_none() {
            self.open(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_become_physical_keys() {
        assert_eq!(shortcut_codes("Ctrl+Shift+S").unwrap(), [KeyCode::ControlLeft, KeyCode::ShiftLeft, KeyCode::Letter('S')]);
        assert_eq!(shortcut_codes("alt+f4").unwrap(), [KeyCode::AltLeft, KeyCode::F(4)]);
        assert_eq!(shortcut_codes("Ctrl++").unwrap(), [KeyCode::ControlLeft, KeyCode::NumpadAdd]);
        assert_eq!(shortcut_codes("Enter").unwrap(), [KeyCode::Enter]);
        assert!(shortcut_codes("Ctrl+Xis").is_err());
        assert!(shortcut_codes("").is_err());
    }
}
