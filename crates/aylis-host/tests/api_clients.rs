//! O cliente gerado de uma API em cada linguagem do protocolo, de ponta a ponta: cria o projeto,
//! gera o código, compila e roda pelo `aylis-host` contra o servidor do `examples/Anexos` (entrar, a
//! recusa, enviar, listar, baixar, excluir, a conversa por WebSocket e os avisos) e contra uma API
//! que devolve o que recebeu (datas, listas, opcionais e palavras reservadas). Linguagens sem
//! compilador na máquina são puladas.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis_project::{Language, Project, apiclient, codegen};
use aylis_tools::{Control, hostlang};

/// Um processo do teste: sai junto com ele, também numa falha no meio.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "é o servidor: os outros testes o abrem como processo"]
fn serve() {
    aylis::service::run(anexos::app).unwrap();
}

/// O servidor, o endereço e a senha do `admin`.
fn start(dir: &Path) -> (Server, String, String) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["serve", "--exact", "--ignored", "--nocapture"])
        .env("ANEXOS_DATA_DIR", dir.join("data"))
        .env("ANEXOS_PORT", "0")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
    let server = Server(child);
    let url = lines.find_map(|l| l.split_once("API: http").map(|(_, rest)| format!("http{rest}"))).expect("o servidor ligou");
    std::thread::spawn(move || lines.for_each(drop));
    let first = std::fs::read_to_string(dir.join("data/first-access.txt")).unwrap();
    let password = first.lines().find_map(|l| l.strip_prefix("senha: ")).expect("a senha").to_string();
    (server, url.trim_end_matches("/api").to_string(), password)
}

/// Uma API que devolve o corpo que recebeu: o endereço e o começo de cada pedido.
fn echo() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let list = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let list = list.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    if reader.read_line(&mut head).unwrap_or(0) == 0 {
                        return;
                    }
                }
                let size = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                list.lock().unwrap().push(head);
                let stream = reader.get_mut();
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(&body);
            });
        }
    });
    (url, seen)
}

fn data(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/api_clients").join(file)
}

/// O projeto da linguagem com as duas APIs, os componentes delas e o fonte do teste no form.
fn project(base: &Path, lang: Language, source: &str) -> Project {
    let mut project = aylis_project::create(base, "Cliente", lang).unwrap();
    let anexos = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/AnexosApp/apis/anexos.json");
    apiclient::add(&mut project, "anexos", &anexos).unwrap();
    apiclient::add(&mut project, "loja", &data("loja.json")).unwrap();
    let form = project.file(&project.form("frmPrincipal").unwrap().file);
    let mut layout: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&form).unwrap()).unwrap();
    layout["root"]["on_show"] = "ao_abrir".into();
    layout["root"]["children"] = serde_json::json!([
        { "class": "HttpClient", "name": "httpApi" },
        { "class": "HttpClient", "name": "httpLoja" },
        { "class": "EventStreamClient", "name": "evtAvisos", "on_open": "avisos_open", "on_event": "avisos_event", "on_error": "avisos_error" },
        { "class": "WebSocketClient", "name": "wsConversa", "on_open": "conversa_open", "on_message": "conversa_message" },
    ]);
    std::fs::write(&form, layout.to_string()).unwrap();
    codegen::generate(&project).unwrap();
    std::fs::copy(data(source), codegen::form_source(&project, "frmPrincipal").unwrap()).unwrap();
    project
}

