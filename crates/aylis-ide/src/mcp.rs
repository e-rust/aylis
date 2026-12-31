//! A IDE como servidor MCP (Model Context Protocol): agentes de IA (Claude Code e outros)
//! abrem forms, leem e mudam componentes, salvam, geram o código, executam o projeto e
//! comandam o app em execução, pelas mesmas ações da IDE.
//!
//! Transporte "streamable HTTP" do MCP, só em `127.0.0.1` (com a checagem de `Origin`
//! contra DNS rebinding): `POST /mcp` com JSON-RPC, resposta em `application/json`. Todo
//! pedido precisa do token (`Authorization: Bearer ...`, em `%LOCALAPPDATA%\aylis\mcp.json`):
//! sem ele, um programa qualquer da máquina executaria código pela IDE. Os clientes conectam
//! pela ponte, que lê o token sozinha (Ferramentas → Opções da IDE → MCP configura):
//!
//! ```text
//! claude mcp add --scope user aylis -- <pasta da IDE>/aylis-tool mcp
//! ```
//!
//! As conexões chegam numa thread própria; cada chamada é feita na thread da interface
//! (o estado da IDE não é `Send`) e a resposta volta por um canal.
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use aylis_core::{ComponentId, Poster, Ui};
use aylis_automation::mcp::http::{self, rpc_error as error};
use aylis_designer::project_tools;
use aylis_tools::mcp_image::{compare, image_result, unbase64};
use serde_json::{Value, json};

use crate::app::Ids;
use crate::state::Shared;

pub use aylis_automation::mcp::http::{Request, read_request};

/// A porta padrão.
pub const DEFAULT_PORT: u16 = aylis_tools::mcp::DEFAULT_PORT;
/// A versão do protocolo que a IDE fala.
const PROTOCOL: &str = aylis_automation::mcp::PROTOCOL;

thread_local! {
    /// O estado da IDE, na thread da interface (onde as chamadas rodam).
    static CONTEXT: RefCell<Option<(Shared, Ids)>> = const { RefCell::new(None) };
}

/// Guarda o estado da IDE para as chamadas (na thread da interface, ao montar a IDE).
pub fn install(state: &Shared, ids: &Ids) {
    CONTEXT.with(|c| *c.borrow_mut() = Some((state.clone(), *ids)));
}

/// O servidor ligado; parar (ou soltar) fecha o socket. O transporte é o mesmo do
/// componente `McpServer` dos apps ([`aylis_automation::mcp::http`]).
pub type McpServer = http::HttpServer;

/// Liga o servidor em `127.0.0.1:port` (0: uma porta livre); só atende quem traz `token`.
pub fn start(poster: Poster, port: u16, token: String) -> Result<McpServer, String> {
    http::start(port, token, "aylis-ide-mcp", Arc::new(move |message| handle_message(message, &poster)))
}

/// Por quanto tempo depois da última chamada de ferramenta um cliente MCP conta como trabalhando
/// nesta IDE: os fontes que abrem nesse prazo travam para o teclado (`codewindow::agent_working`).
pub const CLIENT_ACTIVE_WINDOW: Duration = Duration::from_secs(5 * 60);

/// A hora da última chamada de ferramenta (`tools/call`) de um cliente. Chega na thread das
/// conexões e é lida na da interface. `std::time::Instant` só é lido quando há uma hora gravada,
/// e só o servidor (que não existe na IDE lite) grava.
static LAST_CLIENT_REQUEST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Anota que um cliente acabou de chamar uma ferramenta (também os testes).
pub fn note_client_request() {
    if let Ok(mut last) = LAST_CLIENT_REQUEST.lock() {
        *last = Some(std::time::Instant::now());
    }
}

/// Esquece o último pedido (os testes).
pub fn forget_client_request() {
    if let Ok(mut last) = LAST_CLIENT_REQUEST.lock() {
        *last = None;
    }
}

/// Um cliente chamou uma ferramenta há menos de [`CLIENT_ACTIVE_WINDOW`].
pub fn client_active() -> bool {
    LAST_CLIENT_REQUEST.lock().ok().and_then(|last| *last).is_some_and(|t| t.elapsed() < CLIENT_ACTIVE_WINDOW)
}

/// Responde uma mensagem JSON-RPC (`None` para notificações).
fn handle_message(message: Value, poster: &Poster) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notificação (`notifications/initialized`...)
    let result = match method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "aylis-ide", "version": env!("CARGO_PKG_VERSION") },
            "instructions": aylis_tools::mcp::INSTRUCTIONS
        })),
        "ping" => Ok(json!({})),
        // A ponte avisa quem está ligado a esta IDE (a marca da sessão, o cliente e o título que o
        // agente deu à conversa) e quando sai (`connected` falso): aparece na barra da janela, e
        // o registro das IDEs diz às outras sessões que esta está ocupada.
        "aylis/session" => {
            let connected = params.get("connected").and_then(Value::as_bool).unwrap_or(true);
            let session = params.get("session").and_then(Value::as_str).unwrap_or_default().to_string();
            let client = params.get("client").and_then(Value::as_str).unwrap_or("Agente").to_string();
            let title = params.get("title").and_then(Value::as_str).unwrap_or_default().trim().to_string();
            on_ui(poster, move |_, state, _| {
                crate::instance::set_session(&session, connected);
                let mut st = state.borrow_mut();
                match st.agents.iter_mut().find(|a| a.0 == session) {
                    Some(a) if connected => *a = (session, client, title),
                    Some(_) => st.agents.retain(|a| a.0 != session),
                    None if connected => st.agents.push((session, client, title)),
                    None => {}
                }
            })
            .map(|_| json!({}))
            .map_err(|e| error(id.clone(), -32000, &e))
        }
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            // Só a chamada de ferramenta conta como agente trabalhando: o `initialize`, o
            // `tools/list` e o `aylis/session` chegam de toda sessão do cliente que abre, mesmo
            // sem usar a IDE.
            note_client_request();
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            Ok(call_tool(&name, args, poster))
        }
        _ => Err(error(id.clone(), -32601, &format!("método desconhecido: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => e,
    })
}

/// As ferramentas que a IDE oferece (a lista está no `aylis-tools`, que a ponte também usa).
pub fn tools() -> Vec<Value> {
    aylis_tools::mcp::ide_tools()
}

fn text_result(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}

/// Põe `f` na fila da thread da interface (e refaz a IDE depois).
fn post_ui(poster: &Poster, f: impl FnOnce(&mut Ui, &Shared, &Ids) + Send + 'static) {
    poster.post(move |ui| {
        let ctx = CONTEXT.with(|c| c.borrow().clone());
        if let Some((state, ids)) = ctx {
            f(ui, &state, &ids);
            crate::app::refresh(ui, &state, &ids);
        }
    });
}

/// Roda `f` na thread da interface e espera a resposta (até o prazo de uma chamada).
pub(crate) fn on_ui<R: Send + 'static>(poster: &Poster, f: impl FnOnce(&mut Ui, &Shared, &Ids) -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    post_ui(poster, move |ui, state, ids| {
        let _ = tx.send(f(ui, state, ids));
    });
    rx.recv_timeout(crate::mcp_tasks::DEADLINE)
        .map_err(|_| format!("a IDE não respondeu em {} s (ocupada; o pedido pode ainda ser feito): veja status", crate::mcp_tasks::DEADLINE.as_secs()))
}

/// O resultado do MCP de uma ferramenta. O JSON vai compacto: indentado, gastava ~40% a mais de
/// tokens só em espaço (medido em 15/11: o `get_layout` do IBGE, 36 mil caracteres → 15 mil).
fn tool_value(result: Result<Value, String>) -> Value {
    match result {
        Ok(v) => text_result(if let Value::String(s) = &v { s.clone() } else { serde_json::to_string(&v).unwrap_or_default() }, false),
        Err(e) => text_result(e, true),
    }
}

/// `app_command`: o comando vai ao app escolhido (`app`: o pid ou o projeto; sem ele, o último
/// que conectou), por esta thread (o app responde por outra: a chamada não prende a interface).
/// `{"cmd": "apps"}` a IDE responde: os conectados.
fn app_command(args: &Value, poster: &Poster) -> Value {
    // O manual dos comandos, sob demanda (fora da descrição, que vai em toda conversa); vale
    // também sem app conectado, para o agente preparar o que vai mandar.
    if args.get("command").is_some_and(|c| c["cmd"] == "help") {
        return text_result(aylis_tools::mcp::APP_COMMAND_HELP, false);
    }
    let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
    let Ok(Some(dev)) = link else {
        return text_result("nenhum app em execução conectado (use run e espere abrir; o app precisa ter sido compilado pela IDE, com a feature `dev`)", true);
    };
    let command = args.get("command").cloned().unwrap_or(Value::Null);
    if command["cmd"] == "apps" {
        return text_result(serde_json::to_string(&json!({ "apps": dev.apps_json() })).unwrap_or_default(), false);
    }
    let snapshot = command["cmd"] == "snapshot";
    app_reply(dev.call_app(args.get("app"), command), snapshot)
}

/// A resposta do app como resultado do MCP. A captura vai como imagem: o agente vê a tela do app
/// (relatório do RTSPlayer, 10/11: só havia a árvore, que num app médio passa de 130 mil
/// caracteres; M21 do Tabernáculo: vinha em base64 dentro do texto).
fn app_reply(result: Result<Value, String>, snapshot: bool) -> Value {
    match result {
        Ok(Value::String(png)) if snapshot => json!({ "content": [{ "type": "image", "data": png, "mimeType": "image/png" }], "isError": false }),
        Ok(v) => text_result(serde_json::to_string(&v).unwrap_or_default(), false),
        Err(e) => text_result(e, true),
    }
}

