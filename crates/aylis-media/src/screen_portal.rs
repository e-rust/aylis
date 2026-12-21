//! O portal ScreenCast (`org.freedesktop.portal.ScreenCast`): o usuário escolhe o monitor ou a
//! janela na tela do sistema, e o portal devolve o nó do PipeWire e a conexão (o `fd`) por onde
//! ele é lido. Vale no Wayland e no X11 com o portal instalado (GNOME, KDE, wlroots).

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.ScreenCast";

/// Os tipos de fonte do portal.
pub(crate) const SOURCE_MONITOR: u32 = 1;
pub(crate) const SOURCE_WINDOW: u32 = 2;
/// Os modos de cursor do portal.
pub(crate) const CURSOR_HIDDEN: u32 = 1;
pub(crate) const CURSOR_EMBEDDED: u32 = 2;

/// A sessão aberta: o fluxo do PipeWire e o que fecha a sessão (soltar fecha).
pub(crate) struct PortalStream {
    conn: Connection,
    session: String,
    /// A conexão com o PipeWire que o portal abriu para este app (só vê o nó escolhido).
    pub fd: OwnedFd,
    pub node: u32,
    /// O tamanho do que foi escolhido (o monitor ou a janela), quando o portal diz.
    pub size: Option<(u32, u32)>,
    /// A autorização guardada (o `restore_token`): na próxima vez, sem a tela de escolha.
    pub restore_token: String,
}

impl Drop for PortalStream {
    fn drop(&mut self) {
        if let Ok(path) = ObjectPath::try_from(self.session.as_str()) {
            if let Ok(proxy) = Proxy::new(&self.conn, DESTINATION, path, "org.freedesktop.portal.Session") {
                let _: Result<(), _> = proxy.call("Close", &());
            }
        }
    }
}

