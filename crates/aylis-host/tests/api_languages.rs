//! Uma API com o código em cada linguagem, de ponta a ponta: o projeto é criado, o código gerado e
//! compilado, e o `aylis-host` serve as rotas, a autenticação, o banco (SQLite num arquivo
//! temporário, com uma transação desfeita), os arquivos enviados, o `ApiTable`, uma tarefa agendada, o
//! WebSocket e os eventos. As mesmas conferências para todas; linguagens sem compilador na máquina
//! são puladas.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aylis_project::new_project::{NewProjectOptions, create_with};
use aylis_project::{Language, Project, ProjectKind, codegen};
use aylis_tools::{Control, hostlang, publish};
use serde_json::{Value, json};
use tungstenite::Message;

/// Um processo do teste: sai junto com ele, também numa falha no meio.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Reply {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    fn header(&self, name: &str) -> &str {
        self.head.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }
}

fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let mut head = format!("{method} /api/teste{path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    if !headers.iter().any(|(n, _)| *n == "Content-Type") {
        head.push_str("Content-Type: application/json\r\n");
    }
    headers.iter().for_each(|(n, v)| head.push_str(&format!("{n}: {v}\r\n")));
    s.write_all(format!("{head}\r\n").as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let at = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..at]).to_string();
    Reply { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), head, body: raw[at + 4..].to_vec() }
}

fn get(port: u16, path: &str) -> Reply {
    send(port, "GET", path, &[], b"")
}

fn post(port: u16, path: &str, body: Value) -> Reply {
    send(port, "POST", path, &[], body.to_string().as_bytes())
}

/// Um parâmetro: o lugar, o nome e o tipo, com `!` no fim do obrigatório.
fn param(text: &str) -> Value {
    let words: Vec<&str> = text.trim_end_matches('!').split(' ').collect();
    json!({ "place": words[0], "name": words[1], "kind": words[2], "required": text.ends_with('!') || words[0] == "path" })
}

fn route(method: &str, path: &str, handler: &str, params: &[&str], more: Value) -> Value {
    let params: Vec<Value> = params.iter().map(|p| param(p)).collect();
    let mut out = json!({ "class": "ApiRoute", "name": format!("rot_{handler}"), "methods": [method], "path": path, "handler": handler, "params": params, "access": "public" });
    more.as_object().into_iter().flatten().for_each(|(k, v)| out[k] = v.clone());
    out
}