fn call_tool(name: &str, args: Value, poster: &Poster) -> Value {
    if name == "app_command" {
        return app_command(&args, poster);
    }
    // O fim de uma chamada que passou do prazo (M12 do Tabernáculo): responde desta thread, sem
    // esperar a interface (que pode ainda estar nela).
    if name == "task_status" {
        let wait = Duration::from_secs(args.get("max_wait").and_then(Value::as_u64).unwrap_or(30).clamp(0, MAX_WAIT));
        return crate::mcp_tasks::status(args.get("task").and_then(Value::as_u64), wait);
    }
    // O publicar espera como o compilar (antes só começava, e o resultado não voltava).
    if matches!(name, "build" | "publish") && args.get("wait").and_then(Value::as_bool).unwrap_or(true) {
        return build_and_wait(name, args, poster);
    }
    // A foto de um form do projeto (M19 do Tabernáculo), e os testes, que esperam aqui como o
    // `build` (a interface segue respondendo).
    if name == "screenshot" {
        return screenshot(&args, poster);
    }
    if name == "test" {
        return run_tests(args, poster);
    }
    // O ciclo "mudar, conferir, testar, medir" (2b): medir o app, a gravação de uso e a cobertura
    // de handlers, nesta thread (o app responde por outra; o disco não prende a interface).
    if name == "profile" {
        return tool_value(crate::mcp_insight::profile(&args, poster));
    }
    if name == "recording" {
        return tool_value(crate::mcp_insight::recording(&args, poster));
    }
    if name == "coverage" {
        return tool_value(crate::mcp_insight::coverage(&args, poster));
    }
    if name == "build_wait" {
        return build_wait(&args, poster);
    }
    // A imagem do form no designer (e a comparação com uma referência): vão como imagem do MCP,
    // que o agente vê (relatório do InsightDB, 11/11: não havia captura do designer nem como
    // comparar com a tela de antes).
    if name == "designer_snapshot" {
        return match on_ui(poster, |_, state, _| on_agent_form(state, || designer_png(state))) {
            Ok(Ok(png)) => image_result("o form aberto no designer", &png),
            Ok(Err(e)) | Err(e) => text_result(e, true),
        };
    }
    if name == "compare_image" {
        return compare_image(&args, poster);
    }
    // Executar: espera a compilação e devolve os erros dela (a resposta saía na hora com
    // "Executando…", e a compilação que falhava depois não era avisada; relatório do
    // RTSPlayer, 10/11).
    if matches!(name, "run" | "run_without_debug" | "debug") {
        // Com o app aberto, o Executar só dizia "já está em execução", e a resposta saía
        // `compiled: true, running: true` pelo app velho, sem compilar a mudança (relatado por
        // um app, 18/12): para o que está rodando e só então compila e abre de novo.
        match peek(poster, |state| state.borrow().job.is_some() || state.borrow().debugger.active()) {
            Ok(true) => {
                if let Err(e) = stop_and_wait(poster) {
                    return text_result(format!("o app aberto não parou para executar de novo: {e}"), true);
                }
            }
            Ok(false) => {}
            Err(e) => return text_result(e, true),
        }
        let tool = name.to_string();
        let wait = args_wait(&args);
        let first = on_ui(poster, move |ui, state, ids| {
            let result = run_tool(ui, state, ids, &tool, &args);
            (state.borrow().job.is_some(), result)
        });
        return match first {
            Ok((true, Ok(_))) => after_run(&wait, poster),
            Ok((_, Ok(v))) => text_result(if let Value::String(s) = &v { s.clone() } else { v.to_string() }, false),
            Ok((_, Err(e))) | Err(e) => text_result(e, true),
        };
    }
    // Parar: manda parar e espera o app (e a depuração) terminar, até 15 s. Antes respondia
    // "parando" na hora, e um `run` logo depois era derrubado pela parada do anterior (o
    // relatório do player de música, 21/11).
    if name == "stop" {
        return match stop_and_wait(poster) {
            Ok(()) => text_result("parado", false),
            Err(e) => text_result(e, true),
        };
    }
    // Passado o prazo, "em andamento" com o número da tarefa, e a chamada continua: o
    // `task_status` traz o fim (M12 do Tabernáculo: respondia "a IDE não respondeu", e quem
    // chamou não sabia se a ação tinha acontecido).
    let tool = name.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    post_ui(poster, move |ui, state, ids| {
        let _ = tx.send(tool_value(run_tool(ui, state, ids, &tool, &args)));
    });
    crate::mcp_tasks::wait_or_defer(rx, name, crate::mcp_tasks::DEADLINE)
}

/// Manda parar o app (ou a compilação, ou a depuração) e espera terminar, até 15 s.
fn stop_and_wait(poster: &Poster) -> Result<(), String> {
    on_ui(poster, |ui, state, ids| run_tool(ui, state, ids, "stop", &Value::Null)).and_then(|r| r)?;
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        match peek(poster, |state| state.borrow().job.is_none() && !state.borrow().debugger.active())? {
            true => return Ok(()),
            false if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
            false => return Err("ainda parando depois de 15 s (status diz quando terminar)".into()),
        }
    }
}

/// Uma consulta na thread da interface sem refazer a IDE (o `on_ui` refaz a cada chamada).
fn peek<R: Send + 'static>(poster: &Poster, f: impl FnOnce(&Shared) -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    poster.post(move |_| {
        if let Some((state, _)) = CONTEXT.with(|c| c.borrow().clone()) {
            let _ = tx.send(f(&state));
        }
    });
    rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "a IDE não respondeu".to_string())
}

/// `build`: começa a compilação e espera ela terminar, nesta thread (a da conexão, não a da
/// interface: a IDE segue respondendo). A resposta diz se compilou, com os erros e as últimas
/// linhas (pedido do autor em 08/11: "a sessão tem que ficar aguardando o Aylis compilar e o Aylis
/// deve avisar quando terminar"). Até `max_wait` (45 s por padrão; depois, `build_wait`);
/// `wait: false` só começa, como antes.
fn build_and_wait(tool: &str, args: Value, poster: &Poster) -> Value {
    let wait = args_wait(&args);
    let tool = tool.to_string();
    let started = on_ui(poster, move |ui, state, ids| {
        // Um trabalho já em andamento (o app executando, outra compilação): recusa, em vez de
        // esperar por ele como se fosse esta compilação (conferência de 08/11).
        if let Some(title) = state.borrow().job.as_ref().map(|j| j.title.clone()) {
            return (false, Err(format!("já há um trabalho em andamento ({title}): pare com o `stop` antes de compilar")));
        }
        let status = run_tool(ui, state, ids, &tool, &args);
        (state.borrow().job.is_some(), status)
    });
    let status = match started {
        Ok((true, _)) => None,
        Ok((false, Ok(status))) => Some(match status {
            Value::String(s) => s,
            other => other.to_string(),
        }),
        Ok((false, Err(e))) | Err(e) => Some(e),
    };
    if let Some(status) = status {
        // Não começou (sem projeto, um trabalho em andamento...): a situação diz.
        return text_result(status, true);
    }
    match wait_job(poster, wait, false) {
        Ok(Phase::Done) => job_summary(poster),
        Ok(_) => still_compiling(wait),
        Err(e) => text_result(e, true),
    }
}

/// O form aberto no designer, em PNG, do tamanho dele.
fn designer_png(state: &Shared) -> Result<Vec<u8>, String> {
    crate::mcp_project::form_png(state, "", "").map(|(_, png)| png)
}

/// `screenshot`: a foto de um form do projeto como o designer mostra (`form`, sem abrir aba;
/// vazio: o aberto), ou, com `source: "app"`, a janela do app em execução. A foto do designer
/// sai na IDE aberta; a de um app sem janela fica com o modo sem plataforma (B04).
fn screenshot(args: &Value, poster: &Poster) -> Value {
    let form = arg(args, "form").to_string();
    if arg(args, "source") == "app" {
        let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
        let command = if form.is_empty() { json!({ "cmd": "snapshot" }) } else { json!({ "cmd": "snapshot", "form": form }) };
        return match link {
            Ok(Some(dev)) => match dev.call(command) {
                Ok(Value::String(png)) => json!({ "content": [{ "type": "text", "text": "a janela do app em execução" }, { "type": "image", "data": png, "mimeType": "image/png" }], "isError": false }),
                Ok(_) => text_result("a captura do app veio vazia", true),
                Err(e) => text_result(e, true),
            },
            _ => text_result("nenhum app em execução conectado (use run e espere abrir)", true),
        };
    }
    let variant = arg(args, "variant").to_string();
    match on_ui(poster, move |_, state, _| on_agent_form(state, || crate::mcp_project::form_png(state, &form, &variant))) {
        Ok(Ok((title, png))) => image_result(&format!("o form {title} no designer"), &png),
        Ok(Err(e)) | Err(e) => text_result(e, true),
    }
}

/// `test`: os testes do projeto (`aylis_tools::project_tests`), esperando até `max_wait` s nesta
/// thread; ainda rodando, a próxima chamada espera a mesma rodada. No modo restrito, não roda.
fn run_tests(args: Value, poster: &Poster) -> Value {
    let wait = args_wait(&args);
    let prepared = on_ui(poster, move |ui, state, ids| run_tool(ui, state, ids, "test", &args).map(|_| state.borrow().project.clone()));
    let project = match prepared {
        Ok(Ok(Some(project))) => project,
        Ok(Ok(None)) => return text_result("abra um projeto antes (open_project)", true),
        Ok(Err(e)) | Err(e) => return text_result(e, true),
    };
    if let Some(other) = crate::mcp_project::running_project().filter(|p| !aylis_tools::instances::same_path(p, &project.path)) {
        return text_result(format!("os testes de outro projeto ainda estão rodando ({}): chame test de novo depois", other.display()), true);
    }
    match crate::mcp_project::wait_tests(project, wait) {
        Some(Ok(report)) => text_result(serde_json::to_string(&aylis_tools::project_tests::report_json(&report)).unwrap_or_default(), !report.success),
        Some(Err(e)) => text_result(e, true),
        None => text_result(format!("{{\"running\": true, \"note\": \"os testes ainda estão rodando depois de {wait} s: chame test de novo para esperar o resultado (não começa outra rodada)\"}}"), false),
    }
}

/// `compare_image`: compara o designer (ou, com `source: "app"`, a tela do app em execução) com
/// uma imagem de referência (`reference`, um PNG: a tela antiga, um protótipo). Devolve quanto
/// difere e a imagem das diferenças (em vermelho sobre a tela atual, apagada).
fn compare_image(args: &Value, poster: &Poster) -> Value {
    let reference = arg(args, "reference").to_string();
    let current = if arg(args, "source") == "app" {
        let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
        match link {
            Ok(Some(dev)) => match dev.call(json!({ "cmd": "snapshot", "form": args.get("form").cloned().unwrap_or(Value::Null) })) {
                Ok(Value::String(b64)) => unbase64(&b64).ok_or("a captura do app veio inválida".to_string()),
                Ok(_) => Err("a captura do app veio vazia".into()),
                Err(e) => Err(e),
            },
            _ => Err("nenhum app em execução conectado (use run e espere abrir)".into()),
        }
    } else {
        on_ui(poster, |_, state, _| designer_png(state)).and_then(|r| r)
    };
    let result = current.and_then(|png| compare(&reference, &png));
    match result {
        Ok((text, png)) => image_result(&text, &png),
        Err(e) => text_result(e, true),
    }
}

