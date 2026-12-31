//! O cliente gerado da API de ponta a ponta: a tela do `AnexosApp`, sem janela, contra este servidor
//! ligado de verdade. Entrar, enviar, listar, conversar, baixar e excluir, pelos handlers dela. E o
//! cliente em TypeScript, no Bun (sem ele, pula).

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aylis::core::{EventArgs, PropValue, Ui};

struct Server(Child, std::path::PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

fn text(ui: &Ui, name: &str, prop: &str) -> String {
    match ui.get_prop(ui.find_path(&format!("frmPrincipal.{name}")).unwrap(), prop).unwrap() {
        PropValue::String(s) => s,
        other => format!("{other:?}"),
    }
}

fn set(ui: &mut Ui, name: &str, prop: &str, value: impl Into<PropValue>) {
    let id = ui.find_path(&format!("frmPrincipal.{name}")).unwrap();
    ui.set_prop(id, prop, value).unwrap();
}

fn fire(ui: &mut Ui, name: &str, event: &str, args: &EventArgs) {
    let id = ui.find_path(&format!("frmPrincipal.{name}")).unwrap();
    ui.fire(id, event, args);
}

/// Espera a resposta chegar, no papel do laço da janela.
fn wait(ui: &mut Ui, what: &str, ready: impl Fn(&Ui) -> bool) {
    let start = Instant::now();
    while !ready(ui) {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: {}", text(ui, "lblSituacao", "text"));
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Liga o servidor numa pasta temporária: ele, a pasta, o endereço e a senha do `admin`.
fn start(name: &str) -> (Server, std::path::PathBuf, String, String) {
    let dir = std::env::temp_dir().join(format!("aylis-anexos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_anexos")).env("ANEXOS_DATA_DIR", dir.join("data")).env("ANEXOS_PORT", "0").stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
    let server = Server(child, dir.clone());
    let url = lines.find_map(|l| l.strip_prefix("API: ").map(String::from)).expect("o servidor ligou");
    std::thread::spawn(move || lines.for_each(drop));
    let first = std::fs::read_to_string(dir.join("data/first-access.txt")).unwrap();
    let password = first.lines().find_map(|l| l.strip_prefix("senha: ")).expect("a senha").to_string();
    (server, dir, url.trim_end_matches("/api").to_string(), password)
}

#[test]
fn the_screen_uses_the_api_by_the_generated_client() {
    let (_server, dir, url, password) = start("app");

    let mut app = anexos_app::app().unwrap();
    let ui = &mut app.ui;
    set(ui, "httpApi", "base_url", url.clone());

    // A recusa chega com o texto da API.
    set(ui, "edtSenha", "text", "errada");
    fire(ui, "btnEntrar", "on_click", &EventArgs::None);
    wait(ui, "a recusa", |ui| text(ui, "lblSituacao", "text") != "Entrando…");
    assert!(!text(ui, "lblSituacao", "text").contains("HTTP"), "{}", text(ui, "lblSituacao", "text"));

    set(ui, "edtSenha", "text", password.clone());
    fire(ui, "btnEntrar", "on_click", &EventArgs::None);
    wait(ui, "a lista vazia", |ui| text(ui, "lblSituacao", "text") == "0 anexos");
    wait(ui, "os avisos", |ui| ui.get_prop(ui.find_path("frmPrincipal.evtAvisos").unwrap(), "connected").unwrap() == PropValue::Bool(true));

    // Outra tela aberta envia e apaga: esta acompanha sem ninguém clicar.
    let mut other = anexos_app::app().unwrap();
    let theirs = &mut other.ui;
    set(theirs, "httpApi", "base_url", url);
    set(theirs, "edtSenha", "text", password);
    fire(theirs, "btnEntrar", "on_click", &EventArgs::None);
    wait(theirs, "a outra tela", |ui| text(ui, "lblSituacao", "text") == "0 anexos");
    let shared = dir.join("da outra tela.txt");
    std::fs::write(&shared, "oi").unwrap();
    fire(theirs, "dlgEnviar", "on_select", &EventArgs::List(vec![shared.display().to_string()]));
    wait(theirs, "o envio da outra", |ui| text(ui, "lblSituacao", "text") == "1 anexos");
    wait(ui, "o aviso do envio", |ui| text(ui, "lstAnexos", "items").contains("da outra tela.txt"));
    set(theirs, "lstAnexos", "item_index", 0);
    fire(theirs, "btnExcluir", "on_click", &EventArgs::None);
    wait(theirs, "a exclusão da outra", |ui| text(ui, "lblSituacao", "text") == "0 anexos");
    wait(ui, "o aviso da exclusão", |ui| text(ui, "lblSituacao", "text") == "0 anexos");

    // O que o diálogo de arquivos entrega. Um nome com tudo o que um endereço estranha.
    let file = dir.join("ação & nota #1.txt");
    std::fs::write(&file, "olá").unwrap();
    fire(ui, "dlgEnviar", "on_select", &EventArgs::List(vec![file.display().to_string()]));
    wait(ui, "o envio", |ui| text(ui, "lblSituacao", "text") == "1 anexos");
    assert!(text(ui, "lstAnexos", "items").contains("ação & nota #1.txt   (4 bytes, de admin)"), "{}", text(ui, "lstAnexos", "items"));

    set(ui, "lstAnexos", "item_index", 0);
    fire(ui, "lstAnexos", "on_change", &EventArgs::Text(String::new()));
    wait(ui, "a conversa", |ui| ui.get_prop(ui.find_path("frmPrincipal.wsConversa").unwrap(), "connected").unwrap() == PropValue::Bool(true));
    let socket = ui.find_path("frmPrincipal.wsConversa").unwrap();
    ui.invoke(socket, "send", &[PropValue::String("chegou?".into())]).unwrap();
    wait(ui, "a mensagem", |ui| text(ui, "lstConversa", "items").contains("admin: chegou?"));

    let copy = dir.join("copia.txt");
    fire(ui, "dlgBaixar", "on_select", &EventArgs::List(vec![copy.display().to_string()]));
    wait(ui, "o download", |ui| text(ui, "lblSituacao", "text").starts_with("Gravado"));
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "olá");

    fire(ui, "btnExcluir", "on_click", &EventArgs::None);
    wait(ui, "a exclusão", |ui| text(ui, "lblSituacao", "text") == "0 anexos");
}

/// Cada linha que falha lança, e o Bun sai com erro.
const SCRIPT: &str = r#"
import { Anexos, ApiFault } from "./anexos.ts";
const must = (ok: unknown, what: string) => { if (!ok) throw new Error(what); };
const api = new Anexos(process.env.API_URL);
const refused = await api.conta.entrar({ user: "admin", password: "errada" }).catch((e) => e);
must(refused instanceof ApiFault && refused.status === 401, "a recusa");
api.signIn((await api.conta.entrar({ user: "admin", password: process.env.API_PASSWORD! })).token);

const stop = new AbortController();
const events: string[] = [];
const watching = api.anexos.acompanhar((e) => events.push(e.event + " " + e.data), stop.signal).catch(() => {});
await Bun.sleep(300);
const item = await api.anexos.enviar({ name: "ação & nota #1.txt" }, "olá");
must(item.size === 4 && item.owner === "admin", "o envio");
must((await api.anexos.listar({ search: "nota" })).items[0].id === item.id, "a lista");
must((await (await api.anexos.baixar({ id: item.id })).text()) === "olá", "o download");

const socket = api.anexos.conversar({ id: item.id });
const answer = await new Promise<string>((done, fail) => {
  socket.onopen = () => socket.send("chegou?");
  socket.onmessage = (e) => done(String(e.data));
  socket.onerror = () => fail(new Error("o WebSocket não abriu"));
  setTimeout(() => fail(new Error("sem resposta")), 10000);
});
must(JSON.parse(answer).data.text === "chegou?", answer);
socket.close();

must((await api.anexos.excluir({ id: item.id })) === undefined, "a exclusão");
const gone = await api.anexos.consultar({ id: item.id }).catch((e) => e);
must(gone instanceof ApiFault && gone.status === 404, "não existe mais");
for (let i = 0; i < 100 && events.length < 2; i++) await Bun.sleep(20);
must(events.length === 2 && events[0].startsWith("enviado {") && events[1].startsWith("apagado {"), "os avisos: " + events.join(" | "));
stop.abort();
await watching;
console.log("ok");
process.exit(0);
"#;

#[test]
fn the_typescript_client_uses_the_api() {
    if Command::new("bun").arg("--version").output().is_err() {
        eprintln!("[aylis-skip] sem o Bun: pulado");
        return;
    }
    let (_server, dir, url, password) = start("ts");
    let project = aylis_project::Project::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Anexos.aylisproj")).unwrap();
    let document = aylis_project::apiclient::document_of(&project).unwrap();
    std::fs::write(dir.join("anexos.ts"), aylis_project::apiclient::typescript(&aylis_project::apiclient::Client::read("anexos", &document))).unwrap();
    std::fs::write(dir.join("test.ts"), SCRIPT).unwrap();
    let mut child = Command::new("bun").arg("test.ts").current_dir(&dir).env("API_URL", url).env("API_PASSWORD", password).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let began = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if began.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("ok"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}