/// A tela ligada pela ponte (no navegador, no celular): ela lê o que a ponte manda e executa, até o
/// backend pedir para fechar.
fn through_the_bridge(port: u16, project: &Project) {
    let until = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < until, "a ponte não abriu");
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut ui = aylis::core::Ui::new();
    aylis_remote::register_all(&mut ui);
    let form = aylis_project::install(&mut ui, project).unwrap();
    aylis::connect_backend(&mut ui, &format!("ws://127.0.0.1:{port}")).unwrap();
    let _ = ui.show(form);
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until && !ui.close_requested() {
        ui.process_posted();
        ui.process_events();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn try_language(lang: Language, source: &str, bridge: bool) {
    let tools = match lang {
        Language::Python => None,
        _ => match hostlang::find(lang) {
            Ok(tools) => Some(tools),
            Err(_) => {
                eprintln!("[aylis-skip] {}: sem compilador, pulado", lang.name());
                return;
            }
        },
    };
    if tools.is_none() && Command::new("python").arg("--version").output().is_err() {
        eprintln!("[aylis-skip] python não encontrado: pulado");
        return;
    }
    let base = std::env::temp_dir().join(format!("aylis_api{}_{}_{}", if bridge { "_bridge" } else { "" }, lang.name().replace(['#', '+', ' '], "x"), std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("disco.txt"), "do disco").unwrap();
    let project = project(&base, lang, source);
    let backend = match &tools {
        Some(tools) => {
            let mut lines = Vec::new();
            hostlang::build(&project, tools, &project.dir().join(".aylis/build"), false, &Control::default(), &mut |e| lines.push(format!("{e:?}"))).unwrap_or_else(|e| panic!("{}: {e}\n{}", lang.name(), lines.join("\n")))
        }
        None => vec!["python".into(), "src/main.py".into()],
    };
    let (_server, url, password) = start(&base);
    let (shop, seen) = echo();
    let log = base.join("log.txt");
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut host = Server(Command::new(env!("CARGO_BIN_EXE_aylis-host"))
        .current_dir(project.code_dir())
        .args(if bridge { ["--bridge".to_string(), format!("127.0.0.1:{port}")] } else { ["--png".into(), base.join("tela.png").display().to_string()] })
        .arg("--project")
        .arg(&project.path)
        .arg("--")
        .args(&backend)
        .env("TEST_DIR", &base)
        .env("TEST_API_URL", url)
        .env("TEST_PASSWORD", password)
        .env("TEST_LOJA_URL", shop)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap());
    if bridge {
        through_the_bridge(port, &project);
        let _ = host.0.kill();
    }
    let began = Instant::now();
    while host.0.try_wait().unwrap().is_none() {
        if began.elapsed() > Duration::from_secs(60) {
            let _ = host.0.kill();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let said = std::fs::read_to_string(base.join("out.txt")).unwrap_or_else(|_| "não terminou".into());
    assert_eq!(said, "ok", "{}: {}", lang.name(), std::fs::read_to_string(&log).unwrap_or_default());

    let seen = seen.lock().unwrap();
    let asked = seen[0].to_ascii_lowercase();
    assert!(asked.starts_with("post /pedidos?desde=2026-02-01&tag=a%20b&tag=c http/1.1"), "{}: {asked}", lang.name());
    assert!(asked.contains("x-loja: 7") && asked.contains("x-key: chave"), "{}: {asked}", lang.name());
    // `ana:s:1` em base64.
    assert!(seen[1].starts_with("PUT /pedidos/3 ") && seen[1].contains("Basic YW5hOnM6MQ=="), "{}: {}", lang.name(), seen[1]);
    drop(_server);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn python_client() {
    try_language(Language::Python, "principal.py", false);
}

/// Pela ponte, uma mensagem da tela tem limite: o texto e o arquivo grandes vêm em pedaços.
#[test]
fn big_replies_cross_the_bridge() {
    try_language(Language::Python, "principal.py", true);
}

#[test]
fn csharp_client() {
    try_language(Language::CSharp, "FrmPrincipal.cs", false);
}

#[test]
fn java_client() {
    try_language(Language::Java, "FrmPrincipal.java", false);
}

#[test]
fn go_client() {
    try_language(Language::Go, "principal.go", false);
}

#[test]
fn cpp_client() {
    try_language(Language::Cpp, "principal.cpp", false);
}

#[test]
fn pascal_client() {
    try_language(Language::Pascal, "principal.pas", false);
}
