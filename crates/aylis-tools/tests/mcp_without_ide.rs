//! O `aylis-tool mcp` sem nenhuma IDE: cria um projeto, muda forms, código e configuração direto no
//! disco e recusa só o que é da janela. Conversa com o programa de verdade, pelo stdin e pelo stdout,
//! numa pasta de dados própria (as IDEs abertas nesta máquina não entram).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Bridge {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Bridge {
    fn start(data: &Path) -> Bridge {
        let mut child = Command::new(env!("CARGO_BIN_EXE_aylis-tool"))
            .arg("mcp")
            .env("LOCALAPPDATA", data)
            .env("AYLIS_TRUSTED_FILE", data.join("trusted.json"))
            .env("AYLIS_TRUST_WINDOW", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Bridge { child, input, output, id: 0 }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        writeln!(self.input.as_mut().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params })).unwrap();
        loop {
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0, "a ponte fechou");
            let reply: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("não é JSON ({e}): {line}"));
            if reply["id"] == self.id {
                return reply["result"].clone();
            }
        }
    }

    fn raw(&mut self, name: &str, args: Value) -> Value {
        self.request("tools/call", json!({ "name": name, "arguments": args }))
    }

    /// Uma ferramenta que tem de dar certo: o JSON da resposta (ou o texto).
    fn ok(&mut self, name: &str, args: Value) -> Value {
        let r = self.raw(name, args);
        let text = r["content"][0]["text"].as_str().unwrap_or_default().to_string();
        assert_ne!(r["isError"], true, "{name}: {text}");
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    }

    /// Uma que tem de ser recusada: o texto.
    fn refused(&mut self, name: &str, args: Value) -> String {
        let r = self.raw(name, args);
        assert_eq!(r["isError"], true, "{name} devia ser recusada: {r}");
        r["content"][0]["text"].as_str().unwrap_or_default().to_string()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.child.wait();
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    dir
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Um projeto novo aberto na ponte: a pasta de tudo, a ponte e a pasta do projeto.
fn with_project(name: &str) -> (PathBuf, Bridge, PathBuf) {
    let base = temp(name);
    let mut b = Bridge::start(&base.join("data"));
    b.request("initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "teste" } }));
    let made = b.ok("new_project", json!({ "dir": base.join("p").to_str().unwrap(), "name": "Loja" }));
    assert_eq!(made["ide"], false, "{made}");
    let dir = PathBuf::from(made["path"].as_str().unwrap()).parent().unwrap().to_path_buf();
    (base, b, dir)
}

#[test]
fn forms_are_edited_and_written_without_the_ide() {
    let (base, mut b, dir) = with_project("forms");
    let info = b.ok("project_info", json!({}));
    assert_eq!(info["open"]["form"], "frmPrincipal", "{info}");
    let main = PathBuf::from(info["open"]["file"].as_str().unwrap());

    b.ok("add_component", json!({ "class": "Button", "name": "btnSalvar" }));
    b.ok("set_property", json!({ "component": "btnSalvar", "property": "text", "value": "Salvar" }));
    assert!(std::fs::read_to_string(&main).unwrap().contains("btnSalvar"), "gravado na hora");
    b.ok("undo", json!({}));
    assert_eq!(b.ok("get_component", json!({ "component": "btnSalvar" }))["text"] == "Salvar", false);
    b.ok("redo", json!({}));
    assert!(std::fs::read_to_string(&main).unwrap().contains("\"Salvar\""));

    // O que outro programa mudou no arquivo é relido.
    let text = std::fs::read_to_string(&main).unwrap().replace("\"Salvar\"", "\"Gravar tudo\"");
    std::fs::write(&main, text).unwrap();
    assert_eq!(b.ok("get_component", json!({ "component": "btnSalvar" }))["text"], "Gravar tudo");

    // Um frame num form novo, numa subpasta.
    b.ok("new_form", json!({ "name": "frmClientes", "folder": "cadastros" }));
    assert!(dir.join("forms/cadastros/clientes.json").is_file());
    let frame = b.ok("new_frame", json!({ "name": "fraCartao", "host": "frmClientes", "frame_name": "fraTopo", "align": "top" }));
    assert_eq!(frame["frame"], "fraTopo", "{frame}");
    assert_eq!(read(&dir.join("forms/fracartao.json"))["root"]["fill"], "transparent");
    assert!(std::fs::read_to_string(dir.join("forms/cadastros/clientes.json")).unwrap().contains("fraTopo"));

    // Renomear o form do frame troca a referência do outro form.
    b.ok("open_form", json!({ "name": "fraCartao" }));
    let renamed = b.ok("set_property", json!({ "property": "name", "value": "fraResumo" }));
    assert_eq!(renamed["other_forms"], 1, "{renamed}");
    let host = std::fs::read_to_string(dir.join("forms/cadastros/clientes.json")).unwrap();
    assert!(host.contains("fraResumo") && !host.contains("fraCartao"), "{host}");
    assert!(b.ok("project_info", json!({})).to_string().contains("fraResumo"));

    // As imagens saem sem janela.
    for args in [json!({}), json!({ "form": "frmClientes" })] {
        let picture = b.raw("screenshot", args);
        assert!(picture["content"].as_array().unwrap().iter().any(|c| c["type"] == "image"), "{}", picture["content"][0]);
    }
    b.ok("set_main_form", json!({ "name": "frmClientes" }));
    b.ok("move_form", json!({ "name": "frmClientes", "file": "forms/clientes.json" }));
    assert!(dir.join("forms/clientes.json").is_file());
    drop(b);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn the_code_and_the_project_change_without_the_ide() {
    let (base, mut b, dir) = with_project("code");
    b.ok("generate_code", json!({}));
    let code = b.ok("read_code", json!({ "form": "frmPrincipal" }));
    let file = code["file"].as_str().unwrap().to_string();
    let first = std::fs::read_to_string(&file).unwrap().lines().next().unwrap().to_string();
    b.ok("edit_code", json!({ "file": file, "old": first, "new": format!("// Um comentário.\n{first}") }));
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("// Um comentário."));
    // O código gerado e os forms não se editam como texto.
    b.refused("edit_code", json!({ "file": dir.join("forms/principal.json").to_str().unwrap(), "old": "aylis", "new": "x" }));

    b.ok("set_theme", json!({ "section": "colors", "key": "primary", "value": "#123456" }));
    assert_eq!(b.ok("get_theme", json!({ "section": "colors", "key": "primary" }))["value"], "#123456");
    b.ok("set_project_setting", json!({ "key": "publish.version", "value": "2.0.0" }));
    assert_eq!(b.ok("project_settings", json!({}))["publish"]["version"], "2.0.0");
    b.ok("set_translations", json!({ "language": "en-US", "texts": { "Salvar": "Save" } }));
    for (tool, args) in [
        ("check", json!({})),
        ("sources", json!({})),
        ("status", json!({})),
        ("targets", json!({})),
        ("set_target", json!({ "target": "web" })),
        ("output", json!({})),
        ("coverage", json!({})),
        ("save", json!({ "all": true })),
        ("list_classes", json!({})),
        ("class_info", json!({ "class": "Button" })),
        ("search_icons", json!({ "query": "save" })),
        ("component_docs", json!({ "class": "Panel" })),
        ("translations", json!({})),
        ("ide_list", json!({})),
        ("session_title", json!({ "title": "Loja" })),
    ] {
        b.ok(tool, args);
    }
    b.refused("app_command", json!({ "command": { "cmd": "tree" } }));
    b.refused("build_wait", json!({}));

    // Só a janela fica de fora, e a recusa diz como abri-la.
    for (tool, args) in [("menu", json!({ "path": "Arquivo/Salvar" })), ("dialog_state", json!({})), ("editor_state", json!({})), ("debug_state", json!({}))] {
        assert!(b.refused(tool, args).contains("ide: true"), "{tool}");
    }
    let renamed = b.ok("rename_project", json!({ "name": "Mercado" }));
    let path = renamed["path"].as_str().unwrap().to_string();
    assert!(Path::new(&path).is_file());
    b.ok("project_info", json!({ "project": path }));
    b.ok("close_project", json!({}));
    b.refused("get_layout", json!({}));
    // Pelo caminho, volta a abrir sozinho (a ponte pode ter reiniciado).
    b.ok("get_layout", json!({ "project": path }));
    drop(b);
    let _ = std::fs::remove_dir_all(base);
}

/// Com o projeto numa IDE de MCP desligado, a ponte não mexe nos arquivos; um projeto que o usuário não
/// confiou não compila.
#[test]
fn an_open_ide_and_an_untrusted_project_are_respected() {
    let (base, mut b, dir) = with_project("ide");
    let path = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "aylisproj")).unwrap();
    let instances = base.join("data/aylis/instances");
    let instances = if cfg!(windows) { instances } else { return };
    std::fs::create_dir_all(&instances).unwrap();
    let pid = std::process::id();
    let entry = instances.join(format!("{pid}.json"));
    // O canal de controle dela, que diz se ela ainda está aberta.
    let control = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    std::fs::write(&entry, json!({ "pid": pid, "project": path, "mcp_port": null, "control_port": control.local_addr().unwrap().port(), "secret": "s", "focused_at": 0.0, "sessions": [], "headless": false }).to_string()).unwrap();
    let main = dir.join("forms/principal.json");
    let before = std::fs::read_to_string(&main).unwrap();
    let text = b.refused("add_component", json!({ "class": "Button", "project": path }));
    assert!(text.contains("desligado"), "{text}");
    assert_eq!(std::fs::read_to_string(&main).unwrap(), before);
    std::fs::remove_file(&entry).unwrap();
    b.ok("add_component", json!({ "class": "Button", "project": path }));

    let copy = base.join("copia");
    std::fs::create_dir_all(copy.join("forms")).unwrap();
    std::fs::copy(&path, copy.join("Fora.aylisproj")).unwrap();
    std::fs::copy(&main, copy.join("forms/principal.json")).unwrap();
    let outside = copy.join("Fora.aylisproj");
    let opened = b.ok("open_project", json!({ "path": outside }));
    assert!(opened["restricted"].is_string(), "{opened}");
    b.refused("get_layout", json!({}));
    for tool in ["build", "run", "test", "publish"] {
        assert!(b.refused(tool, json!({ "project": outside })).contains("modo restrito"), "{tool}");
    }
    drop(b);
    let _ = std::fs::remove_dir_all(base);
}
