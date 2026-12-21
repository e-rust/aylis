//! Canal de desenvolvimento (só com a feature `dev`, que a IDE liga ao executar; a publicação
//! nunca): o app conecta na IDE, no endereço embutido nele na compilação, e atende os comandos
//! dela — os do Inspetor do app (`tree`, `props`, `set`, `highlight`...), o hot reload
//! (`reload`: um form, o tema ou as traduções, como texto), o rastro de eventos (`trace`) e o
//! que os testes pedem (`snapshot`, `close`). Sem variável de ambiente, parâmetro nem endereço
//! na URL: só a IDE que tem a chave privada e o segredo do projeto fala com o app (veja
//! `aylis-devlink`). Sem a IDE aberta, o app tenta de novo em silêncio.
//!
//! Cada mensagem é um comando com `"id"`; a resposta é `{"id": .., "ok": ..}` ou
//! `{"id": .., "error": ".."}`. O rastro vai sozinho: `{"trace": "..."}`.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use aylis_core::{ComponentId, Ui};
use aylis_devlink::Target;
use serde_json::{Value, json};

thread_local! {
    /// O último texto de cada form recebido (para o próximo mudar só o que mudou).
    static PREVIOUS: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::new(HashMap::new());
}

/// O alvo embutido pelo `build.rs` (`aylis_dev.json`), lido uma vez.
static TARGET: OnceLock<Option<Target>> = OnceLock::new();

/// Guarda o alvo embutido no executável (vazio fora da feature `dev`).
pub(crate) fn set_embedded(text: &str) {
    let _ = TARGET.set(serde_json::from_str::<Value>(text).ok().and_then(|v| Target::from_json(&v)));
}

/// O alvo do canal, se o app foi compilado pela IDE com `dev`.
pub(crate) fn target() -> Option<Target> {
    TARGET.get().cloned().flatten()
}

/// Atende um comando da IDE (na thread da interface).
pub(crate) fn answer(ui: &mut Ui, mix: &BTreeMap<String, String>, command: &Value) -> Value {
    let id = command.get("id").cloned().unwrap_or(Value::Null);
    let result = match command.get("cmd").and_then(Value::as_str) {
        Some("reload") => reload(ui, mix, command),
        Some("trace") => trace(ui, command),
        Some("profile") => {
            if command.get("on").and_then(Value::as_bool).unwrap_or(false) {
                aylis_core::profile::start();
                // As amostras da pilha desta thread (a da interface): a árvore de chamadas.
                #[cfg(all(windows, any(target_arch = "x86_64", target_arch = "aarch64")))]
                aylis_platform_winit::sampler::start();
            } else {
                aylis_core::profile::stop();
                #[cfg(all(windows, any(target_arch = "x86_64", target_arch = "aarch64")))]
                aylis_platform_winit::sampler::stop();
            }
            Ok(Value::Null)
        }
        Some("profile_take") => Ok(profile_take()),
        Some("dialog_result") => dialog_result(ui, command),
        Some("drop_files") => drop_files(ui, command),
        Some("snapshot") => snapshot(ui, command),
        Some("close") => {
            ui.request_close();
            Ok(Value::Null)
        }
        // A IDE olha de fora: a senha sai mascarada (o Inspetor, o `app_command` do MCP).
        _ => aylis_automation::execute_outside(ui, command),
    };
    match result {
        Ok(v) => json!({ "id": id, "ok": v }),
        Err(e) => json!({ "id": id, "error": e }),
    }
}

