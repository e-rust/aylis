//! GlobalHotkey: um atalho de teclado que vale com o app fora de foco (minimizado, na bandeja,
//! atrás de outra janela). Não visual, como o `Timer`.
//!
//! | Plataforma | Como |
//! |---|---|
//! | Windows | o `RegisterHotKey` numa thread de mensagens do Aylis; com `swallow`, o gancho de teclado de baixo nível, que filtra só essa combinação |
//! | Linux (X11) | o `XGrabKey` na janela raiz, numa conexão própria |
//! | Linux (Wayland) | o portal `org.freedesktop.portal.GlobalShortcuts` (o sistema pergunta ao usuário; a tecla é a que ele confirmar) |
//! | macOS | ainda não: `on_error` (a conferir num Mac) |
//! | Celular e navegador | `on_error` (sem suporte) |
//!
//! Mudar o `shortcut`, o `enabled` ou o `swallow` refaz o registro uma vez só, depois de postas
//! todas as propriedades da vez (o form carregado, ou o código que muda várias seguidas): no
//! Wayland cada registro é uma pergunta ao usuário, e no Windows o atalho sem `swallow` podia dar
//! um `on_error` falso antes de o `swallow` chegar. Liberar o componente desregistra (o registro
//! é um valor guardado nele, que desfaz ao sair). No designer, nada é registrado. O que o sistema
//! recusar depois do pedido (o portal do Wayland responde mais tarde) também chega ao
//! `on_error`.
//!
//! No Wayland, os atalhos do app vão numa sessão só do portal, pedidos juntos (uma pergunta ao
//! usuário para todos os da vez). A tecla que o usuário confirmou, ou trocou depois nas
//! configurações, chega no `on_assigned`; o aperto traz o token de ativação, e o `on_press` que
//! chama o `bring_to_front` traz a janela à frente de fato.

use std::any::Any;

use aylis_core::{Component, EventArgs, EventCtx, properties};

/// Atalho global de teclado.
pub struct GlobalHotkey {
    /// O atalho, no formato de sempre do Aylis (`Ctrl+Shift+F9`, `Alt+Space`, `Win+K`).
    pub shortcut: String,
    /// Desligado, o atalho não é registrado (fica livre para os outros programas).
    pub enabled: bool,
    /// Só no Windows: a tecla não chega a nenhum outro programa (nem aos que registraram o
    /// mesmo atalho antes, nem aos atalhos do sistema), por um gancho de teclado de baixo nível
    /// que filtra só essa combinação. Desligado, o `RegisterHotKey` de sempre: o atalho já
    /// registrado por outro programa dá `on_error`.
    pub swallow: bool,
    /// O que o atalho faz, para o usuário: no Wayland, o sistema mostra na lista de atalhos do
    /// app (vazio: o próprio `shortcut`).
    pub description: String,
    /// A tecla que vale de fato, em texto do sistema (no Wayland, a que o usuário confirmou ou
    /// trocou depois nas configurações; vazio até o sistema dizer). Muda com o `on_assigned`.
    assigned_shortcut: String,
    /// O registro de agora (soltá-lo desregistra).
    registration: Option<Box<dyn Any>>,
    /// Conta os registros: a recusa que chega depois só vale para o registro que a pediu.
    generation: u64,
    /// Um registro novo já foi marcado para depois das propriedades da vez.
    pending: bool,
}

impl Default for GlobalHotkey {
    fn default() -> Self {
        Self { shortcut: String::new(), enabled: true, swallow: false, description: String::new(), assigned_shortcut: String::new(), registration: None, generation: 0, pending: false }
    }
}

impl GlobalHotkey {
    /// A tecla que vale de fato, como o sistema a descreve (vazio até ele dizer; veja o
    /// `on_assigned`).
    pub fn assigned_shortcut(&self) -> &str {
        &self.assigned_shortcut
    }

    /// Se o atalho está registrado no sistema agora.
    pub fn is_registered(&self) -> bool {
        self.registration.is_some()
    }

    /// Registra o atalho de um `GlobalHotkey` criado pelo código com os campos já postos
    /// (pelo `set_prop`, ou carregado do form, o registro é sozinho).
    pub fn apply(ui: &mut aylis_core::Ui, id: aylis_core::ComponentId) {
        ui.send_message(id, &aylis_core::keys::GlobalHotkeyRetry);
    }