fn token() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    format!("aylis_cast{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// `/org/freedesktop/portal/desktop/request/<remetente>/<token>` (a regra da especificação).
fn request_path(sender: &str, token: &str) -> String {
    format!("{PATH}/request/{}/{token}", sender.trim_start_matches(':').replace('.', "_"))
}

/// Faz o pedido `method` e espera a resposta do portal (o usuário pode levar o tempo dele na
/// tela de escolha). O `Response` é assinado antes de pedir, para não se perder.
fn request(conn: &Connection, portal: &Proxy, method: &str, body: impl serde::Serialize + zbus::zvariant::DynamicType, token: &str) -> Result<HashMap<String, OwnedValue>, String> {
    let sender = conn.unique_name().ok_or("a conexão do D-Bus sem nome")?.to_string();
    let predicted = request_path(&sender, token);
    let proxy = Proxy::new(conn, DESTINATION, predicted.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
    let mut signals = proxy.receive_signal("Response").map_err(|e| e.to_string())?;
    let returned: OwnedObjectPath = portal.call(method, &body).map_err(|e| e.to_string())?;
    if returned.as_str() != predicted {
        let proxy = Proxy::new(conn, DESTINATION, returned.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
        signals = proxy.receive_signal("Response").map_err(|e| e.to_string())?;
    }
    let message = wait(signals).ok_or_else(|| aylis_core::messages::t("o portal não respondeu"))?;
    let (code, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize().map_err(|e| e.to_string())?;
    match code {
        0 => Ok(results),
        1 => Err(aylis_core::messages::t("o usuário cancelou a escolha da tela")),
        _ => Err(aylis_core::messages::t("o sistema recusou a captura da tela")),
    }
}

/// Os modos de cursor que o portal aceita (o `AvailableCursorModes`; 0 se não diz).
fn cursor_modes(portal: &Proxy) -> u32 {
    portal.get_property::<u32>("AvailableCursorModes").unwrap_or(0)
}

/// Abre a sessão: `types` (monitor, janela), o modo do cursor e a autorização guardada
/// (`restore_token`, vazia na primeira vez). Bloqueia até o usuário escolher.
pub(crate) fn open(types: u32, cursor: u32, restore_token: &str) -> Result<PortalStream, String> {
    let conn = Connection::session().map_err(|e| aylis_core::messages::tf("o portal do sistema não respondeu ({0})", &[&e]))?;
    let portal = Proxy::new(&conn, DESTINATION, PATH, INTERFACE).map_err(|e| e.to_string())?;
    let available = portal.get_property::<u32>("AvailableSourceTypes").map_err(|_| aylis_core::messages::t("A captura da tela não existe neste sistema."))?;
    let types = if types & available == 0 { available } else { types & available };
    let (request_token, session_token) = (token(), token());
    let options: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(request_token.as_str())), ("session_handle_token", Value::from(session_token.as_str()))]);
    let results = request(&conn, &portal, "CreateSession", (options,), &request_token)?;
    let session: String = match results.get("session_handle").map(|v| &**v) {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::ObjectPath(p)) => p.to_string(),
        _ => return Err("o portal não deu a sessão".into()),
    };
    let session_path = ObjectPath::try_from(session.as_str()).map_err(|e| e.to_string())?.into_owned();
    let mut stream = PortalStream { conn: conn.clone(), session: session.clone(), fd: dummy_fd()?, node: 0, size: None, restore_token: String::new() };
    // O cursor pedido, se o portal o aceita; senão, o que ele tiver.
    let modes = cursor_modes(&portal);
    let cursor = if modes == 0 || modes & cursor != 0 { cursor } else if modes & CURSOR_EMBEDDED != 0 { CURSOR_EMBEDDED } else { CURSOR_HIDDEN };
    let select_token = token();
    let mut select: HashMap<&str, Value> = HashMap::from([
        ("handle_token", Value::from(select_token.as_str())),
        ("types", Value::from(types)),
        ("multiple", Value::from(false)),
        // 2: a autorização vale até o usuário revogar (o `restore_token` volta no `Start`).
        ("persist_mode", Value::from(2u32)),
    ]);
    if modes != 0 {
        select.insert("cursor_mode", Value::from(cursor));
    }
    if !restore_token.is_empty() {
        select.insert("restore_token", Value::from(restore_token));
    }
    request(&conn, &portal, "SelectSources", (&session_path, select), &select_token)?;
    let start_token = token();
    let start: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(start_token.as_str()))]);
    let results = request(&conn, &portal, "Start", (&session_path, "", start), &start_token)?;
    if let Some(Value::Str(t)) = results.get("restore_token").map(|v| &**v) {
        stream.restore_token = t.to_string();
    }
    let streams = results.get("streams").ok_or_else(|| aylis_core::messages::t("o portal não deu a tela escolhida"))?;
    let streams: Vec<(u32, HashMap<String, OwnedValue>)> = streams.try_clone().map_err(|e| e.to_string())?.try_into().map_err(|e: zbus::zvariant::Error| e.to_string())?;
    let (node, props) = streams.into_iter().next().ok_or_else(|| aylis_core::messages::t("o portal não deu a tela escolhida"))?;
    stream.node = node;
    if let Some(Value::Structure(s)) = props.get("size").map(|v| &**v) {
        if let [Value::I32(w), Value::I32(h)] = s.fields() {
            stream.size = Some(((*w).max(0) as u32, (*h).max(0) as u32));
        }
    }
    let empty: HashMap<&str, Value> = HashMap::new();
    let fd: zbus::zvariant::OwnedFd = portal.call("OpenPipeWireRemote", &(&session_path, empty)).map_err(|e| e.to_string())?;
    stream.fd = fd.into();
    Ok(stream)
}

/// Um `fd` qualquer até o portal dar o de verdade (o `PortalStream` fecha a sessão ao soltar,
/// mesmo se o pedido parar no meio).
fn dummy_fd() -> Result<OwnedFd, String> {
    std::fs::File::open("/dev/null").map(OwnedFd::from).map_err(|e| e.to_string())
}

/// A resposta do portal, esperada até 600 s (a escolha da tela fica com o usuário; um portal que caiu
/// não responde nunca). Passado o prazo, a espera fica numa thread até a conexão fechar.
fn wait(mut signals: zbus::blocking::proxy::SignalIterator<'static>) -> Option<zbus::message::Message> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("aylis-portal".into()).spawn(move || {
        let _ = tx.send(signals.next());
    }).ok()?;
    rx.recv_timeout(std::time::Duration::from_secs(600)).ok().flatten()
}