/// `{"cmd": "reload", "kind": "form"|"theme"|"locale", "name": "frmX", "text": "..."}`.
fn reload(ui: &mut Ui, mix: &BTreeMap<String, String>, command: &Value) -> Result<Value, String> {
    let text = command.get("text").and_then(Value::as_str).ok_or("falta \"text\"")?;
    let kind = command.get("kind").and_then(Value::as_str).unwrap_or("form");
    let done = match kind {
        "form" => {
            let name = command.get("name").and_then(Value::as_str).ok_or("falta \"name\"")?;
            let previous = PREVIOUS.with(|p| p.borrow().get(&name.to_lowercase()).cloned());
            let done = aylis_project::apply_change(ui, aylis_project::Change::Form { name, previous: previous.as_deref() }, text)?;
            PREVIOUS.with(|p| p.borrow_mut().insert(name.to_lowercase(), text.to_string()));
            done
        }
        "theme" => aylis_project::apply_change(ui, aylis_project::Change::Theme { mix }, text)?,
        "locale" => aylis_project::apply_change(ui, aylis_project::Change::Locale, text)?,
        other => return Err(format!("reload: tipo desconhecido '{other}'")),
    };
    log(&format!("aylis: {done}"));
    Ok(Value::String(done))
}

/// `{"cmd": "trace", "on": true}`: liga o rastro de eventos (cada evento com handler vai para
/// a IDE). `"events": ["on_click", ...]` deixa só esses eventos; `"exclude": ["on_timer"]` tira
/// esses (o nome do evento, ou `componente.evento`): um `Timer` de 40 ms enchia a saída e os
/// eventos que interessam sumiam (o relatório do player de música, 21/11).
fn trace(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    let on = command.get("on").and_then(Value::as_bool).unwrap_or(false);
    let names = |key: &str| -> Vec<String> {
        command.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_lowercase).collect()).unwrap_or_default()
    };
    let (only, exclude) = (names("events"), names("exclude"));
    if on {
        ui.set_event_trace(Some(move |ui: &Ui, id: ComponentId, event: &str, handler: &str| {
            let matches = |list: &[String]| {
                let event = event.to_lowercase();
                let full = format!("{}.{event}", ui.name(id).unwrap_or_default().to_lowercase());
                list.iter().any(|n| *n == event || *n == full)
            };
            if (!only.is_empty() && !matches(&only)) || matches(&exclude) {
                return;
            }
            let handler = if handler.is_empty() { "(código)" } else { handler };
            let line = format!("evento {}.{event} → {handler}", ui.path_of(id));
            // No navegador, também no console (no desktop a saída já vai para a IDE).
            #[cfg(target_arch = "wasm32")]
            log(&line);
            send_trace(line);
        }));
    } else {
        ui.set_event_trace(None::<fn(&Ui, ComponentId, &str, &str)>);
    }
    Ok(Value::Null)
}

/// As respostas guardadas para os próximos diálogos de arquivo ([`dialog_result`]).
type Scripted = std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<Vec<String>>>>;

/// Responde o próximo diálogo de arquivo no lugar do sistema.
struct ScriptedDialogs {
    queue: Scripted,
    system: Option<Box<dyn aylis_core::platform::FileDialogService>>,
}

impl aylis_core::platform::FileDialogService for ScriptedDialogs {
    fn show(&mut self, options: aylis_core::platform::FileDialogOptions, done: Box<dyn FnOnce(Vec<String>) + Send>) {
        let answer = self.queue.lock().ok().and_then(|mut q| q.pop_front());
        match (answer, self.system.as_mut()) {
            (Some(paths), _) => done(paths),
            (None, Some(system)) => system.show(options, done),
            (None, None) => done(Vec::new()),
        }
    }
}

thread_local! {
    static SCRIPTED: std::cell::RefCell<Option<Scripted>> = const { std::cell::RefCell::new(None) };
}