/// Quanto uma chamada espera (`max_wait`, em segundos): 45 por padrão, dentro do prazo de um
/// cliente MCP (a primeira compilação de um projeto passa disso, e o cliente desistia da chamada
/// sem resposta; relatório do RTSPlayer, 10/11). O resto se espera com `build_wait`.
fn args_wait(args: &Value) -> u64 {
    args.get("max_wait").and_then(Value::as_u64).unwrap_or(45).clamp(1, MAX_WAIT)
}

/// O máximo de `max_wait`: passando do prazo do cliente (~60 s), o cliente desiste e a resposta
/// se perde (`run_without_debug` e `publish` com 120 a 200 s; relatório do RTSPlayer de 13/11,
/// item 9). Esperar mais é chamar `build_wait` ou `task_status` de novo.
pub(crate) const MAX_WAIT: u64 = 50;

/// Onde o trabalho estava quando a espera acabou.
enum Phase {
    /// Terminou (compilou, falhou, ou o app fechou).
    Done,
    /// A compilação acabou e o app está rodando.
    Running,
    /// Ainda compilando.
    Busy,
}

/// Espera o trabalho da IDE terminar (ou, com `until_program`, o app começar), até `seconds`.
fn wait_job(poster: &Poster, seconds: u64, until_program: bool) -> Result<Phase, String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
    loop {
        let phase = peek(poster, move |state| match state.borrow().job.as_ref() {
            None => Some(Phase::Done),
            Some(job) if until_program && job.program_started() => Some(Phase::Running),
            Some(_) => None,
        })?;
        if let Some(phase) = phase {
            return Ok(phase);
        }
        if std::time::Instant::now() >= deadline {
            return Ok(Phase::Busy);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn still_compiling(waited: u64) -> Value {
    text_result(format!("{{\"compiling\": true, \"note\": \"ainda compilando depois de {waited} s: chame build_wait para esperar mais (o resultado vem quando terminar)\"}}"), false)
}

/// `build_wait`: espera a compilação em andamento (do `build` ou do `run`) e devolve o
/// resultado; sem nada em andamento, o da última.
fn build_wait(args: &Value, poster: &Poster) -> Value {
    match wait_job(poster, args_wait(args), true) {
        Ok(Phase::Done) => job_summary(poster),
        Ok(Phase::Running) => text_result("{\"compiled\": true, \"running\": true, \"note\": \"compilou; o app está rodando (app_command fala com ele)\"}", false),
        Ok(Phase::Busy) => still_compiling(args_wait(args)),
        Err(e) => text_result(e, true),
    }
}

/// Depois de mandar executar: espera a compilação. Compilou e abriu: espera um pouco para ver se
/// o app não cai logo (um pânico na inicialização). Falhou: os erros, como no `build`.
fn after_run(wait: &u64, poster: &Poster) -> Value {
    match wait_job(poster, *wait, true) {
        Ok(Phase::Running) => {
            std::thread::sleep(Duration::from_secs(2));
            // No Rust depurado, quem roda o app é a sessão do depurador (não há `job`): com ela
            // ativa, o app está aberto (antes dizia "abriu e fechou" com o app rodando; 21/11).
            match peek(poster, |state| state.borrow().job.is_none() && !state.borrow().debugger.active()) {
                Ok(true) => {
                    let mut v = job_summary(poster);
                    if let Some(text) = v["content"][0]["text"].as_str() {
                        v["content"][0]["text"] = Value::String(format!("o app abriu e fechou logo em seguida (veja as últimas linhas):\n{text}"));
                    }
                    v["isError"] = Value::Bool(true);
                    v
                }
                _ => text_result("{\"compiled\": true, \"running\": true, \"note\": \"o app está rodando (app_command fala com ele)\"}", false),
            }
        }
        Ok(Phase::Done) => job_summary(poster),
        Ok(Phase::Busy) => still_compiling(*wait),
        Err(e) => text_result(e, true),
    }
}

/// O resultado da última compilação (o que as MENSAGENS mostram): se compilou, os erros e as
/// últimas linhas.
fn job_summary(poster: &Poster) -> Value {
    let summary = peek(poster, |state| {
        use crate::jobs::OutKind;
        let st = state.borrow();
        let ok = st.output.iter().any(|l| l.kind == OutKind::Success);
        let errors: Vec<String> = st.output.iter().filter(|l| l.kind == OutKind::Error).take(40).map(|l| l.text.clone()).collect();
        let last: Vec<String> = st.output.iter().rev().take(15).rev().map(|l| l.text.clone()).collect();
        (ok, json!({ "compiled": ok, "status": st.status, "errors": errors, "last_lines": last }))
    });
    match summary {
        Ok((ok, v)) => text_result(serde_json::to_string(&v).unwrap_or_default(), !ok),
        Err(e) => text_result(e, true),
    }
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// O arquivo de código: um caminho, ou o nome de um form do projeto (vazio: o form aberto).
fn code_file(state: &Shared, file: &str) -> Result<std::path::PathBuf, String> {
    let path = std::path::PathBuf::from(file);
    if path.is_absolute() && path.is_file() {
        return Ok(path);
    }
    let st = state.borrow();
    let project = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
    let form = if file.is_empty() { st.doc.form_name() } else { file.to_string() };
    aylis_project::codegen::form_source(project, &form).ok_or_else(|| format!("o form {form} não tem código"))
}

/// Um item de menu (uma folha) dos forms abertos, com o que o `menu` aceita para achá-lo.
struct MenuEntry {
    id: aylis_core::ComponentId,
    /// Os textos do item e dos itens acima dele (sem o `&`).
    texts: Vec<String>,
    /// O lugar do menu de contexto ("Object Inspector › (propriedade)"); `None`: um menu de
    /// janela.
    place: Option<String>,
    /// No Object Inspector, a propriedade da linha (cada uma tem o seu menu, com os mesmos
    /// itens).
    property: Option<String>,
    /// No menu principal da IDE (o que vale quando a janela de código tem o mesmo caminho).
    ide_main: bool,
}

impl MenuEntry {
    /// O caminho como `ide_menus` mostra: `Arquivo/Salvar` ou `Lugar › Item`.
    fn path(&self) -> String {
        match &self.place {
            Some(place) => format!("{place} › {}", self.texts.join(" › ")),
            None => self.texts.join("/"),
        }
    }

    /// O caminho que só este item tem: no Object Inspector, com a propriedade.
    fn exact_path(&self) -> String {
        match (&self.place, &self.property) {
            (Some(_), Some(p)) => format!("Object Inspector › {p} › {}", self.texts.join(" › ")),
            _ => self.path(),
        }
    }
}

/// A normalização dos textos de um caminho: sem `&` e reticências, sem diferença de maiúsculas.
fn menu_norm(text: &str) -> String {
    text.replace(['&', '…'], "").replace("...", "").trim().to_lowercase()
}

/// As partes de um caminho: por `›` (o dos menus de contexto) ou por `/`.
fn menu_parts(path: &str) -> Vec<String> {
    let sep = if path.contains('›') { '›' } else { '/' };
    path.split(sep).map(menu_norm).filter(|p| !p.is_empty()).collect()
}

/// Todas as folhas dos menus dos forms abertos (a IDE primeiro), sem os separadores.
fn menu_entries(ui: &Ui, ids: &Ids) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    let mut forms = ui.open_forms();
    if !forms.contains(&ids.form) {
        forms.insert(0, ids.form);
    }
    for form in forms {
        for id in descendants(ui, form) {
            let Some(item) = ui.get::<aylis_controls::MenuItem>(id) else { continue };
            // Só as folhas (os submenus são o caminho), sem os separadores.
            if item.text == "-" || ui.children(id).iter().any(|&c| ui.get::<aylis_controls::MenuItem>(c).is_some()) {
                continue;
            }
            let mut texts = Vec::new();
            let mut cur = Some(id);
            let mut top = id;
            while let Some(c) = cur {
                match ui.get::<aylis_controls::MenuItem>(c) {
                    Some(m) => texts.push(m.text.replace('&', "")),
                    None => break,
                }
                top = c;
                cur = ui.parent(c);
            }
            texts.reverse();
            let holder = ui.parent(top);
            let popup = holder.filter(|&p| ui.class_name(p) == Some("PopupMenu"));
            let place = popup.map(|p| context_place(ui, ids, p));
            // A linha do Object Inspector: o rótulo dela tem o nome da propriedade na dica.
            let property = popup.filter(|_| place.as_deref().is_some_and(|p| p.starts_with("Object Inspector"))).and_then(|p| {
                let line = ui.parent(p)?;
                let label = *ui.children(line).first()?;
                match ui.get_prop(label, "hint") {
                    Ok(aylis_core::PropValue::String(s)) if !s.is_empty() => Some(s),
                    _ => None,
                }
            });
            let ide_main = form == ids.form && popup.is_none() && holder.is_some_and(|h| ui.class_name(h) == Some("MainMenu"));
            out.push(MenuEntry { id, texts, place, property, ide_main });
        }
    }
    out
}

/// O item de menu de um caminho (`"Ferramentas/Verificar ambiente…"`, ou o de um menu de
/// contexto, `"Object Inspector › caption › Ligar a campo…"`) nos forms abertos. Antes ia o
/// primeiro com os mesmos textos, e num menu de contexto repetido em cada linha (o do Object
/// Inspector) era o da primeira propriedade (M10 do Tabernáculo): agora dois que valem o
/// recusam, com os candidatos; entre a IDE e a janela de código, vale o da IDE.
fn menu_item(ui: &Ui, ids: &Ids, path: &str) -> Result<aylis_core::ComponentId, String> {
    let wanted = menu_parts(path);
    let entries = menu_entries(ui, ids);
    let found: Vec<&MenuEntry> = entries
        .iter()
        .filter(|e| {
            let texts: Vec<String> = e.texts.iter().map(|t| menu_norm(t)).collect();
            texts == wanted || menu_parts(&e.path()) == wanted || menu_parts(&e.exact_path()) == wanted
        })
        .collect();
    match found.as_slice() {
        [] => Err(format!("item de menu não encontrado: {path} (ide_menus lista os caminhos e os ids)")),
        [one] => Ok(one.id),
        many => {
            let main: Vec<&&MenuEntry> = many.iter().filter(|e| e.ide_main).collect();
            if let [one] = main.as_slice() {
                return Ok(one.id);
            }
            let list: Vec<String> = many.iter().take(20).map(|e| format!("{} (id {})", e.exact_path(), e.id.to_u64())).collect();
            let more = if many.len() > 20 { format!(" e mais {}", many.len() - 20) } else { String::new() };
            Err(format!("{} itens de menu valem para '{path}': escolha pelo caminho ou pelo id:\n- {}{more}", many.len(), list.join("\n- ")))
        }
    }
}

/// O item de menu de um `id` (de `ide_menus`).
fn menu_item_by_id(ui: &Ui, id: u64) -> Result<aylis_core::ComponentId, String> {
    let id = aylis_core::ComponentId::from_u64(id);
    if ui.contains(id) && ui.get::<aylis_controls::MenuItem>(id).is_some() {
        Ok(id)
    } else {
        Err(format!("não há item de menu com o id {} (os menus de contexto são refeitos: chame ide_menus de novo)", id.to_u64()))
    }
}

/// Onde fica um menu de contexto (`PopupMenu`): o painel da IDE que tem o controle dono dele
/// e, no Object Inspector, "(propriedade)" no lugar da linha (cada propriedade tem o seu, com
/// os mesmos itens).
fn context_place(ui: &Ui, ids: &Ids, popup: aylis_core::ComponentId) -> String {
    let areas = [
        (ids.inspector, "Object Inspector › (propriedade)"),
        (ids.structure, "Estrutura"),
        (ids.project, "Projeto"),
        (ids.palette, "Paleta"),
        (ids.messages_panel, "Mensagens"),
        (ids.tabs, "Abas dos forms"),
        (ids.code_host, "Código"),
        (ids.routes_host, "Rotas da API"),
        (ids.surface, "Designer"),
        (ids.home, "Tela inicial"),
    ];
    let mut cur = ui.parent(popup);
    while let Some(c) = cur {
        if let Some((_, name)) = areas.iter().find(|(id, _)| *id == c) {
            return name.to_string();
        }
        cur = ui.parent(c);
    }
    "Menu de contexto".into()
}

/// Os itens de menu dos forms abertos (a IDE e a janela de código), com o caminho e o `id` que o
/// `menu` aceita. Os menus de contexto (clique direito) vêm com o lugar na frente
/// ("Object Inspector › (propriedade) › Ligar a campo…") e `context`, uma vez só cada um:
/// a mesma entrada repetida em cada linha não diz nada a mais ao agente (`count` diz quantas
/// há; no Object Inspector, o `menu` escolhe a da propriedade pelo caminho com o nome dela).
fn menu_items(ui: &Ui, ids: &Ids) -> Vec<Value> {
    let entries = menu_entries(ui, ids);
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for e in &entries {
        *counts.entry(e.path()).or_default() += 1;
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for e in &entries {
        let path = e.path();
        if !seen.insert(path.clone()) {
            continue;
        }
        let Some(item) = ui.get::<aylis_controls::MenuItem>(e.id) else { continue };
        let mut v = json!({ "path": path, "id": e.id.to_u64(), "shortcut": item.shortcut, "enabled": item.enabled, "checked": item.checked });
        if e.place.is_some() {
            v["context"] = json!(true);
        }
        if let Some(&n) = counts.get(&path).filter(|&&n| n > 1) {
            v["count"] = json!(n);
        }
        out.push(v);
    }
    out
}

/// O diálogo por cima (o último form aberto que não é a IDE nem a janela de código).
fn top_dialog(ui: &Ui) -> Option<aylis_core::ComponentId> {
    let code = crate::codewindow::code_form(ui);
    let forms = ui.open_forms();
    forms.iter().skip(1).rev().copied().find(|&f| Some(f) != code)
}

/// O diálogo por cima, para os `dialog_*` que mexem nele: a pergunta "Confiar neste
/// projeto?" fica de fora (só o usuário confirma; um agente não libera um projeto de fora).
fn automatable_dialog(ui: &Ui) -> Result<aylis_core::ComponentId, String> {
    let form = top_dialog(ui).ok_or("nenhum diálogo aberto")?;
    if ui.name(form) == Some(crate::trust::DIALOG) {
        return Err("a confiança num projeto de fora só pode ser confirmada pelo usuário, na IDE".into());
    }
    Ok(form)
}

/// O form e todos os componentes dentro dele, de cima para baixo.
fn descendants(ui: &Ui, form: aylis_core::ComponentId) -> Vec<aylis_core::ComponentId> {
    let mut all = vec![form];
    let mut i = 0;
    while i < all.len() {
        all.extend(ui.children(all[i]).iter().copied());
        i += 1;
    }
    all
}

/// O componente aparece: ele e os pais até o form estão visíveis (o assistente esconde as
/// páginas que não são a do passo, e os botões que não valem nele).
fn shown(ui: &Ui, id: aylis_core::ComponentId) -> bool {
    let mut cur = Some(id);
    while let Some(c) = cur {
        if ui.control(c).is_some_and(|c| !c.visible()) {
            return false;
        }
        cur = ui.parent(c);
    }
    true
}

/// O rótulo de um campo (o `field` dos diálogos põe o texto num Label irmão, na mesma linha).
fn field_caption(ui: &Ui, id: aylis_core::ComponentId) -> String {
    let Some(parent) = ui.parent(id) else { return String::new() };
    ui.children(parent).iter().find_map(|&c| ui.get::<aylis_controls::Label>(c).map(|l| l.text.clone())).unwrap_or_default()
}

/// Os ComboBox e as ListBox visíveis do diálogo, na ordem da tela (a ordem é o `index` do
/// `dialog_select`).
fn dialog_choosers(ui: &Ui, form: aylis_core::ComponentId) -> Vec<aylis_core::ComponentId> {
    descendants(ui, form)
        .into_iter()
        .filter(|&c| (ui.get::<aylis_controls::ComboBox>(c).is_some() || ui.get::<aylis_controls::ListBox>(c).is_some()) && shown(ui, c))
        .collect()
}

/// O título, os campos (Edit), as escolhas (ComboBox), as listas (ListBox), as caixas e os
/// botões de um diálogo; só o que aparece (as páginas escondidas do assistente ficam de fora).
fn dialog_json(ui: &Ui, form: aylis_core::ComponentId) -> Value {
    let all: Vec<_> = descendants(ui, form).into_iter().filter(|&c| shown(ui, c)).collect();
    let title = match ui.get_prop(form, "caption") {
        Ok(aylis_core::PropValue::String(s)) => s,
        _ => String::new(),
    };
    let fields: Vec<String> = all.iter().filter_map(|&c| ui.get::<aylis_controls::Edit>(c).map(|e| e.text.clone())).collect();
    let combos: Vec<Value> = all
        .iter()
        .filter_map(|&c| ui.get::<aylis_controls::ComboBox>(c).map(|b| (c, b)))
        .map(|(c, b)| json!({ "label": field_caption(ui, c), "text": b.text(), "selected": b.item_index, "items": b.item_list(), "list": dialog_choosers(ui, form).iter().position(|&x| x == c) }))
        .collect();
    let lists: Vec<Value> = all
        .iter()
        .filter_map(|&c| ui.get::<aylis_controls::ListBox>(c).map(|l| (c, l)))
        .map(|(c, l)| {
            let items: Vec<&str> = l.item_list().iter().map(String::as_str).take(30).collect();
            json!({ "items": items, "count": l.count(), "selected": l.item_index, "list": dialog_choosers(ui, form).iter().position(|&x| x == c) })
        })
        .collect();
    let error = all.iter().filter_map(|&c| ui.get::<aylis_controls::Label>(c)).map(|l| l.text.clone()).find(|t| t.starts_with('⚠')).unwrap_or_default();
    let checks: Vec<Value> = all.iter().filter_map(|&c| ui.get::<aylis_controls::CheckBox>(c)).map(|c| json!({ "text": c.text, "checked": c.checked })).collect();
    let buttons: Vec<Value> = dialog_buttons(ui, form)
        .into_iter()
        .map(|b| {
            let mut v = json!({ "text": b.text, "id": b.id.to_u64(), "enabled": b.enabled });
            if b.label != b.text {
                v["label"] = json!(b.label);
            }
            if !b.hint.is_empty() {
                v["hint"] = json!(b.hint);
            }
            v
        })
        .collect();
    let labels: Vec<String> = all.iter().filter_map(|&c| ui.get::<aylis_controls::Label>(c)).map(|l| l.text.clone()).filter(|t| !t.trim().is_empty()).collect();
    let memo = all.iter().find_map(|&c| ui.get::<aylis_controls::Memo>(c)).map(|m| m.text.to_string()).unwrap_or_default();
    json!({ "title": title, "fields": fields, "combos": combos, "lists": lists, "checks": checks, "buttons": buttons, "labels": labels, "text": memo, "error": error })
}

/// Um botão do diálogo, como `dialog_state` mostra.
struct DialogButton {
    id: aylis_core::ComponentId,
    text: String,
    /// O texto, ou, havendo outro botão com o mesmo texto, o texto e o que é dele (a dica, ou os
    /// rótulos da mesma linha): "Corrigir… — Android SDK (Android)".
    label: String,
    hint: String,
    enabled: bool,
}

/// Os botões que aparecem no diálogo, com um `label` único para cada um (M11 do Tabernáculo: o
/// "Verificar ambiente" tinha três "Corrigir…" iguais, e não dava para saber qual era qual).
fn dialog_buttons(ui: &Ui, form: aylis_core::ComponentId) -> Vec<DialogButton> {
    let mut out: Vec<DialogButton> = descendants(ui, form)
        .into_iter()
        .filter(|&c| shown(ui, c))
        .filter_map(|c| ui.get::<aylis_controls::Button>(c).map(|b| (c, b)))
        .filter(|(_, b)| !b.text.trim().is_empty())
        .map(|(c, b)| {
            let hint = match ui.get_prop(c, "hint") {
                Ok(aylis_core::PropValue::String(s)) => s,
                _ => String::new(),
            };
            let text = b.text.replace('&', "");
            DialogButton { id: c, label: text.clone(), text, hint, enabled: ui.control(c).is_some_and(|c| c.enabled()) }
        })
        .collect();
    let texts: Vec<String> = out.iter().map(|b| b.text.to_lowercase()).collect();
    for (i, b) in out.iter_mut().enumerate() {
        if texts.iter().filter(|t| **t == texts[i]).count() < 2 {
            continue;
        }
        // O que é deste botão: a dica, ou os rótulos ao lado dele (a linha do item).
        let beside = || -> String {
            let Some(parent) = ui.parent(b.id) else { return String::new() };
            ui.children(parent)
                .iter()
                .filter_map(|&c| ui.get::<aylis_controls::Label>(c).map(|l| l.text.trim().to_string()))
                .filter(|t| t.chars().count() > 1)
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let about = if b.hint.is_empty() { beside() } else { b.hint.clone() };
        if !about.is_empty() {
            b.label = format!("{} — {about}", b.text);
        }
    }
    // Ainda iguais (sem dica nem rótulo que os separe): o número na ordem da tela.
    let labels: Vec<String> = out.iter().map(|b| b.label.to_lowercase()).collect();
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for (i, b) in out.iter_mut().enumerate() {
        if labels.iter().filter(|l| **l == labels[i]).count() > 1 {
            let n = seen.entry(labels[i].clone()).or_default();
            *n += 1;
            b.label = format!("{} #{n}", b.label);
        }
    }
    out
}

/// O botão do `dialog_click`: pelo `id` ou pelo texto (o `label` de `dialog_state`, ou o texto,
/// quando é de um botão só). Dois com o mesmo texto: recusa, com o `label` e o `id` de cada um.
fn dialog_button(ui: &Ui, form: aylis_core::ComponentId, id: Option<u64>, text: &str) -> Result<aylis_core::ComponentId, String> {
    let buttons = dialog_buttons(ui, form);
    if let Some(id) = id {
        return buttons.iter().find(|b| b.id.to_u64() == id).map(|b| b.id).ok_or_else(|| format!("o diálogo não tem o botão de id {id} (dialog_state lista os botões)"));
    }
    let text = text.replace('&', "");
    let text = text.trim();
    if text.is_empty() {
        return Err("informe `text` (o texto ou o label do botão) ou `id`".into());
    }
    if let Some(b) = buttons.iter().find(|b| b.label.eq_ignore_ascii_case(text)) {
        return Ok(b.id);
    }
    let same: Vec<&DialogButton> = buttons.iter().filter(|b| b.text.eq_ignore_ascii_case(text)).collect();
    match same.as_slice() {
        [one] => Ok(one.id),
        [] => {
            // Um botão escondido (uma página do assistente que não é a do passo): como antes.
            descendants(ui, form)
                .into_iter()
                .find(|&c| ui.get::<aylis_controls::Button>(c).is_some_and(|b| b.text.replace('&', "").eq_ignore_ascii_case(text)))
                .ok_or_else(|| format!("o diálogo não tem o botão '{text}'"))
        }
        many => {
            let list: Vec<String> = many.iter().map(|b| format!("\"{}\" (id {})", b.label, b.id.to_u64())).collect();
            Err(format!("o diálogo tem {} botões '{text}': escolha pelo label ou pelo id: {}", many.len(), list.join(", ")))
        }
    }
}

/// Escolhe um item de um ComboBox ou ListBox do diálogo, como o usuário: muda o `item_index`
/// e dispara o `on_change` (o diálogo reage como ao clique). `list` é a posição em
/// `dialog_choosers`, ou o rótulo do campo; sem ele, a primeira lista que tiver o item.
/// `item` é o texto (sem diferença de maiúsculas) ou, se for um número, o índice.
fn dialog_select(ui: &mut Ui, form: aylis_core::ComponentId, list: &Value, item: &Value) -> Result<(), String> {
    let items_of = |ui: &Ui, c: aylis_core::ComponentId| -> Vec<String> {
        match ui.get::<aylis_controls::ComboBox>(c) {
            Some(b) => b.item_list().iter().map(|s| s.to_string()).collect(),
            None => ui.get::<aylis_controls::ListBox>(c).map(|l| l.item_list().to_vec()).unwrap_or_default(),
        }
    };
    let index_in = |items: &[String]| -> Option<usize> {
        match item {
            Value::Number(n) => n.as_u64().map(|n| n as usize).filter(|&n| n < items.len()),
            Value::String(t) => items.iter().position(|i| i.eq_ignore_ascii_case(t.trim())),
            _ => None,
        }
    };
    let choosers = dialog_choosers(ui, form);
    if choosers.is_empty() {
        return Err("o diálogo não tem lista nem caixa de escolha".into());
    }
    let wanted = |t: &str| t.replace(['&', ':'], "").trim().to_lowercase();
    let candidates: Vec<_> = match list {
        Value::Number(n) => vec![*n.as_u64().and_then(|n| choosers.get(n as usize)).ok_or_else(|| format!("o diálogo tem {} lista(s) (0 a {})", choosers.len(), choosers.len() - 1))?],
        Value::String(t) if !t.trim().is_empty() => {
            let found: Vec<_> = choosers.iter().copied().filter(|&c| wanted(&field_caption(ui, c)) == wanted(t)).collect();
            if found.is_empty() {
                return Err(format!("o diálogo não tem a lista '{t}'"));
            }
            found
        }
        _ => choosers,
    };
    let (id, index) = candidates
        .iter()
        .find_map(|&c| index_in(&items_of(ui, c)).map(|i| (c, i)))
        .ok_or_else(|| format!("nenhuma lista do diálogo tem o item {item}"))?;
    if ui.control(id).is_some_and(|c| !c.enabled()) {
        return Err("a lista está desabilitada".into());
    }
    let before = ui.get_prop(id, "item_index").ok().and_then(|v| v.to_i64().ok()).unwrap_or(-1);
    ui.set_prop(id, "item_index", index as i64).map_err(|e| e.to_string())?;
    if before != index as i64 {
        let text = items_of(ui, id).get(index).cloned().unwrap_or_default();
        ui.fire(id, "on_change", &aylis_core::EventArgs::Text(text));
    }
    Ok(())
}

/// Um fonte: o caminho dado, ou relativo à pasta do código do projeto.
fn source_file(state: &Shared, path: &str) -> Result<std::path::PathBuf, String> {
    aylis_designer::code::source_file(state.borrow().project.as_ref(), path)
}

/// O fonte de `read_code`/`edit_code`: `file` (caminho, ou relativo à pasta do código) ou o
/// código do form `form` (vazio: o aberto).
fn code_target(state: &Shared, args: &Value) -> Result<std::path::PathBuf, String> {
    match arg(args, "file") {
        "" => code_file(state, arg(args, "form")),
        path => source_file(state, path),
    }
}

/// Acha o componente pelo nome no form aberto (vazio: o form).
fn component(state: &Shared, name: &str) -> Result<aylis_core::ComponentId, String> {
    let st = state.borrow();
    if name.is_empty() {
        return Ok(st.doc.root);
    }
    st.doc.ui.find_in(st.doc.root, name).ok_or_else(|| format!("o form aberto não tem o componente '{name}'"))
}

/// A chave da configuração da IDE (e do `set_project_setting` como `ide.mcp_live`): o agente
/// "ao vivo" (o padrão), no form que o usuário vê; desligada, nos forms dele, sem trocar a aba
/// nem a seleção ([`on_agent_form`]).
pub const MCP_LIVE_OPTION: &str = "mcp_live";

/// As ferramentas que agem no form aberto (`st.doc`): fora do modo ao vivo, no form do agente.
const AGENT_FORM_TOOLS: &[&str] = &[
    "project_info", "open_form", "list_components", "get_component", "set_property", "set_properties", "add_component", "move_component", "delete_component",
    "get_layout", "set_layout", "patch_layout", "save", "undo", "redo", "select", "read_code", "edit_code", "new_form", "new_frame",
];

/// Liga ou desliga o modo ao vivo e guarda na configuração (as Opções e o `ide.mcp_live`).
pub fn set_live(state: &Shared, on: bool) {
    state.borrow_mut().mcp_live = on;
    crate::actions::update_config(MCP_LIVE_OPTION, Value::from(on));
}

/// O que o usuário está vendo, para voltar a ele depois de uma ferramenta do agente.
struct UserView {
    path: Option<std::path::PathBuf>,
    active: usize,
    pending: Option<String>,
    code_view: bool,
}

/// A aba do form `path` do agente; fechada pelo usuário, abre de novo sem ativar (sem form
/// nenhum na tela, ela é a única e fica à vista).
fn agent_tab(st: &mut crate::state::State, path: &std::path::Path) -> Option<usize> {
    if let Some(i) = st.find_tab_path(path) {
        return Some(i);
    }
    let project = st.project.clone()?;
    let same = |file: &str| aylis_tools::instances::same_path(&project.file(file), path);
    let (form, variant) = project.forms.iter().find_map(|f| {
        if same(&f.file) {
            return Some((f.name.clone(), None));
        }
        project.variants_of(&f.name).into_iter().find(|v| same(&aylis_project::variant_file(&f.file, v))).map(|v| (f.name.clone(), Some(v)))
    })?;
    let mut doc = crate::actions::project_document(&project, &form, variant.as_deref()).ok()?;
    doc.set_dark(st.doc.dark);
    if st.no_form {
        return Some(st.open_tab(doc));
    }
    st.tabs.push(Some(doc));
    Some(st.tabs.len() - 1)
}

/// Roda `f` no form do agente. Ao vivo, é o da tela (nada muda). Fora dele, a aba do agente
/// vira a ativa só durante `f` (as ferramentas são as mesmas, sem cópia) e a do usuário volta
/// depois, com a seleção de cada form como estava: o agente não troca a aba, a seleção nem a
/// vista (designer ou código) de quem usa a IDE. O form em que `f` terminar (o que o
/// `open_form` ou o `new_form` abriu) passa a ser o do agente; sem nenhum ainda, é o da tela.
pub(crate) fn on_agent_form<R>(state: &Shared, f: impl FnOnce() -> R) -> R {
    if state.borrow().mcp_live {
        return f();
    }
    let (user, before) = {
        let mut st = state.borrow_mut();
        let user = UserView { path: st.doc.path.clone(), active: st.active, pending: st.pending.clone(), code_view: st.code_view };
        let wanted = st.agent_form.clone();
        match wanted.and_then(|p| agent_tab(&mut st, &p)) {
            Some(i) => st.switch_to(i),
            None => st.agent_form = None,
        }
        let before = (st.doc.path.clone(), selection_names(&st.doc));
        (user, before)
    };
    let result = f();
    let mut st = state.borrow_mut();
    if !st.no_form {
        // A seleção do form em que o agente mexeu fica como estava (a do usuário, se for o mesmo),
        // pelos nomes: o desfazer e o `set_layout` refazem os componentes.
        let (path, names) = before;
        if st.doc.path == path && selection_names(&st.doc) != names {
            let doc = &mut st.doc;
            let ids: Vec<ComponentId> = names.iter().filter_map(|n| if n.is_empty() { Some(doc.root) } else { doc.ui.find_in(doc.root, n) }).collect();
            doc.selection = ids.last().copied();
            doc.selected = ids;
            doc.sync_reveal();
        }
        st.agent_form = st.doc.path.clone();
    }
    let back = match &user.path {
        Some(p) => st.find_tab_path(p),
        None => (user.active < st.tab_count() && st.tab(user.active).is_some_and(|d| d.path.is_none())).then_some(user.active),
    };
    if let Some(i) = back {
        st.switch_to(i);
    }
    st.pending = user.pending;
    st.code_view = user.code_view;
    result
}

/// Os nomes dos selecionados, o principal por último (o form é `""`).
fn selection_names(doc: &crate::document::Document) -> Vec<String> {
    let name = |id: ComponentId| if id == doc.root { String::new() } else { doc.ui.name(id).unwrap_or_default().to_string() };
    let mut names: Vec<String> = doc.selected.iter().copied().filter(|&id| Some(id) != doc.selection).map(name).collect();
    names.extend(doc.selection.map(name));
    names
}

/// Uma ferramenta, na thread da interface (fora do modo ao vivo, as de form no form do agente:
/// [`on_agent_form`]).
pub fn run_tool(ui: &mut Ui, state: &Shared, ids: &Ids, name: &str, args: &Value) -> Result<Value, String> {
    if AGENT_FORM_TOOLS.contains(&name) {
        return on_agent_form(state, || run_tool_on(ui, state, ids, name, args));
    }
    run_tool_on(ui, state, ids, name, args)
}

fn run_tool_on(ui: &mut Ui, state: &Shared, ids: &Ids, name: &str, args: &Value) -> Result<Value, String> {
    // O que mudou no disco por fora entra nos abertos antes de qualquer ferramenta; com
    // alteração dos dois lados, o agente recebe o diff e decide (`resolve_conflict`), e nada
    // mais roda até lá (o relatório do Tabernáculo, M13).
    if !matches!(name, "resolve_conflict" | "status" | "output" | "ide_list" | "session_title") {
        let (_, conflicts) = crate::disk::check(ui, state);
        if !conflicts.is_empty() {
            let list: Vec<String> = conflicts.iter().map(|c| format!("{}:\n{}", c.file.display(), c.diff())).collect();
            return Err(format!(
                "arquivo(s) aberto(s) na IDE mudaram no disco e também têm alterações não salvas na IDE (`-` só na IDE, `+` só no disco). \
                 Resolva cada um com `resolve_conflict` (`file` e `keep`: \"disk\" recarrega do disco, \"ide\" fica com a da IDE), e depois repita a chamada:\n{}",
                list.join("\n")
            ));
        }
    }
    if let Some(result) = aylis_designer::agent::catalog_tool(name, args) {
        return result;
    }
    if !(name == "set_property" && arg(args, "property") == "name") {
        let mut st = state.borrow_mut();
        let st = &mut *st;
        if let Some(result) = aylis_designer::agent::form_tool(&mut st.doc, st.project.as_ref(), name, args) {
            return result;
        }
    }
    match name {
        "resolve_conflict" => {
            let file = arg(args, "file");
            if file.is_empty() {
                return Err("falta `file`".into());
            }
            let keep_disk = match arg(args, "keep") {
                "disk" => true,
                "ide" => false,
                other => return Err(format!("`keep` é \"disk\" ou \"ide\" (recebido \"{other}\")")),
            };
            let path = state.borrow().project.as_ref().map(|p| p.dir().join(file)).filter(|p| p.exists()).unwrap_or_else(|| std::path::PathBuf::from(file));
            crate::disk::resolve(ui, state, &path, keep_disk)?;
            Ok(Value::String(if keep_disk { "recarregado do disco".into() } else { "fica a versão da IDE (salve para gravar por cima do disco)".into() }))
        }
        "project_info" => {
            let st = state.borrow();
            // Fora do modo ao vivo, o aberto é o form do agente (`live` diz qual vale).
            let open = json!({ "form": st.doc.form_name(), "file": st.doc.path.as_ref().map(|p| p.display().to_string()), "modified": st.doc.modified, "live": st.mcp_live });
            let Some(p) = &st.project else { return Ok(json!({ "project": null, "open": open })) };
            let group = st.group.as_ref().map(|g| json!({ "file": g.path.display().to_string(), "projects": g.projects }));
            let forms = project_tools::forms(p);
            let mut info = json!({ "project": p.name, "dir": p.dir().display().to_string(), "forms": forms, "open": open });
            if let Some(group) = group {
                info["group"] = group;
            }
            Ok(info)
        }
        "open_form" => {
            let form = arg(args, "name").to_string();
            let variant = Some(arg(args, "variant")).filter(|v| !v.is_empty()).map(str::to_string);
            if state.borrow().project.as_ref().and_then(|p| p.form(&form)).is_none() {
                return Err(format!("o projeto não tem o form '{form}'"));
            }
            crate::actions::open_project_variant(state, &form, variant.as_deref());
            let st = state.borrow();
            if st.status.starts_with('⚠') {
                return Err(st.status.clone());
            }
            // Aberto com propriedades que a classe não tem (um form de outra versão): o agente fica
            // sabendo, e o valor delas volta ao salvar.
            if !st.doc.load_warnings.is_empty() {
                return Ok(Value::String(format!("aberto: {}; avisos: {}", st.doc.title(), st.doc.load_warnings.join("; "))));
            }
            Ok(Value::String(format!("aberto: {}", st.doc.title())))
        }
        // O nome muda o designer e o resto do projeto (o código e os outros forms), como no Object
        // Inspector; as outras propriedades, no `form_tool` do crate do designer (o relatório do
        // Tabernáculo, M08: só mudava o form).
        "set_property" if arg(args, "property") == "name" => {
            let id = component(state, arg(args, "component"))?;
            let value = args.get("value").cloned().unwrap_or(Value::Null);
                // Como renomear no Object Inspector: o designer, e depois o resto do projeto (o
                // código e os outros forms; o relatório do Tabernáculo, M08: só mudava o form).
                let new = value.as_str().unwrap_or_default().to_string();
                let (kind, old) = {
                    let st = state.borrow();
                    let kind = if id == st.doc.root { crate::rename::Renamed::Form } else { crate::rename::Renamed::Component };
                    (kind, st.doc.ui.name(id).unwrap_or_default().to_string())
                };
                if old != new {
                    if let Some(message) = crate::rename::refused_while_loading(state, kind, &old) {
                        return Err(message);
                    }
                }
                {
                    let mut st = state.borrow_mut();
                    st.doc.begin_change();
                    st.doc.rename_component(id, &new)?;
                }
                let started = crate::rename::after_rename(ui, state, ids, kind, &old, &new);
                let status = state.borrow().status.clone();
                return Ok(Value::String(if started && !status.is_empty() { format!("name alterado; {status}") } else { "name alterado".into() }));
        }
        "save" => {
            if args.get("all").and_then(Value::as_bool).unwrap_or(false) {
                let modified = {
                    let st = state.borrow();
                    (0..st.tab_count()).filter(|&i| st.tab(i).is_some_and(|d| d.modified)).count()
                };
                // O save_all devolve os que ficaram sem salvar (forms novos, sem arquivo).
                let unsaved = crate::actions::save_all(state);
                let saved = modified - unsaved.min(modified);
                // E o código alterado nos editores (o do edit_code também).
                let code = crate::codewindow::save_embedded(ui, true);
                Ok(Value::String(if unsaved > 0 {
                    format!("{saved} form(s) e {code} fonte(s) salvo(s); {unsaved} form(s) sem arquivo (salve pela IDE)")
                } else {
                    format!("{saved} form(s) e {code} fonte(s) salvo(s)")
                }))
            } else {
                if state.borrow().doc.path.is_none() {
                    return Err("o form não tem arquivo (sem projeto): salve pela IDE".into());
                }
                crate::actions::save(state, false);
                Ok(Value::String(state.borrow().status.clone()))
            }
        }
        "generate_code" => {
            let files = crate::actions::generate_code(ui, state)?;
            let st = state.borrow();
            let project = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            Ok(project_tools::generated(project, &files, st.run_target == aylis_tools::Target::Web))
        }
        "open_project" => {
            let path = std::path::PathBuf::from(arg(args, "path"));
            // Já aberto (outra sessão trouxe esta para cá, ou o usuário abriu): fica como está,
            // sem recarregar e perder o que ainda não foi salvo.
            let open = state.borrow().project.as_ref().is_some_and(|p| aylis_tools::instances::same_path(&p.path, &path));
            if !open {
                crate::actions::open_recent(ui, state, ids, &path);
            }
            let st = state.borrow();
            match &st.project {
                Some(p) => Ok(json!({ "project": p.name, "status": st.status })),
                None => Err(st.status.clone()),
            }
        }
        "open_code" => {
            let file = match arg(args, "file") {
                "" => code_file(state, arg(args, "form"))?,
                path => source_file(state, path)?,
            };
            let line = args.get("line").and_then(Value::as_u64).unwrap_or(1) as usize;
            crate::codewindow::open(ui, &file, line)?;
            Ok(Value::String(file.display().to_string()))
        }
        "read_code" => {
            let file = code_target(state, args)?;
            let (text, unsaved) = match crate::codewindow::text_of(ui, &file) {
                Some(text) => {
                    let unsaved = crate::codewindow::embedded_tabs(ui).iter().any(|(f, m)| *m && *f == crate::debugger::norm(&file));
                    (text, unsaved)
                }
                None => (std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?, false),
            };
            Ok(aylis_designer::code::read_reply(&file, text, unsaved, args))
        }
        "edit_code" => {
            // Um fonte que ainda não existe, com `old` vazio: é criado com `new` (o arquivo por
            // assunto; relatório do RTSPlayer, 10/11).
            let wanted = arg(args, "file");
            if arg(args, "old").is_empty() && !wanted.is_empty() && source_file(state, wanted).is_err() {
                let project = state.borrow().project.clone().ok_or("abra um projeto antes (open_project)")?;
                let file = crate::actions::new_source(&project, wanted, arg(args, "new"))?;
                let note = "criado; declare o mod dele (no lib.rs ou no módulo pai) com edit_code";
                return Ok(json!({ "file": file.display().to_string(), "created": true, "note": note }));
            }
            let file = code_target(state, args)?;
            aylis_designer::code::refuse_form_file(&file)?;
            let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
            let (count, line) = crate::codewindow::edit_text(ui, &file, arg(args, "old"), arg(args, "new"), all)?;
            let saved = if args.get("save").and_then(Value::as_bool).unwrap_or(false) {
                crate::codewindow::save_file(ui, &file).map_err(|e| format!("a troca foi feita no editor ({count} vez(es), linha {line}), mas {e}"))?
            } else {
                false
            };
            Ok(json!({ "file": file.display().to_string(), "replaced": count, "line": line, "saved": saved }))
        }
        "editor_type" => {
            let form = crate::codewindow::code_form(ui).ok_or("a janela de código não está aberta (open_code)")?;
            // O agente digita mesmo no fonte travado para o usuário (a IDE aberta por ele).
            crate::codewindow::as_agent(ui, |ui| ui.text_input(form, arg(args, "text")));
            Ok(crate::codewindow::editor_state(ui))
        }
        "editor_key" => {
            let form = crate::codewindow::code_form(ui).ok_or("a janela de código não está aberta (open_code)")?;
            let (modifiers, key) = aylis_core::parse_shortcut(arg(args, "key")).ok_or("tecla inválida")?;
            let event = aylis_core::KeyEvent { key, modifiers, ..Default::default() };
            crate::codewindow::as_agent(ui, |ui| {
                ui.key_down(form, event);
                ui.key_up(form, event);
            });
            Ok(crate::codewindow::editor_state(ui))
        }
        "editor_hover" => {
            let line = args.get("line").and_then(Value::as_u64).unwrap_or(1) as usize;
            let column = args.get("column").and_then(Value::as_u64).unwrap_or(1) as usize;
            if !crate::codewindow::hover_at(ui, line, column) {
                return Err("a janela de código não está aberta".into());
            }
            Ok(Value::String("pedido".into()))
        }
        "editor_state" => Ok(crate::codewindow::editor_state(ui)),
        "dialog_state" => {
            let form = top_dialog(ui).ok_or("nenhum diálogo aberto")?;
            Ok(dialog_json(ui, form))
        }
        "dialog_check" => {
            let form = automatable_dialog(ui)?;
            let text = arg(args, "text");
            let checked = args.get("checked").and_then(Value::as_bool).unwrap_or(true);
            let mut all = vec![form];
            let mut i = 0;
            while i < all.len() {
                all.extend(ui.children(all[i]).iter().copied());
                i += 1;
            }
            let id = all
                .into_iter()
                .find(|&c| ui.get::<aylis_controls::CheckBox>(c).is_some_and(|b| b.text.eq_ignore_ascii_case(text)))
                .ok_or_else(|| format!("o diálogo não tem a caixa '{text}'"))?;
            let _ = ui.set_prop(id, "checked", checked);
            Ok(dialog_json(ui, form))
        }
        "dialog_select" => {
            let form = automatable_dialog(ui)?;
            let list = args.get("list").cloned().unwrap_or(Value::Null);
            let item = args.get("item").cloned().ok_or("falta `item` (o texto ou o índice)")?;
            dialog_select(ui, form, &list, &item)?;
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "dialog_click" => {
            let form = automatable_dialog(ui)?;
            let id = dialog_button(ui, form, args.get("id").and_then(Value::as_u64), arg(args, "text"))?;
            if ui.control(id).is_some_and(|c| !c.enabled()) {
                return Err("o botão está desabilitado".into());
            }
            ui.click(id);
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "menu" => {
            // Pelo `id` de `ide_menus` ou pelo caminho (M10 do Tabernáculo).
            let id = match args.get("id").and_then(Value::as_u64) {
                Some(id) => menu_item_by_id(ui, id)?,
                None if arg(args, "path").is_empty() => return Err("informe `path` (o caminho, como ide_menus lista) ou `id`".into()),
                None => menu_item(ui, ids, arg(args, "path"))?,
            };
            if ui.get::<aylis_controls::MenuItem>(id).is_some_and(|m| !m.enabled) {
                return Err("o item está desabilitado".into());
            }
            ui.fire(id, "on_click", &aylis_core::EventArgs::None);
            Ok(json!({ "dialog": top_dialog(ui).map(|f| dialog_json(ui, f)) }))
        }
        "dialog_type" | "dialog_key" => {
            let form = automatable_dialog(ui)?;
            if name == "dialog_type" {
                ui.text_input(form, arg(args, "text"));
            } else {
                let (modifiers, key) = aylis_core::parse_shortcut(arg(args, "key")).ok_or("tecla inválida")?;
                let event = aylis_core::KeyEvent { key, modifiers, ..Default::default() };
                ui.key_down(form, event);
                ui.key_up(form, event);
            }
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "sources" => {
            let st = state.borrow();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            Ok(project_tools::sources(p))
        }
        "usages" => {
            let project = state.borrow().project.clone().ok_or("abra um projeto antes (open_project)")?;
            project_tools::usages(&project, args, &crate::projectsearch::open_forms(state))
        }
        "breakpoint" => {
            let file = code_file(state, arg(args, "file"))?;
            let line = args.get("line").and_then(Value::as_u64).filter(|&l| l > 0).ok_or("falta `line` (a partir de 1)")? as usize;
            let on = args.get("on").and_then(Value::as_bool).unwrap_or(true);
            if crate::debugger::breakpoints_of(state, &file).contains(&line) != on {
                crate::debugger::toggle_breakpoint(ui, state, &file, line);
            }
            Ok(json!({ "file": file.display().to_string(), "lines": crate::debugger::breakpoints_of(state, &file) }))
        }
        "run" => {
            crate::debugger::run(ui, state);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug" => {
            restricted(state)?;
            crate::debugger::start(ui, state);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug_command" => {
            use crate::debugger::Cmd;
            let cmd = match arg(args, "command") {
                "continue" => Cmd::Continue,
                "step_over" => Cmd::StepOver,
                "step_in" => Cmd::StepIn,
                "step_out" => Cmd::StepOut,
                "pause" => Cmd::Pause,
                "stop" => Cmd::Stop,
                "run_to" => {
                    let file = code_file(state, arg(args, "file"))?;
                    let line = args.get("line").and_then(Value::as_u64).ok_or("falta `line`")? as usize;
                    crate::debugger::run_to_cursor(ui, state, &file, line);
                    return Ok(Value::String(state.borrow().status.clone()));
                }
                other => return Err(format!("comando de depuração desconhecido: {other}")),
            };
            crate::debugger::command(ui, state, cmd);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug_state" => Ok(crate::debugger::snapshot(state, Some(arg(args, "evaluate")))),
        "status" => {
            // As chamadas que passaram do prazo, ainda rodando ou com o resultado por ler (M12).
            let tasks = crate::mcp_tasks::list();
            let status = state.borrow().status.clone();
            // A versão da IDE junto, para relatar problemas.
            let version = env!("CARGO_PKG_VERSION");
            Ok(if tasks.as_array().is_some_and(|t| t.is_empty()) { json!({ "status": status, "version": version }) } else { json!({ "status": status, "version": version, "tasks": tasks }) })
        }
        "stop" => {
            crate::actions::stop(state);
            Ok(Value::String("parando".into()))
        }
        "output" => output_json(&state.borrow(), args),
        "ide_menus" => Ok(Value::Array(menu_items(ui, ids))),
        "new_project" => {
            let (project, notes) = aylis_tools::new_project::create(args, crate::wizard::aylis_tool().as_deref())?;
            crate::actions::open_recent(ui, state, ids, &project.path);
            Ok(json!({ "project": project.name, "path": project.path.display().to_string(), "status": state.borrow().status, "notes": notes }))
        }
        "close_project" => {
            if crate::actions::close_project(ui, state) {
                Ok(Value::String("projeto fechado".into()))
            } else {
                // O que não está salvo (o relatório do Tabernáculo, M05: respondia "fechado").
                Err(format!("não fechou: {}. Salve com `save` (`all: true`) ou chame de novo para descartar.", state.borrow().status))
            }
        }
        "new_form" => {
            let form = arg(args, "name").to_string();
            let (folder, file) = (arg(args, "folder"), arg(args, "file"));
            if !folder.is_empty() && !file.is_empty() {
                return Err("use `folder` (a subpasta de forms/) ou `file` (o arquivo inteiro), não os dois".into());
            }
            if state.borrow().project.is_none() {
                return Err("abra um projeto antes (open_project)".into());
            }
            // `folder`: a subpasta de forms/ (M17 do Tabernáculo), como o "Novo form" da IDE.
            crate::actions::create_form(state, &form, args.get("data_module").and_then(Value::as_bool).unwrap_or(false), folder)?;
            // `file`: o arquivo (e a subpasta) do form, em vez do que sai do nome.
            if !file.is_empty() {
                crate::actions::move_form(state, &form, file)?;
            }
            crate::actions::open_project_form(state, &form);
            let path = state.borrow().project.as_ref().and_then(|p| p.form(&form).map(|f| f.file.clone())).unwrap_or_default();
            Ok(Value::String(format!("form {form} criado e aberto ({path})")))
        }
        "move_form" => {
            let form = arg(args, "name").to_string();
            Ok(Value::String(crate::actions::move_form(state, &form, arg(args, "file"))?))
        }
        "remove_form" => {
            let form = arg(args, "name").to_string();
            let mut st = state.borrow_mut();
            let project = st.project.as_mut().ok_or("abra um projeto antes (open_project)")?;
            project.remove_form(&form).and_then(|_| project.save())?;
            if let Some(i) = st.find_tab(&form) {
                st.close_tab(i);
            }
            Ok(Value::String(format!("form {form} removido do projeto")))
        }
        "rename_project" => {
            let name = arg(args, "name");
            let new_identifier = args.get("new_identifier").and_then(Value::as_bool).unwrap_or(false);
            let report = crate::actions::rename_project(ui, state, ids, name, new_identifier)?;
            Ok(json!({ "path": report.path.display().to_string(), "changed": report.changed, "kept": report.kept }))
        }
        "set_main_form" => {
            let form = arg(args, "name");
            if state.borrow().project.as_ref().and_then(|p| p.form(form)).is_none() {
                return Err(format!("o projeto não tem o form '{form}'"));
            }
            crate::actions::set_main_form(state, form);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "project_settings" => {
            let st = state.borrow();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            let mut v = project_tools::settings(p)?;
            // As opções da IDE (não do projeto) que o `set_project_setting` muda com `ide.`.
            v["ide"] = ide_options(&st);
            Ok(v)
        }
        "set_project_setting" => {
            let key = arg(args, "key");
            if key.is_empty() {
                return Err("falta `key`".into());
            }
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            if let Some(option) = key.strip_prefix("ide.") {
                return set_ide_option(state, option, &value);
            }
            let mut st = state.borrow_mut();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            let updated = project_tools::with_setting(p, key, &value)?;
            st.status = format!("{key} alterado e salvo");
            st.project = Some(updated);
            Ok(Value::String(st.status.clone()))
        }
        "targets" => {
            let st = state.borrow();
            let list: Vec<Value> = aylis_tools::Target::ALL.iter().map(|t| json!({ "id": format!("{t:?}").to_lowercase(), "name": t.name(), "selected": *t == st.run_target })).collect();
            Ok(Value::Array(list))
        }
        "set_target" => {
            let target = aylis_tools::Target::parse(arg(args, "target"))?;
            state.borrow_mut().run_target = target;
            Ok(Value::String(format!("alvo: {}", target.name())))
        }
        "build" => {
            restricted(state)?;
            crate::codewindow::save_all(ui);
            crate::jobs::build(state, args.get("release").and_then(Value::as_bool).unwrap_or(false));
            Ok(Value::String(state.borrow().status.clone()))
        }
        "run_without_debug" => {
            restricted(state)?;
            if args.get("coverage").and_then(Value::as_bool).unwrap_or(false) {
                // Pela ferramenta de cobertura do Rust (o `coverage` lê as linhas depois).
                crate::actions::run_coverage(ui, state);
            } else if args.get("release").and_then(Value::as_bool).unwrap_or(false) {
                crate::actions::run_release(ui, state);
            } else {
                crate::actions::run_project(ui, state);
            }
            Ok(Value::String(state.borrow().status.clone()))
        }
        "publish" => {
            let target = match arg(args, "target") {
                "" => state.borrow().run_target,
                t => aylis_tools::Target::parse(t)?,
            };
            let out_dir = Some(arg(args, "out_dir")).filter(|d| !d.is_empty()).map(std::path::PathBuf::from);
            restricted(state)?;
            crate::codewindow::save_all(ui);
            // As opções do diálogo Publicar (o pacote do Android e o instalador do Windows); a
            // senha da chave do Android não passa por aqui: vem do ambiente
            // (`AYLIS_KEYSTORE_PASSWORD`), ou sai com a chave de depuração.
            let flag = |key: &str| args.get(key).and_then(Value::as_bool).unwrap_or(false);
            let abis = args.get("abis").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            // `sign` false: o Windows sai sem assinar desta vez (o certificado é o das Opções).
            let unsigned = args.get("sign").and_then(Value::as_bool) == Some(false);
            let extras = crate::jobs::PublishExtras { bundle: flag("bundle"), installer: flag("installer"), key_password: None, abis, unsigned, ..Default::default() };
            crate::jobs::publish_with(state, target, out_dir, extras);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "select" => {
            let names: Vec<String> = args.get("components").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            let found = names.iter().map(|n| component(state, n)).collect::<Result<Vec<_>, _>>()?;
            // Fora do modo ao vivo, a seleção é do usuário: o agente só confere os nomes.
            if !state.borrow().mcp_live {
                return Ok(Value::String(format!("{} achado(s); com ide.mcp_live desligado a seleção da IDE não muda", names.len())));
            }
            state.borrow_mut().doc.select_many(found);
            Ok(Value::String(format!("{} selecionado(s)", names.len())))
        }
        "debug_variables" => {
            let reference = args.get("reference").and_then(Value::as_i64).filter(|r| *r > 0).ok_or("falta `reference` (o de uma variável com campos)")?;
            let vars = crate::debugger::children(state, reference)?;
            Ok(Value::Array(vars.iter().take(500).map(|v| json!({ "name": v.name, "value": v.value, "type": v.kind, "reference": v.children })).collect()))
        }
        "debug_frame" => {
            let index = args.get("index").and_then(Value::as_u64).ok_or("falta `index`")? as usize;
            crate::debugger::select_frame(ui, state, index)?;
            Ok(crate::debugger::snapshot(state, None))
        }
        "breakpoint_condition" => {
            let file = code_file(state, arg(args, "file"))?;
            let line = args.get("line").and_then(Value::as_u64).filter(|&l| l > 0).ok_or("falta `line` (a partir de 1)")? as usize;
            crate::debugger::set_condition(ui, state, &file, line, arg(args, "condition"), arg(args, "hits"));
            Ok(json!({ "file": file.display().to_string(), "line": line, "condition": crate::debugger::condition_of(state, &file, line) }))
        }
        // Frame, tema, traduções, ícone, verificação e testes (M18 e M19 do Tabernáculo).
        _ => crate::mcp_project::run(ui, state, ids, name, args).unwrap_or_else(|| Err(format!("ferramenta desconhecida: {name}"))),
    }
}

/// As opções da IDE que valem pelo MCP (`ide.<chave>` no `set_project_setting`).
fn ide_options(st: &crate::state::State) -> Value {
    let mut options = serde_json::Map::new();
    options.insert(MCP_LIVE_OPTION.into(), Value::Bool(st.mcp_live));
    options.insert(aylis_tools::settings::MCP_HEADLESS.into(), Value::Bool(aylis_tools::settings::mcp_headless()));
    options.insert(crate::actions::BACKDROP_OPTION.into(), Value::from(st.backdrop.name()));
    Value::Object(options)
}

/// `set_project_setting` com `ide.<chave>`: uma opção da IDE (as mesmas das Opções → MCP).
fn set_ide_option(state: &Shared, option: &str, value: &Value) -> Result<Value, String> {
    // A única que não é de ligar e desligar.
    if option == crate::actions::BACKDROP_OPTION {
        let backdrop = value.as_str().and_then(crate::surface::Backdrop::from_name).ok_or_else(|| format!("ide.{option}: use checker, white ou black"))?;
        crate::actions::set_backdrop(state, backdrop);
        return Ok(Value::String(format!("ide.{option}: {}", backdrop.name())));
    }
    let on = match value {
        Value::Bool(b) => *b,
        Value::String(t) => match t.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "1" | "sim" => true,
            "false" | "off" | "0" | "não" | "nao" => false,
            _ => return Err(format!("ide.{option}: use true ou false")),
        },
        _ => return Err(format!("ide.{option}: use true ou false")),
    };
    match option {
        MCP_LIVE_OPTION => set_live(state, on),
        aylis_tools::settings::MCP_HEADLESS => aylis_tools::settings::set_flag(aylis_tools::settings::MCP_HEADLESS, on)?,
        _ => return Err(format!("a IDE não tem a opção '{option}' (as que valem: ide.{MCP_LIVE_OPTION}, ide.{}, ide.{})", aylis_tools::settings::MCP_HEADLESS, crate::actions::BACKDROP_OPTION)),
    }
    let text = format!("ide.{option}: {on}");
    state.borrow_mut().status = text.clone();
    Ok(Value::String(text))
}

/// `output`: as últimas linhas do histórico das mensagens, cada uma com a origem e o nível
/// (M20 do Tabernáculo: vinha o texto puro, com a compilação e o programa misturados, e era
/// limpo ao sair do projeto). Sem `previous`, só as da última execução, como o painel.
pub fn output_json(st: &crate::state::State, args: &Value) -> Result<Value, String> {
    let n = args.get("lines").and_then(Value::as_u64).unwrap_or(50) as usize;
    let source = match arg(args, "source") {
        "" | "all" => None,
        s @ ("build" | "program") => Some(s),
        other => return Err(format!("`source` é all, build ou program (recebido \"{other}\")")),
    };
    let levels: &[&str] = match arg(args, "level") {
        "" | "all" => &[],
        "warning" => &["warning", "error"],
        "error" => &["error"],
        other => return Err(format!("`level` é all, warning ou error (recebido \"{other}\")")),
    };
    let previous = args.get("previous").and_then(Value::as_bool).unwrap_or(false);
    let picked: Vec<&crate::jobs::HistoryLine> = st
        .history
        .iter()
        .filter(|l| previous || l.run == st.run_number)
        .filter(|l| source.is_none_or(|s| l.source() == s))
        .filter(|l| levels.is_empty() || levels.contains(&l.kind.level()))
        .collect();
    let lines: Vec<Value> = picked[picked.len().saturating_sub(n)..]
        .iter()
        .map(|l| {
            let mut v = json!({ "source": l.source(), "level": l.kind.level(), "text": l.text });
            if previous {
                v["run"] = json!(l.run);
                v["project"] = json!(l.project);
            }
            v
        })
        .collect();
    Ok(json!({ "lines": lines, "matching": picked.len(), "run": st.run_number }))
}

/// Compilar, executar, publicar e testar num projeto em modo restrito: o erro, para o agente
/// dizer ao usuário (a confiança é só dele, pelo diálogo da IDE; o MCP não confirma).
pub(crate) fn restricted(state: &Shared) -> Result<(), String> {
    if !crate::trust::granted(state) {
        return Err(aylis_tools::trust::RESTRICTED.into());
    }
    Ok(())
}

#[cfg(test)]
mod wait_tests {
    use super::*;

    /// `max_wait` acima do prazo do cliente MCP perdia a resposta (relatório do RTSPlayer de
    /// 13/11, item 9): fica no máximo em `MAX_WAIT`.
    #[test]
    fn max_wait_stays_within_the_client_deadline() {
        assert_eq!(args_wait(&serde_json::json!({})), 45);
        assert_eq!(args_wait(&serde_json::json!({ "max_wait": 20 })), 20);
        assert_eq!(args_wait(&serde_json::json!({ "max_wait": 200 })), MAX_WAIT);
    }
}