/// O cadastro: o mesmo para todas as linguagens.
fn layout(port: u16) -> Vec<Value> {
    let none = Value::Null;
    let pedido = json!({ "place": "body", "name": "pedido", "kind": "object", "required": true, "fields": [
        { "name": "numero", "kind": "integer", "required": true },
        { "name": "cliente", "kind": "object", "required": true, "fields": [{ "name": "nome-completo", "required": true }, { "name": "vip", "kind": "boolean" }] },
        { "name": "itens", "kind": "list", "fields": [{ "name": "produto", "required": true }, { "name": "qtd", "kind": "integer", "default": "1" }] },
    ] });
    let routes = vec![
        route("get", "/soma/{a}", "somar", &["path a integer", "query b number", "query dia date!", "query volta date"], none.clone()),
        route("post", "/eco", "ecoar", &["body nomeCompleto text!", "body ligado boolean", "body lista list!", "body dados object!"], none.clone()),
        // Um objeto com campos (um objeto dentro e uma lista de objetos com um padrão) e um campo com
        // ponto no nome: o pedido tipado tem um tipo por objeto.
        route("post", "/pedido", "pedir", &[], json!({ "params": [pedido, { "place": "body", "name": "area.left", "kind": "number", "required": true }] })),
        route("get", "/recusa", "recusar", &[], none.clone()),
        route("get", "/quebra", "quebrar", &[], none.clone()),
        route("get", "/relatorio", "relatorio", &[], none.clone()),
        route("get", "/espera", "esperar", &[], none.clone()),
        route("post", "/arquivos", "enviar", &["body arquivo file!", "body legenda text"], none.clone()),
        route("post", "/contas", "gravar", &["body nome text!", "body falhar boolean"], none.clone()),
        route("get", "/contas", "contas", &[], none.clone()),
        route("post", "/entrar", "entrar", &["body senha text!"], none.clone()),
        route("post", "/renovar", "renovar", &["body token text!"], none.clone()),
        route("get", "/eu", "eu", &[], json!({ "access": "authenticated", "permission": "ler" })),
        route("post", "/sair", "sair", &[], json!({ "access": "authenticated" })),
        route("post", "/avisar", "avisar", &["body texto text!"], none),
        route("get", "/avisos", "ouvir", &[], json!({ "kind": "events" })),
        route("get", "/conversa/{sala}", "conversar", &[], json!({ "kind": "websocket" })),
        json!({ "class": "ApiTable", "name": "tabItens", "table": "itens", "path": "itens", "fields": "nome;valor;situacao", "read_only_fields": "situacao", "handler": "conferir", "access": "public" }),
    ];
    vec![
        json!({ "class": "SqliteDriver", "name": "driver" }),
        json!({ "class": "Database", "name": "db", "provider": "driver", "url_env": "TEST_DB", "migrations": "assets/migrations", "log_statements": "off" }),
        json!({ "class": "ApiServer", "name": "apiServer", "active": true, "port": port, "base_path": "/api", "auth": "jwt;api_key", "auth_handler": "quem", "secret_env": "TEST_SECRET", "database": "db", "max_body": 2_000_000, "log": false }),
        json!({ "class": "ApiModule", "name": "modTeste", "path": "/teste", "children": routes }),
        json!({ "class": "ApiTask", "name": "tarMarcar", "every": 1000, "handler": "marcar" }),
        // Um evento dos componentes, que avisa quem está ligado na API.
        json!({ "class": "Timer", "name": "tmrAviso", "interval": 200, "on_timer": "tmrAviso_timer" }),
    ]
}

fn project(base: &Path, lang: Language, port: u16) -> Project {
    let options = NewProjectOptions { kind: ProjectKind::Service, ..Default::default() };
    let project = create_with(base, "Servidor", lang, &options).unwrap();
    let form = project.file(&project.form(&project.main_form).unwrap().file);
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&form).unwrap()).unwrap();
    let children = json["root"]["children"].as_array_mut().unwrap();
    // Os eventos que o modelo do serviço já traz: o teste só tem os dele.
    children.iter_mut().for_each(|c| c.as_object_mut().unwrap().retain(|k, _| !k.starts_with("on_")));
    children.extend(layout(port));
    std::fs::write(&form, json.to_string()).unwrap();
    let migrations = project.dir().join("assets/migrations");
    std::fs::create_dir_all(&migrations).unwrap();
    std::fs::write(
        migrations.join("0001_inicio.sql"),
        "create table contas (id integer primary key, nome text not null, saldo integer not null);\ncreate table itens (id integer primary key, nome text, valor integer, situacao text);\ncreate table marcas (quando text);\n",
    )
    .unwrap();
    codegen::generate(&project).unwrap();
    project
}

/// O código do teste no lugar dos esqueletos. No Python e no TypeScript, com o começo do arquivo (os
/// imports) que a geração escreveu.
fn with_mine(lang: Language, stub: &str, events: bool, text: &str) -> String {
    let first = match lang {
        Language::Python => "\n\ndef ",
        Language::TypeScript if events => "\nexport function ",
        Language::TypeScript => "\n/** ",
        _ => return text.to_string(),
    };
    let at = stub.find(first).unwrap_or(stub.len());
    format!("{}\n{}", &stub[..at], text.replace("\r\n", "\n"))
}

/// Uma linha dos eventos do servidor (SSE) que tem `wanted`.
fn wait_event(reader: &mut impl BufRead, wanted: &str) {
    let mut line = String::new();
    while !line.contains(wanted) {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "a conexão de eventos acabou sem {wanted}");
    }
}