/// `{"cmd": "dialog_result", "files": ["/m/a.mp3"]}`: o próximo `OpenDialog`/`SaveDialog` não
/// abre a janela do sistema e devolve esses caminhos (`[]`: cancelado). Só no app com a feature
/// `dev` (o canal da IDE): a janela do sistema não é controlável pelo MCP, e o "abrir arquivo"
/// do app não se testava (o relatório do player de música, 21/11). Várias chamadas enfileiram.
fn dialog_result(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    let files: Vec<String> = command.get("files").and_then(Value::as_array).ok_or("falta \"files\" (a lista de caminhos; [] cancela)")?.iter().filter_map(Value::as_str).map(str::to_string).collect();
    let queue = SCRIPTED.with(|s| s.borrow().clone());
    let queue = match queue {
        Some(q) => q,
        None => {
            let q: Scripted = Default::default();
            let system = ui.services_mut().file_dialogs.take();
            ui.services_mut().file_dialogs = Some(Box::new(ScriptedDialogs { queue: q.clone(), system }));
            SCRIPTED.with(|s| *s.borrow_mut() = Some(q.clone()));
            q
        }
    };
    queue.lock().map_err(|e| e.to_string())?.push_back(files);
    Ok(Value::Null)
}

/// `{"cmd": "drop_files", "target": "frmPrincipal", "files": [...], "x": 10, "y": 20}`: como se o
/// usuário soltasse os arquivos naquele ponto do form (sem `x`/`y`, no meio). Devolve se algum
/// controle (ou o `on_files_drop` do form) aceitou.
fn drop_files(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    let target = command.get("target").ok_or("falta \"target\" (o form)")?;
    let id = aylis_automation::resolve(ui, target)?;
    let root = ui.root_of(id);
    let files: Vec<String> = command.get("files").and_then(Value::as_array).ok_or("falta \"files\"")?.iter().filter_map(Value::as_str).map(str::to_string).collect();
    ui.layout();
    let size = ui.control(root).map(|c| c.bounds()).unwrap_or_default();
    let coord = |k: &str, half: f32| command.get(k).and_then(Value::as_f64).map_or(half, |v| v as f32);
    let at = aylis_core::PointF::new(coord("x", size.width / 2.0), coord("y", size.height / 2.0));
    Ok(Value::Bool(ui.drop_files(root, at, files)))
}

/// `{"cmd": "profile_take"}`: os blocos medidos desde a última vez (veja
/// [`aylis_core::profile::to_json`]), com a memória do app nesse instante.
fn profile_take() -> Value {
    #[cfg(not(target_arch = "wasm32"))]
    aylis_core::profile::sample("memória", crate::dev_memory::live_bytes() as f64);
    // As imagens guardadas pelos renderizadores: quantas e quanto ocupam.
    let images = aylis_core::image_cache::stats();
    aylis_core::profile::sample("imagens no cache", images.iter().map(|s| s.images).sum::<usize>() as f64);
    aylis_core::profile::sample("memória das imagens", images.iter().map(|s| s.bytes).sum::<usize>() as f64);
    let (spans, samples, dropped) = aylis_core::profile::take();
    let stacks = aylis_core::profile::take_stacks();
    serde_json::from_str(&aylis_core::profile::to_json(&spans, &samples, &stacks, dropped)).unwrap_or(Value::Null)
}

