//! As notificações no Linux (a `Notification`, o `show_balloon` do `TrayIcon`): o serviço
//! `org.freedesktop.Notifications` do D-Bus, que o GNOME, o KDE e os outros painéis têm.
//!
//! O número da notificação do app vira o do servidor (o `replaces_id`: mostrar de novo atualiza);
//! os botões são as `actions` (o corpo é a ação `default`); a imagem em PNG vai num arquivo da
//! pasta do usuário em execução (`XDG_RUNTIME_DIR`, apagado ao fechar a notificação); a fixa
//! (`ongoing`) é a `resident` sem prazo; o progresso é a dica `value`. O toque volta pelo
//! `ActionInvoked`, com o token de ativação do `ActivationToken` (o app traz a janela à frente no
//! Wayland). Os campos de texto (`inputs`) não existem nessa interface: ficam de fora.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use aylis_core::Poster;
use aylis_core::platform::{NotificationActivation, NotificationPriority, NotificationService, SystemNotification};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

const DESTINATION: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";

/// O que é preciso para entregar o toque: o que voltou do app (id, tag, componente) e os botões
/// que não abrem o app.
#[derive(Clone)]
struct Shown {
    app_id: u32,
    activation: NotificationActivation,
    background: Vec<String>,
    /// A imagem gravada para ela (sai quando ela fecha).
    image: Option<std::path::PathBuf>,
}

#[derive(Default)]
struct State {
    /// Pelo número do servidor.
    shown: HashMap<u32, Shown>,
    /// O token de ativação que chegou antes do `ActionInvoked` da mesma notificação.
    tokens: HashMap<u32, String>,
}

pub(crate) struct LinuxNotifications {
    poster: Poster,
    /// A conexão, aberta na primeira notificação (na partida, um D-Bus sem servidor de
    /// notificações atrasaria a abertura do app).
    conn: Option<Connection>,
    state: Arc<Mutex<State>>,
}

impl LinuxNotifications {
    pub(crate) fn new(poster: Poster) -> Self {
        Self { poster, conn: None, state: Arc::default() }
    }

    fn proxy(&mut self) -> Result<Proxy<'static>, String> {
        if self.conn.is_none() {
            let conn = Connection::session().map_err(|e| e.to_string())?;
            listen(&conn, self.state.clone(), self.poster.clone());
            self.conn = Some(conn);
        }
        let conn = self.conn.clone().ok_or_else(String::new)?;
        Proxy::new_owned(conn, DESTINATION, PATH, INTERFACE).map_err(|e| e.to_string())
    }

    fn server_id(&self, app_id: u32) -> Option<u32> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.shown.iter().find(|(_, s)| s.app_id == app_id).map(|(server, _)| *server)
    }
}

/// A dica de urgência da especificação: 0 baixa, 1 normal, 2 crítica.
fn urgency(priority: &NotificationPriority) -> u8 {
    match priority {
        NotificationPriority::Low => 0,
        NotificationPriority::High => 2,
        _ => 1,
    }
}

/// As ações na ordem da especificação (`[id, texto, id, texto...]`), com o corpo como `default`.
fn actions(n: &SystemNotification) -> Vec<String> {
    let mut out = vec!["default".to_string(), n.app_name.clone()];
    for (id, text) in &n.actions {
        out.push(id.clone());
        out.push(text.clone());
    }
    out
}

/// A imagem do app gravada para o servidor ler (`image-path`): o PNG já lido vai para a pasta do
/// usuário em execução; senão, o caminho dado.
fn image_file(n: &SystemNotification) -> Option<std::path::PathBuf> {
    if !n.image_png.is_empty() {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!("aylis-notification-{}-{}.png", std::process::id(), n.id));
        std::fs::write(&path, &n.image_png).ok()?;
        return Some(path);
    }
    None
}

impl NotificationService for LinuxNotifications {
    fn notify(&mut self, n: &SystemNotification) -> Result<(), String> {
        let replaces = self.server_id(n.id).unwrap_or(0);
        let written = image_file(n);
        let image = written.as_ref().map(|p| p.to_string_lossy().into_owned()).or_else(|| (!n.image.is_empty()).then(|| n.image.clone()));
        let mut hints: HashMap<&str, Value> = HashMap::from([("urgency", Value::U8(urgency(&n.priority)))]);
        if let Some(image) = &image {
            hints.insert("image-path", Value::from(image.clone()));
        }
        if n.ongoing {
            hints.insert("resident", Value::Bool(true));
        }
        if let Some(progress) = n.progress {
            hints.insert("value", Value::I32((progress.clamp(0.0, 1.0) * 100.0).round() as i32));
        }
        // O arquivo `.desktop` do app (o painel usa o ícone e as configurações dele).
        if !n.app_id.is_empty() {
            hints.insert("desktop-entry", Value::from(n.app_id.clone()));
        }
        let actions = actions(n);
        let actions: Vec<&str> = actions.iter().map(String::as_str).collect();
        // Sem prazo a fixa; as outras, o padrão do servidor (-1).
        let timeout: i32 = if n.ongoing { 0 } else { -1 };
        let proxy = self.proxy()?;
        let server: u32 = proxy.call("Notify", &(n.app_name.as_str(), replaces, "", n.title.as_str(), n.body.as_str(), actions, hints, timeout)).map_err(|e| e.to_string())?;
        let activation = NotificationActivation {
            id: n.id,
            tag: n.tag.clone(),
            component: n.component_path.clone(),
            component_id: n.component.map_or(0, |c| c.to_u64()),
            ..Default::default()
        };
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if replaces != 0 && replaces != server {
            state.shown.remove(&replaces);
        }
        let old = state.shown.insert(server, Shown { app_id: n.id, activation, background: n.background_actions.clone(), image: written.clone() });
        // A imagem anterior da mesma notificação (outro arquivo só se o número mudou).
        if let Some(old) = old.and_then(|o| o.image).filter(|o| Some(o) != written.as_ref()) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }

    fn cancel(&mut self, id: u32) -> Result<(), String> {
        let Some(server) = self.server_id(id) else { return Ok(()) };
        let _: () = self.proxy()?.call("CloseNotification", &(server,)).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn cancel_all(&mut self) -> Result<(), String> {
        let servers: Vec<u32> = self.state.lock().unwrap_or_else(|e| e.into_inner()).shown.keys().copied().collect();
        let proxy = self.proxy()?;
        for server in servers {
            let _: zbus::Result<()> = proxy.call("CloseNotification", &(server,));
        }
        Ok(())
    }
}

/// Os sinais do servidor numa thread: o token de ativação, o toque (vai ao `Ui`) e o fechamento
/// (a imagem gravada sai).
fn listen(conn: &Connection, state: Arc<Mutex<State>>, poster: Poster) {
    let Ok(proxy) = Proxy::new(conn, DESTINATION, PATH, INTERFACE) else { return };
    let (Ok(invoked), Ok(tokens), Ok(closed)) = (proxy.receive_signal("ActionInvoked"), proxy.receive_signal("ActivationToken"), proxy.receive_signal("NotificationClosed")) else { return };
    let token_state = state.clone();
    let _ = std::thread::Builder::new().name("aylis-notify-token".into()).spawn(move || {
        for message in tokens {
            if let Ok((server, token)) = message.body().deserialize::<(u32, String)>() {
                token_state.lock().unwrap_or_else(|e| e.into_inner()).tokens.insert(server, token);
            }
        }
    });
    let closed_state = state.clone();
    let _ = std::thread::Builder::new().name("aylis-notify-closed".into()).spawn(move || {
        for message in closed {
            if let Ok((server, _reason)) = message.body().deserialize::<(u32, u32)>() {
                let mut state = closed_state.lock().unwrap_or_else(|e| e.into_inner());
                state.tokens.remove(&server);
                if let Some(image) = state.shown.remove(&server).and_then(|s| s.image) {
                    let _ = std::fs::remove_file(image);
                }
            }
        }
    });
    let _ = std::thread::Builder::new().name("aylis-notify-invoked".into()).spawn(move || {
        for message in invoked {
            let Ok((server, action)) = message.body().deserialize::<(u32, String)>() else { continue };
            let (activation, token) = {
                let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
                let token = state.tokens.remove(&server);
                let Some(shown) = state.shown.get(&server) else { continue };
                let mut a = shown.activation.clone();
                a.background = shown.background.contains(&action);
                a.action = if action == "default" { String::new() } else { action };
                (a, token)
            };
            poster.post(move |ui| {
                // O token vale para o `bring_to_front` do handler (Wayland).
                if let Some(token) = token {
                    ui.set_activation_token(&token);
                }
                ui.fire_notification(&activation, false);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_the_default_action_and_the_buttons_follow() {
        let n = SystemNotification { app_name: "Gravador".into(), actions: vec![("stop".into(), "Parar".into())], ..Default::default() };
        assert_eq!(actions(&n), ["default", "Gravador", "stop", "Parar"]);
        assert_eq!(urgency(&NotificationPriority::High), 2);
        assert_eq!(urgency(&NotificationPriority::Low), 0);
    }

    /// Precisa da sessão gráfica (o servidor de notificações): `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn the_notification_reaches_the_server() {
        let poster = aylis_core::Ui::new().poster();
        let mut service = LinuxNotifications::new(poster);
        let n = SystemNotification { app_name: "Aylis".into(), title: "Teste do Aylis".into(), body: "Gravando".into(), id: 7, progress: Some(0.5), ..Default::default() };
        service.notify(&n).unwrap();
        assert!(service.server_id(7).is_some());
        // Mostrar de novo atualiza a mesma.
        let first = service.server_id(7);
        service.notify(&n).unwrap();
        assert_eq!(service.server_id(7), first);
        service.cancel(7).unwrap();
    }
}