fn check_requests(port: u16) {
    // Os tipos dos parâmetros e o que não veio.
    let r = get(port, "/soma/40?b=1.5&dia=2026-02-28&volta=2026-03-01");
    assert_eq!((r.status, r.json()), (200, json!({ "soma": 41.5, "dia": "2026-02-28", "volta": "2026-03-01" })), "{}", r.text());
    let r = get(port, "/soma/40?dia=2026-02-28").json();
    assert_eq!((r["soma"].as_f64(), &r["volta"]), (Some(40.0), &Value::Null), "{r}");
    assert_eq!(get(port, "/soma/x?dia=2026-02-28").status, 400, "quem confere é o servidor");
    let mut sent = json!({ "nomeCompleto": "Ação \"ü\" 日本\n", "lista": [1, "dois", [3.5], null], "dados": { "a": { "b": true } } });
    let r = post(port, "/eco", sent.clone());
    sent["ligado"] = Value::Null;
    assert_eq!(r.json(), sent, "{}", r.text());

    // Os campos de um objeto, cada um no tipo gerado dele, com o padrão completado pelo servidor.
    let itens = json!([{ "produto": "caneta", "qtd": 3 }, { "produto": "lápis" }]);
    let r = post(port, "/pedido", json!({ "pedido": { "numero": 7, "cliente": { "nome-completo": "Ana ç", "vip": true }, "itens": itens }, "area.left": 1.5 }));
    assert_eq!((r.status, r.json()), (200, json!({ "numero": 7, "cliente": "Ana ç", "vip": true, "total": 4, "primeiro": "caneta", "left": 1.5 })), "{}", r.text());
    let r = post(port, "/pedido", json!({ "pedido": { "numero": 8, "cliente": { "nome-completo": "Bia" } }, "area.left": 2.5 }));
    assert_eq!((r.status, r.json()), (200, json!({ "numero": 8, "cliente": "Bia", "vip": null, "total": -1, "primeiro": "", "left": 2.5 })), "{}", r.text());
    let r = post(port, "/pedido", json!({ "pedido": { "numero": 9, "cliente": {} }, "area.left": 1 }));
    assert_eq!(r.status, 400, "o campo obrigatório de dentro: {}", r.text());

    // As recusas e o erro: o texto de uma exceção não vai para quem chama.
    let r = get(port, "/recusa");
    assert!(r.status == 409 && r.text().contains("já fechou"), "{}", r.text());
    let r = get(port, "/quebra");
    assert!(r.status == 500 && !r.text().contains("segredo interno"), "{}", r.text());

    // Uma resposta que não é JSON.
    let r = get(port, "/relatorio");
    assert_eq!((r.status, r.text().as_str(), r.header("content-type"), r.header("x-linhas")), (202, "a;b\n1;ç\n", "text/csv", "2"));
    assert!(r.header("content-disposition").contains("relatorio.csv"), "{}", r.head);

    // Os pedidos são atendidos ao mesmo tempo.
    let began = Instant::now();
    let waits: Vec<_> = (0..20).map(|_| std::thread::spawn(move || assert_eq!(get(port, "/espera").status, 204))).collect();
    waits.into_iter().for_each(|w| w.join().unwrap());
    assert!(began.elapsed() < Duration::from_millis(3000), "20 pedidos de 300 ms levaram {:?}", began.elapsed());

    // Um arquivo maior que um pedaço da ponte.
    let content: Vec<u8> = (0..1_300_000u32).map(|i| (i % 251) as u8).collect();
    let mut body = "--lim\r\nContent-Disposition: form-data; name=\"legenda\"\r\n\r\numa fotoça\r\n--lim\r\nContent-Disposition: form-data; name=\"arquivo\"; filename=\"foto.bin\"\r\nContent-Type: image/x-teste\r\n\r\n".as_bytes().to_vec();
    body.extend(&content);
    body.extend(b"\r\n--lim--\r\n");
    let r = send(port, "POST", "/arquivos", &[("Content-Type", "multipart/form-data; boundary=lim")], &body);
    let total: u64 = content.iter().map(|b| u64::from(*b)).sum();
    assert_eq!((r.status, r.json()), (201, json!({ "nome": "foto.bin", "tipo": "image/x-teste", "tamanho": 1_300_000, "bytes": total, "gravado": 1_300_000, "legenda": "uma fotoça" })), "{}", r.text());
}