/// `{"cmd": "snapshot", "form": "frmX"}`: a tela em PNG (base64), para os testes que a IDE
/// (ou o roteiro de teste) conduz pelo canal. Com `"target"`, só aquele componente (um
/// cartão, uma lista), como está na tela.
fn snapshot(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    if let Some(target) = command.get("target").filter(|t| !t.is_null()) {
        let id = aylis_automation::resolve(ui, target)?;
        ui.layout();
        // Sem o cursor de texto e o realce do mouse do momento (B03).
        ui.set_still_picture(true);
        let image = ui.snapshot(id, 1.0);
        ui.set_still_picture(false);
        let image = image.ok_or("sem desenho fora da tela nesta plataforma")?;
        let aylis_core::ImageSource::Encoded(png) = image.source() else { return Err("falha ao gerar o PNG".into()) };
        return Ok(Value::String(base64(png)));
    }
    let form = match command.get("form").filter(|f| !f.is_null()) {
        Some(f) => aylis_automation::resolve(ui, f)?,
        None => *ui.open_forms().first().ok_or("nenhum form aberto")?,
    };
    ui.layout();
    let (w, h) = ui.control(form).map_or((800.0, 600.0), |cb| (cb.width(), cb.height()));
    let background = ui.theme().color("background");
    // Com vista nativa (o WebView), a foto é a da janela de verdade: o desenho fora da tela
    // não tem o que o navegador pinta (o relatório do Tabernáculo, W10).
    if !ui.native_views(form).is_empty() {
        let captured = ui.services_mut().window_capture.as_mut().and_then(|c| c.capture(form));
        if let Some((cw, ch, pixels)) = captured {
            let image = aylis_core::Image::rgba(cw, ch, pixels);
            let service = ui.services_mut().offscreen.take().ok_or("sem desenho fora da tela nesta plataforma")?;
            let png = service.render_png(w as u32, h as u32, 1.0, background, &mut |c: &mut dyn aylis_core::Canvas| {
                c.draw_image(&image, aylis_core::RectF::new(0.0, 0.0, cw as f32, ch as f32), aylis_core::RectF::new(0.0, 0.0, w, h), 1.0);
            });
            ui.services_mut().offscreen = Some(service);
            return Ok(Value::String(base64(&png.ok_or("falha ao gerar o PNG")?)));
        }
    }
    // O serviço sai do `Ui` durante o desenho (a pintura precisa do `Ui` inteiro).
    let service = ui.services_mut().offscreen.take().ok_or("sem desenho fora da tela nesta plataforma")?;
    ui.set_still_picture(true);
    let png = service.render_png(w as u32, h as u32, 1.0, background, &mut |c: &mut dyn aylis_core::Canvas| ui.paint(form, c));
    ui.set_still_picture(false);
    ui.services_mut().offscreen = Some(service);
    Ok(Value::String(base64(&png.ok_or("falha ao gerar o PNG")?)))
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn log(line: &str) {
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&line.into());
    #[cfg(not(target_arch = "wasm32"))]
    aylis_core::stderr_line!("{line}");
}

/// Quem é o app, na primeira mensagem do aperto de mão.
fn hello(ui: &Ui) -> String {
    // O canal liga antes de a janela abrir: o form principal, se ainda não há form aberto.
    let form = ui.open_forms().first().copied().or_else(|| ui.main_form());
    let project = form.and_then(|f| ui.name(f).map(str::to_string)).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let pid = std::process::id();
    #[cfg(target_arch = "wasm32")]
    let pid = 0;
    json!({ "project": project, "pid": pid }).to_string()
}

#[cfg(not(target_arch = "wasm32"))]
static TRACE_OUT: std::sync::Mutex<Option<std::sync::mpsc::Sender<String>>> = std::sync::Mutex::new(None);

#[cfg(not(target_arch = "wasm32"))]
fn send_trace(line: String) {
    push(json!({ "trace": line }).to_string());
}

/// Uma mensagem que vai à IDE sem pedido (o rastro, os handlers que rodaram). Antes de o canal
/// abrir, espera na fila e vai quando ele abrir.
#[cfg(not(target_arch = "wasm32"))]
fn push(text: String) {
    if let Some(tx) = TRACE_OUT.lock().ok().and_then(|t| t.clone()) {
        let _ = tx.send(text);
    }
}

/// O nome com que um handler é avisado: `frmClientes.btnSalvar_click`, pelo form de quem
/// disparou (o nome da classe do form, como o Profiler mostra); sem form, só o handler.
fn handler_key(ui: &Ui, component: ComponentId, handler: &str) -> String {
    let form = ui.form_of(component);
    match ui.form_class(form).or_else(|| ui.name(form)).filter(|f| !f.is_empty()) {
        Some(form) => format!("{form}.{handler}"),
        None => handler.to_string(),
    }
}

/// A cobertura de handlers (4b): o primeiro disparo de cada handler com nome vai à IDE
/// (`{"handler": "frmX.btnSalvar_click"}`), que soma entre as execuções. Um aviso por handler
/// por execução: o custo é o de uma consulta num conjunto por evento.
fn watch_handlers(ui: &mut Ui) {
    let mut seen = std::collections::HashSet::new();
    ui.add_observer(move |ui, activity| {
        let aylis_core::activity::Activity::Event { component, handler, .. } = activity else { return };
        if handler.is_empty() {
            return;
        }
        let key = handler_key(ui, *component, handler);
        if seen.insert(key.clone()) {
            push(json!({ "handler": key }).to_string());
        }
    });
}