    /// Refaz o registro conforme as propriedades: solta o de antes e, ligado e fora do
    /// designer, pede o novo ao serviço (sem serviço ainda, espera por ele).
    fn refresh(&mut self, ctx: &mut EventCtx<'_>) {
        self.pending = false;
        self.registration = None;
        self.generation += 1;
        if ctx.ui.design_mode() || !self.enabled || self.shortcut.trim().is_empty() {
            return;
        }
        let Some((modifiers, key)) = aylis_core::keys::parse_shortcut(&self.shortcut) else {
            let message = aylis_core::messages::tf("atalho inválido: '{0}'", &[&self.shortcut]);
            ctx.fire("on_error", EventArgs::Text(message));
            return;
        };
        let id = ctx.id;
        let poster = ctx.ui.poster();
        let pressed = Box::new(move |press: aylis_core::keys::HotkeyPress| {
            poster.post(move |ui| {
                if ui.contains(id) && ui.get::<GlobalHotkey>(id).is_some_and(|h| h.registration.is_some()) {
                    // O handler que traz a janela à frente usa o token do aperto (Wayland).
                    if let Some(token) = press.activation_token {
                        ui.set_activation_token(&token);
                    }
                    ui.fire(id, "on_press", &EventArgs::None);
                }
            })
        });
        // A tecla que vale de fato (a confirmada no portal do Wayland).
        let poster = ctx.ui.poster();
        let assigned = Box::new(move |text: String| {
            poster.post(move |ui| {
                let changed = ui.get_mut::<GlobalHotkey>(id).is_some_and(|h| {
                    let changed = h.assigned_shortcut != text;
                    h.assigned_shortcut = text.clone();
                    changed
                });
                if changed {
                    ui.fire(id, "on_assigned", &EventArgs::Text(text));
                }
            })
        });
        // A recusa depois do pedido (o portal do Wayland): solta o registro e avisa, se ainda é
        // o mesmo.
        let generation = self.generation;
        let poster = ctx.ui.poster();
        let failed = Box::new(move |message: String| {
            poster.post(move |ui| {
                let current = ui.get_mut::<GlobalHotkey>(id).is_some_and(|h| {
                    let current = h.generation == generation && h.registration.is_some();
                    if current {
                        h.registration = None;
                    }
                    current
                });
                if current {
                    ui.fire(id, "on_error", &EventArgs::Text(message));
                }
            })
        });
        let name = ctx.ui.name(id).filter(|n| !n.is_empty()).map(str::to_string);
        let result = match ctx.ui.services_mut().global_hotkeys.as_mut() {
            Some(service) => service.register_request(aylis_core::keys::HotkeyRequest {
                modifiers,
                key,
                swallow: self.swallow,
                description: if self.description.trim().is_empty() { self.shortcut.clone() } else { self.description.clone() },
                id: name.unwrap_or_else(|| self.shortcut.clone()),
                pressed,
                failed,
                assigned,
            }),
            None => {
                ctx.ui.wait_for_global_hotkeys(id);
                return;
            }
        };
        match result {
            Ok(registration) => self.registration = Some(registration),
            Err(message) => ctx.fire("on_error", EventArgs::Text(message)),
        }
    }
}

impl Component for GlobalHotkey {
    fn class_name(&self) -> &'static str {
        "GlobalHotkey"
    }

    properties! {
        shortcut: String => "Behavior",
        enabled: bool => "Behavior",
        swallow: bool => "Behavior",
        description: String => "Behavior";
        events: on_press: (), on_error: String, on_assigned: String
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_press")
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if matches!(name, "shortcut" | "enabled" | "swallow" | "description") && !self.pending {
            // Um registro só, com todas as propriedades da vez postas.
            self.pending = true;
            let id = ctx.id;
            ctx.ui.poster().post(move |ui| {
                if ui.contains(id) && ui.get::<GlobalHotkey>(id).is_some_and(|h| h.pending) {
                    ui.send_message(id, &aylis_core::keys::GlobalHotkeyRetry);
                }
            });
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if message.downcast_ref::<aylis_core::keys::GlobalHotkeyRetry>().is_some() {
            self.refresh(ctx);
        }
    }
}