fn check_data(port: u16) {
    // O banco: a transação que falha desfaz a primeira gravação.
    let r = post(port, "/contas", json!({ "nome": "ana" }));
    assert_eq!(r.json(), json!({ "gravadas": 2 }), "{}", r.text());
    assert_eq!(post(port, "/contas", json!({ "nome": "bia", "falhar": true })).status, 400);
    let r = get(port, "/contas");
    assert_eq!(r.json(), json!([{ "id": 1, "nome": "ana", "saldo": 10 }, { "id": 2, "nome": "ana", "saldo": -10 }]), "{}", r.text());

    // A senha, a sessão, a renovação e o usuário que o auth_handler completa.
    assert_eq!(post(port, "/entrar", json!({ "senha": "errada" })).status, 401);
    let r = post(port, "/entrar", json!({ "senha": "s3nha ç" }));
    let session = r.json();
    let bearer = |token: &Value| format!("Bearer {}", token.as_str().unwrap_or_else(|| panic!("{}", r.text())));
    let token = bearer(&session["access_token"]);
    let me = |token: &str| send(port, "GET", "/eu", &[("Authorization", token)], b"");
    assert_eq!(me(&token).json(), json!({ "id": "7", "empresa": 3, "kind": "token" }), "{}", me(&token).text());
    assert_eq!(get(port, "/eu").status, 401);
    let key = |key: &str| send(port, "GET", "/eu", &[("X-API-Key", key)], b"");
    assert_eq!((key("robo").json()["id"].as_str(), key("fraco").status, key("outro").status), (Some("robo"), 403, 401));
    let renewed = post(port, "/renovar", json!({ "token": session["refresh_token"] }));
    assert_eq!(renewed.status, 200, "{}", renewed.text());
    let token = bearer(&renewed.json()["access_token"]);
    assert_eq!(send(port, "POST", "/sair", &[("Authorization", &token)], b"").status, 204);
    assert_eq!(me(&token).status, 401, "a sessão fechou");

    // O `ApiTable`, com a conferência no código, dentro da transação.
    let insert = |nome: &str, valor: i32| post(port, "/itens/changes", json!({ "changes": [{ "op": "insert", "ref": 1, "new": { "nome": nome, "valor": valor } }] }));
    let r = insert("caneta", 5);
    assert_eq!(r.status, 200, "{}", r.text());
    let r = get(port, "/itens");
    assert!(r.text().contains("conferido 2"), "{}", r.text());
    let r = insert("lapis", -5);
    assert!(r.text().contains("valor negativo"), "{} {}", r.status, r.text());

    // A tarefa agendada já rodou alguma vez.
    let until = Instant::now() + Duration::from_secs(10);
    while get(port, "/contas").header("x-marcas") == "0" {
        assert!(Instant::now() < until, "a tarefa não rodou");
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn check_live(port: u16) {
    // O WebSocket: entrar no grupo, a mensagem para todos, o erro que volta e o fim.
    let open = |sala: &str| {
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}/api/teste/conversa/{sala}")).map_err(Box::new)?;
        if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_mut() {
            s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        }
        Ok::<_, Box<tungstenite::Error>>(ws)
    };
    assert!(open("proibida").is_err());
    let (mut one, mut two) = (open("s1").unwrap(), open("s1").unwrap());
    for ws in [&mut one, &mut two] {
        assert_eq!(ws.read().unwrap().to_text().unwrap(), "bem-vindo a s1");
    }
    one.send(Message::text(r#"{"texto":"oi ç"}"#)).unwrap();
    for ws in [&mut one, &mut two] {
        let got: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(got, json!({ "event": "fala", "data": { "sala": "s1", "texto": "oi ç", "ligados": 2 } }));
    }
    one.send(Message::text("nada")).unwrap();
    let got = one.read().unwrap();
    assert!(got.to_text().unwrap().contains("formato"), "{got:?}");
    one.send(Message::binary(vec![1, 2, 3])).unwrap();
    assert_eq!(one.read().unwrap().into_data().as_ref(), [3, 2, 1]);
    two.close(None).unwrap();
    while two.read().is_ok() {}
    let got = one.read().unwrap();
    assert!(got.to_text().unwrap().contains("saiu de s1"), "{got:?}");

    // Os eventos (SSE): o que um componente (o Timer) avisa e o que outra rota avisa.
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(b"GET /api/teste/avisos HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut events = BufReader::new(s);
    wait_event(&mut events, "tique");
    let r = post(port, "/avisar", json!({ "texto": "chegou" }));
    assert_eq!(r.json(), json!({ "enviados": 1 }), "{}", r.text());
    wait_event(&mut events, "chegou");
}

fn build(project: &Project, tools: Option<&hostlang::Toolchain>, lang: Language) -> Vec<String> {
    let Some(tools) = tools else { return vec!["python".into(), "src/main.py".into()] };
    let mut lines = Vec::new();
    hostlang::build(project, tools, &project.dir().join(".aylis/build"), false, &Control::default(), &mut |e| lines.push(format!("{e:?}"))).unwrap_or_else(|e| panic!("{}: {e}\n{}", lang.name(), lines.join("\n")))
}

/// O programa no ar, pelo `aylis-host`.
fn run(project: &Project, base: &Path, port: u16, backend: &[String], log: &Path) -> Server {
    let mut host = Command::new(env!("CARGO_BIN_EXE_aylis-host"));
    host.current_dir(project.code_dir()).arg("--project").arg(&project.path).arg("--").args(backend);
    launch(host, base, port, log)
}

/// Inicia o programa e espera a porta abrir.
fn launch(mut program: Command, base: &Path, port: u16, log: &Path) -> Server {
    let child = program
        .env("TEST_DIR", base)
        .env("TEST_DB", format!("sqlite://{}", base.join("teste.db").display()))
        .env("TEST_SECRET", "um segredo de teste com mais de trinta e dois caracteres")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(log).unwrap())
        .spawn()
        .unwrap();
    let mut server = Server(child);
    let until = Instant::now() + Duration::from_secs(40);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        let ended = server.0.try_wait().unwrap();
        assert!(ended.is_none() && Instant::now() < until, "a API não ligou ({ended:?}): {}", std::fs::read_to_string(log).unwrap_or_default());
        std::thread::sleep(Duration::from_millis(50));
    }
    server
}

/// O custo de um pedido: um por vez e de 32 clientes ao mesmo tempo, cada um na sua conexão.
fn measure(port: u16) -> String {
    let client = move |n: usize| {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_nodelay(true).unwrap();
        let mut reader = BufReader::new(s.try_clone().unwrap());
        for _ in 0..n {
            s.write_all(b"GET /api/teste/soma/2?b=0.5&dia=2026-02-28 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let (mut line, mut size) = (String::new(), 0);
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    size = v.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
            }
            reader.read_exact(&mut vec![0; size]).unwrap();
        }
    };
    client(200);
    let began = Instant::now();
    client(2000);
    let one = began.elapsed().as_secs_f64() / 2000.0 * 1e6;
    let began = Instant::now();
    let all: Vec<_> = (0..32).map(|_| std::thread::spawn(move || client(1000))).collect();
    all.into_iter().for_each(|t| t.join().unwrap());
    format!("{one:.0} µs por pedido, um por vez; {:.0} pedidos por segundo com 32 clientes", 32_000.0 / began.elapsed().as_secs_f64())
}

/// `published`: confere o programa publicado (compila o Aylis inteiro, otimizado), e não o do F9.
fn try_language(lang: Language, published: bool) {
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
    let base = std::env::temp_dir().join(format!("aylis_apilang_{}{}_{}", lang.name().replace(['#', '+', ' '], "x"), if published { "_pub" } else { "" }, std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let project = project(&base, lang, port);
    let entry = project.form(&project.main_form).unwrap().clone();
    let (log, stubs) = (base.join("log.txt"), base.join("stubs.txt"));

    // Os esqueletos como a geração os escreve compilam e respondem 501.
    let server = run(&project, &base, port, &build(&project, tools.as_ref(), lang), &stubs);
    let r = get(port, "/recusa");
    assert_eq!(r.status, 501, "{}: {} {}", lang.name(), r.text(), std::fs::read_to_string(&stubs).unwrap_or_default());
    drop(server);

    // O código do teste. Gerar de novo não mexe no que já tem as funções.
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/api_languages");
    let files = [(aylis_project::apihosts::source(&project, &entry), false), (codegen::entry_source(&project, &entry), true)];
    for (file, events) in &files {
        let name = format!("{}.{}", if *events { "events" } else { "api" }, file.extension().unwrap().to_string_lossy());
        let text = with_mine(lang, &std::fs::read_to_string(file).unwrap(), *events, &std::fs::read_to_string(data.join(name)).unwrap());
        std::fs::write(file, &text).unwrap();
        codegen::generate(&project).unwrap();
        assert_eq!(std::fs::read_to_string(file).unwrap(), text, "{}", file.display());
    }
    let problems: Vec<_> = aylis_project::check::project(&project, None, false).into_iter().filter(|i| i.error).collect();
    assert!(problems.is_empty(), "{problems:?}");

    let server = if published {
        let options = publish::Options { out_dir: Some(base.join("dist")), unsigned: true, ..publish::Options::new(aylis_tools::Target::Desktop) };
        let mut lines = Vec::new();
        // Com o Aylis desta pasta, e não o do crates.io.
        let mut project = project.clone();
        project.sdk = "local".into();
        let out = publish::publish(&project, &options, &Control::default(), &mut |e| lines.push(format!("{e:?}"))).unwrap_or_else(|e| panic!("{}: {e}\n{}", lang.name(), lines.join("\n")));
        let mut program = Command::new(&out.main);
        // O projeto não está ao lado: o programa só tem o que leva dentro.
        program.current_dir(&base);
        launch(program, &base, port, &log)
    } else {
        run(&project, &base, port, &build(&project, tools.as_ref(), lang), &log)
    };
    let result = std::panic::catch_unwind(|| {
        check_requests(port);
        check_data(port);
        check_live(port);
        if published {
            eprintln!("{}: {}", lang.name(), measure(port));
        }
    });
    drop(server);
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    if let Err(e) = result {
        eprintln!("{}: o log do programa:\n{said}", lang.name());
        std::panic::resume_unwind(e);
    }
    assert!(said.contains("segredo interno"), "{}: o detalhe do erro vai para o log: {said}", lang.name());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn python_api() {
    try_language(Language::Python, false);
}

#[test]
fn typescript_api() {
    try_language(Language::TypeScript, false);
}

#[test]
fn csharp_api() {
    try_language(Language::CSharp, false);
}

#[test]
fn java_api() {
    try_language(Language::Java, false);
}

#[test]
fn go_api() {
    try_language(Language::Go, false);
}

#[test]
fn cpp_api() {
    try_language(Language::Cpp, false);
}

#[test]
fn pascal_api() {
    try_language(Language::Pascal, false);
}

/// O programa publicado: a API no executável e o código noutro processo, ao lado dele.
#[test]
#[ignore = "compila o Aylis otimizado"]
fn published_api() {
    // `AYLIS_TEST_LANGUAGES=all`: as sete.
    let all = std::env::var("AYLIS_TEST_LANGUAGES").is_ok_and(|v| v == "all");
    let others = [Language::TypeScript, Language::CSharp, Language::Java, Language::Cpp, Language::Pascal];
    [Language::Python, Language::Go].into_iter().chain(others.into_iter().filter(|_| all)).for_each(|l| try_language(l, true));
}