/// A porta do `--aylis-dev-port N` da linha de comando, se a IDE passou.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn dev_port_arg(args: impl IntoIterator<Item = String>) -> Option<u16> {
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if arg == "--aylis-dev-port" {
            return it.next().and_then(|p| p.parse().ok());
        }
    }
    None
}

/// Conecta na IDE e passa a atender os comandos dela (numa thread; sem a IDE, tenta de novo
/// em silêncio).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn connect(ui: &Ui, mut target: Target, mix: BTreeMap<String, String>) {
    use std::sync::mpsc;
    // A IDE abriu o canal noutra porta (a do projeto estava ocupada): ela avisa pelo argumento
    // `--aylis-dev-port N` (nunca por variável de ambiente, decidido pelo autor em 14/11).
    if let Some(port) = dev_port_arg(std::env::args())
        && let Some((host, _)) = target.address.rsplit_once(':')
    {
        target.address = format!("{host}:{port}");
    }
    use std::time::Duration;
    let poster = ui.poster();
    let (trace_tx, trace_rx) = mpsc::channel::<String>();
    if let Ok(mut t) = TRACE_OUT.lock() {
        *t = Some(trace_tx);
    }
    poster.post(watch_handlers);
    aylis_devlink::client::run(
        target,
        hello(ui),
        move |text| {
            let command: Value = match serde_json::from_str(text) {
                Ok(v) => v,
                Err(e) => return Some(json!({ "error": format!("JSON inválido: {e}") }).to_string()),
            };
            let id = command.get("id").cloned().unwrap_or(Value::Null);
            let (tx, rx) = mpsc::channel::<Value>();
            let mix = mix.clone();
            poster.post(move |ui| {
                let _ = tx.send(answer(ui, &mix, &command));
            });
            let reply = rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| json!({ "id": id, "error": "o aplicativo não respondeu" }));
            Some(reply.to_string())
        },
        trace_rx,
    );
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// O canal no navegador: o socket, o aperto de mão em andamento e a sessão.
    static WEB: std::cell::RefCell<WebLink> = const { std::cell::RefCell::new(WebLink { socket: None, init: None, session: None }) };
}

#[cfg(target_arch = "wasm32")]
struct WebLink {
    socket: Option<web_sys::WebSocket>,
    init: Option<aylis_devlink::Initiator>,
    session: Option<aylis_devlink::Session>,
}

#[cfg(target_arch = "wasm32")]
fn web_send(text: &str) {
    WEB.with(|w| {
        let mut w = w.borrow_mut();
        let (Some(socket), Some(session)) = (w.socket.clone(), w.session.as_mut()) else { return };
        if let Ok(frames) = session.seal(text) {
            for f in frames {
                let _ = socket.send_with_u8_array(&f);
            }
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn send_trace(line: String) {
    web_send(&json!({ "trace": line }).to_string());
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// O que foi avisado antes de o canal abrir (os handlers que rodaram): vai quando abrir.
    static PENDING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Uma linha do `stderr_line!` (um aviso do Aylis) na saída da IDE: no navegador não há stderr
/// que a IDE leia, como no desktop. Vai como as linhas do rastro.
#[cfg(target_arch = "wasm32")]
pub(crate) fn send_line(line: &str) {
    push(json!({ "trace": line }).to_string());
}

/// Uma mensagem que vai à IDE sem pedido; antes de o canal abrir, espera.
#[cfg(target_arch = "wasm32")]
fn push(text: String) {
    if WEB.with(|w| w.borrow().session.is_some()) {
        web_send(&text);
    } else {
        PENDING.with(|p| p.borrow_mut().push(text));
    }
}

/// No navegador: o WebSocket da página, aberto já com o laço de eventos rodando; quando cai
/// (ou a IDE não está aberta), tenta de novo depois de uns segundos.
#[cfg(target_arch = "wasm32")]
pub(crate) fn connect(ui: &Ui, target: Target, mix: BTreeMap<String, String>) {
    ui.poster().post(watch_handlers);
    ui.poster().post(move |ui| open_socket(ui, target, mix));
}

#[cfg(target_arch = "wasm32")]
fn open_socket(ui: &Ui, target: Target, mix: BTreeMap<String, String>) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{BinaryType, MessageEvent, WebSocket};

    let Ok(ws) = WebSocket::new(&target.url()) else { return retry(ui, target, mix) };
    ws.set_binary_type(BinaryType::Arraybuffer);
    let hello = hello(ui);
    let (t1, ws1) = (target.clone(), ws.clone());
    let on_open = Closure::<dyn FnMut()>::new(move || {
        if let Ok((init, first)) = aylis_devlink::initiate(&t1, &hello) {
            WEB.with(|w| w.borrow_mut().init = Some(init));
            let _ = ws1.send_with_u8_array(&first);
        }
    });
    ws.set_onopen(Some(on_open.as_ref().unchecked_ref()));
    on_open.forget();
    let poster = ui.poster();
    let mix_again = mix.clone();
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let Ok(buffer) = event.data().dyn_into::<js_sys::ArrayBuffer>() else { return };
        let frame = js_sys::Uint8Array::new(&buffer).to_vec();
        let text = WEB.with(|w| {
            let mut w = w.borrow_mut();
            if let Some(init) = w.init.take() {
                w.session = init.finish(&frame).ok();
                // O que esperava o canal abrir.
                if let (Some(socket), Some(session)) = (w.socket.clone(), w.session.as_mut()) {
                    for text in PENDING.with(|p| std::mem::take(&mut *p.borrow_mut())) {
                        for f in session.seal(&text).unwrap_or_default() {
                            let _ = socket.send_with_u8_array(&f);
                        }
                    }
                }
                return None;
            }
            w.session.as_mut().and_then(|s| s.open(&frame).ok().flatten())
        });
        let Some(text) = text else { return };
        let Ok(command) = serde_json::from_str::<Value>(&text) else { return };
        let mix = mix.clone();
        poster.post(move |ui| {
            let reply = answer(ui, &mix, &command);
            web_send(&reply.to_string());
        });
    });
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    on_message.forget();
    let (poster, t2) = (ui.poster(), target);
    let on_close = Closure::<dyn FnMut()>::new(move || {
        WEB.with(|w| *w.borrow_mut() = WebLink { socket: None, init: None, session: None });
        let (t, m) = (t2.clone(), mix_again.clone());
        poster.post(move |ui| retry(ui, t, m));
    });
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));
    on_close.forget();
    WEB.with(|w| w.borrow_mut().socket = Some(ws));
}

/// Tenta de novo daqui a 3 segundos (o temporizador do navegador).
#[cfg(target_arch = "wasm32")]
fn retry(ui: &Ui, target: Target, mix: BTreeMap<String, String>) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    let poster = ui.poster();
    let again = Closure::once_into_js(move || poster.post(move |ui| open_socket(ui, target, mix)));
    if let Some(w) = web_sys::window() {
        let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(again.unchecked_ref(), 3000);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod dev_port_tests {
    /// A porta vem do argumento que a IDE passa; sem ele, nada (o app nunca lê variável).
    #[test]
    fn the_port_comes_from_the_argument() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(super::dev_port_arg(args(&["app.exe", "--aylis-dev-port", "7400"])), Some(7400));
        assert_eq!(super::dev_port_arg(args(&["app.exe"])), None);
        assert_eq!(super::dev_port_arg(args(&["app.exe", "--aylis-dev-port"])), None);
        assert_eq!(super::dev_port_arg(args(&["app.exe", "--aylis-dev-port", "x"])), None);
    }
}
