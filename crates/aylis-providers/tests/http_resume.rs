//! O download que continua de onde parou, o tipo das falhas e os parâmetros do endereço, contra um
//! servidor de teste em 127.0.0.1 que corta a conexão no meio.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aylis_core::providers::{HttpCancel, HttpProxy, HttpRequest};
use aylis_core::{EventValue, PropValue, Ui};
use aylis_providers::net::{HttpClient, HttpErrorKind, HttpResult, download_blocking, http_blocking};
use serde_json::json;

/// O servidor: o arquivo de agora, o `ETag` dele e o que fazer.
#[derive(Clone, Default)]
struct Setup {
    file: Vec<u8>,
    etag: &'static str,
    /// Corta a conexão depois de tantos bytes do corpo.
    cut: Option<usize>,
    /// Não conhece o `Range`: manda tudo, com 200.
    ignores_range: bool,
    /// Não confere o `If-Range`: manda a parte de outra versão.
    ignores_if_range: bool,
    /// Uma parte que não é a pedida.
    wrong_part: bool,
    /// Espera entre os pedaços do corpo.
    slow: bool,
    status: Option<&'static str>,
}

/// O que cada pedido trouxe: o `Range` e o `If-Range`.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

struct Server {
    port: u16,
    setup: Arc<Mutex<Setup>>,
    seen: Seen,
}

impl Server {
    fn new(setup: Setup) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (setup, seen) = (Arc::new(Mutex::new(setup)), Seen::default());
        let (shared, log) = (setup.clone(), seen.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (setup, log) = (shared.lock().unwrap().clone(), log.clone());
                std::thread::spawn(move || answer(stream, &setup, &log));
            }
        });
        Server { port, setup, seen }
    }

    fn change(&self, f: impl FnOnce(&mut Setup)) {
        f(&mut self.setup.lock().unwrap());
    }

    fn get(&self, file: &Path) -> HttpRequest {
        HttpRequest::get(format!("http://127.0.0.1:{}/arquivo", self.port)).save_to(file)
    }

    fn last(&self) -> (String, String) {
        self.seen.lock().unwrap().last().cloned().unwrap()
    }
}

fn answer(mut s: TcpStream, setup: &Setup, log: &Seen) {
    let mut reader = BufReader::new(s.try_clone().unwrap());
    let (mut range, mut if_range) = (String::new(), String::new());
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) <= 2 {
            break;
        }
        if let Some((name, value)) = line.trim().split_once(": ") {
            match name.to_ascii_lowercase().as_str() {
                "range" => range = value.to_string(),
                "if-range" => if_range = value.to_string(),
                _ => {}
            }
        }
    }
    log.lock().unwrap().push((range.clone(), if_range.clone()));
    let tag = if setup.etag.is_empty() { String::new() } else { format!("ETag: {}\r\n", setup.etag) };
    if let Some(status) = setup.status {
        let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nerro");
        return;
    }
    let from: usize = range.strip_prefix("bytes=").and_then(|r| r.strip_suffix('-')).and_then(|r| r.parse().ok()).unwrap_or(0);
    let part = !range.is_empty() && !setup.ignores_range && (setup.ignores_if_range || if_range == setup.etag);
    let total = setup.file.len();
    let (head, body) = if part && from >= total {
        (format!("HTTP/1.1 416 X\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\n"), &[][..])
    } else if part {
        let body = &setup.file[from..];
        let says = if setup.wrong_part { from + 1 } else { from };
        (format!("HTTP/1.1 206 X\r\nContent-Range: bytes {says}-{}/{total}\r\nContent-Length: {}\r\n{tag}", total - 1, body.len()), body)
    } else {
        (format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n{tag}"), &setup.file[..])
    };
    let _ = write!(s, "{head}Connection: close\r\n\r\n");
    let body = &body[..setup.cut.unwrap_or(body.len()).min(body.len())];
    for piece in body.chunks(10_000) {
        if s.write_all(piece).is_err() {
            return;
        }
        if setup.slow {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    // Fecha com educação: o que já foi mandado chega, e o resto do corpo não vem.
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.read(&mut [0; 64]);
}

fn bytes(seed: u32, len: usize) -> Vec<u8> {
    (0..len as u32).map(|i| (i.wrapping_mul(2_654_435_761).wrapping_add(seed) >> 13) as u8).collect()
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("aylis-resume-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Dir(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("modelo.bin")
    }

    fn names(&self) -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }

    fn part(&self) -> u64 {
        std::fs::metadata(self.0.join("modelo.bin.part")).map_or(0, |m| m.len())
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_interrupted_download_goes_on_from_where_it_stopped() {
    let (dir, file) = (Dir::new("continua"), bytes(1, 300_000));
    let server = Server::new(Setup { file: file.clone(), etag: "\"v1\"", cut: Some(120_000), ..Default::default() });
    let e = download_blocking(server.get(&dir.file())).unwrap_err();
    assert_eq!((e.kind, e.is_temporary()), (HttpErrorKind::Network, true), "{e}");
    assert_eq!((dir.names(), dir.part()), (vec!["modelo.bin.part".to_string(), "modelo.bin.part.json".into()], 120_000));

    // Caiu de novo, mais adiante; um erro do servidor no meio não perde o que já veio.
    server.change(|s| s.cut = Some(80_000));
    assert!(download_blocking(server.get(&dir.file())).is_err());
    assert_eq!((server.last(), dir.part()), (("bytes=120000-".into(), "\"v1\"".into()), 200_000));
    server.change(|s| s.status = Some("503 X"));
    let r = download_blocking(server.get(&dir.file())).unwrap();
    assert_eq!((r.status, r.body.as_slice(), r.file, dir.part()), (503, &b"erro"[..], None, 200_000));

    server.change(|s| (s.status, s.cut) = (None, None));
    let progress = Arc::new(Mutex::new(Vec::new()));
    let log = progress.clone();
    let r = download_blocking(server.get(&dir.file()).progress(move |done, total| log.lock().unwrap().push((done, total)))).unwrap();
    assert_eq!((r.status, r.file.as_deref(), server.last().0.as_str()), (206, Some(&*dir.file()), "bytes=200000-"));
    assert!(std::fs::read(dir.file()).unwrap() == file);
    assert_eq!(dir.names(), ["modelo.bin"], "nada sobrou ao lado");
    let progress = progress.lock().unwrap();
    assert!(progress[0].0 > 200_000 && progress.iter().all(|(_, total)| *total == 300_000), "{progress:?}");
    assert_eq!(progress.last(), Some(&(300_000, 300_000)));

    // Sem pedir para continuar, nada fica.
    server.change(|s| s.cut = Some(1000));
    let other = Dir::new("sem");
    assert!(http_blocking(server.get(&other.file())).is_err());
    assert!(other.names().is_empty(), "{:?}", other.names());
}

/// Nenhum servidor consegue juntar dois pedaços de arquivos diferentes.
#[test]
fn a_piece_of_another_version_is_thrown_away() {
    let (old, new) = (bytes(1, 200_000), bytes(2, 250_000));
    let start = |name: &str| {
        let dir = Dir::new(name);
        let server = Server::new(Setup { file: old.clone(), etag: "\"v1\"", cut: Some(90_000), ..Default::default() });
        assert!(download_blocking(server.get(&dir.file())).is_err());
        assert_eq!(dir.part(), 90_000);
        server.change(|s| s.cut = None);
        (dir, server)
    };
    let done = |dir: &Dir, server: &Server, file: &[u8], what: &str| {
        let r = download_blocking(server.get(&dir.file())).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(r.ok() && std::fs::read(dir.file()).unwrap() == file, "{what}");
        assert_eq!(dir.names(), ["modelo.bin"], "{what}");
    };

    let (dir, server) = start("ignora");
    server.change(|s| s.ignores_range = true);
    done(&dir, &server, &old, "o servidor ignorou o Range");

    let (dir, server) = start("mudou");
    server.change(|s| (s.file, s.etag) = (new.clone(), "\"v2\""));
    done(&dir, &server, &new, "o arquivo mudou");

    let (dir, server) = start("mentiu");
    server.change(|s| (s.file, s.etag, s.ignores_if_range) = (new.clone(), "\"v2\"", true));
    done(&dir, &server, &new, "a parte é de outra versão");
    assert_eq!(server.last().0, "", "pediu do começo");

    let (dir, server) = start("errada");
    server.change(|s| s.wrong_part = true);
    done(&dir, &server, &old, "a parte não é a pedida");

    let (dir, server) = start("menor");
    server.change(|s| (s.file, s.ignores_if_range) = (new[..50_000].to_vec(), true));
    done(&dir, &server, &new[..50_000], "o arquivo ficou menor (416)");

    // Já inteiro, só faltou renomear: um byte confirma.
    let (dir, server) = start("inteiro");
    std::fs::write(dir.0.join("modelo.bin.part"), &old).unwrap();
    done(&dir, &server, &old, "já estava inteiro");
    assert_eq!(server.last().0, "bytes=199999-");

    // Outro endereço, uma nota estragada, sem ETag: do começo.
    let (dir, server) = start("nota");
    std::fs::write(dir.0.join("modelo.bin.part.json"), "lixo").unwrap();
    done(&dir, &server, &old, "a nota estragada");
    assert_eq!(server.last().0, "");
    let dir = Dir::new("sem-etag");
    let server = Server::new(Setup { file: old.clone(), cut: Some(90_000), ..Default::default() });
    assert!(download_blocking(server.get(&dir.file())).is_err());
    assert!(dir.names().is_empty(), "sem como conferir a versão, não guarda: {:?}", dir.names());
}

#[test]
fn a_cancelled_download_goes_on_and_the_limit_counts_the_whole_file() {
    let (dir, file) = (Dir::new("cancela"), bytes(3, 400_000));
    let server = Server::new(Setup { file: file.clone(), etag: "\"v1\"", slow: true, ..Default::default() });
    let cancel = HttpCancel::new();
    let mut request = server.get(&dir.file());
    request.cancel = Some(cancel.clone());
    let worker = std::thread::spawn(move || download_blocking(request));
    std::thread::sleep(Duration::from_millis(400));
    cancel.cancel();
    assert_eq!(worker.join().unwrap().unwrap_err().kind, HttpErrorKind::Cancelled);
    // Em seguida, sem esperar: o pedido cancelado ainda pode estar soltando o arquivo.
    server.change(|s| s.slow = false);
    download_blocking(server.get(&dir.file())).unwrap();
    assert_ne!(server.last().0, "", "continuou");
    assert!(std::fs::read(dir.file()).unwrap() == file);

    let dir = Dir::new("limite");
    let e = download_blocking(server.get(&dir.file()).max_response_bytes(399_999)).unwrap_err();
    assert_eq!((e.kind, dir.names().len()), (HttpErrorKind::TooLarge, 0), "{e}");
    assert_eq!(download_blocking(HttpRequest::get("https://a.com/x")).unwrap_err().kind, HttpErrorKind::Invalid, "sem o arquivo");
}

#[test]
fn each_failure_has_its_kind() {
    let kind = |mut r: HttpRequest| {
        r.proxy = HttpProxy::None;
        let e = http_blocking(r).unwrap_err();
        assert!(!e.message.is_empty());
        e.kind
    };
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert_eq!(kind(HttpRequest::get(format!("http://127.0.0.1:{free}/"))), HttpErrorKind::Network, "ninguém ouve");
    assert_eq!(kind(HttpRequest::get("https://nao-existe.invalid/")), HttpErrorKind::Network, "o nome não existe");
    // Aceita e não responde.
    let mute = TcpListener::bind("127.0.0.1:0").unwrap();
    assert_eq!(kind(HttpRequest::get(format!("http://127.0.0.1:{}/", mute.local_addr().unwrap().port())).timeout_ms(200)), HttpErrorKind::Timeout);
    assert_eq!(kind(HttpRequest::get("http://exemplo.com/")), HttpErrorKind::Invalid, "sem TLS");
    assert_eq!(kind(HttpRequest::get("https://a.com/").header("X", "a\r\nb")), HttpErrorKind::Invalid);
    let server = Server::new(Setup { file: bytes(1, 5000), ..Default::default() });
    let url = format!("http://127.0.0.1:{}/", server.port);
    assert_eq!(kind(HttpRequest::get(&url).max_response_bytes(100)), HttpErrorKind::TooLarge);
    // Uma pasta no lugar do arquivo.
    let dir = Dir::new("pasta");
    std::fs::create_dir_all(dir.file().join("x")).unwrap();
    assert_eq!(kind(HttpRequest::get(&url).save_to(dir.file())), HttpErrorKind::File);
    // Um servidor sem TLS no lugar de um com.
    let plain = Server::new(Setup::default());
    assert_eq!(kind(HttpRequest::get(format!("https://127.0.0.1:{}/", plain.port))), HttpErrorKind::Tls);
}

#[test]
fn the_component_resumes_builds_the_address_and_tells_the_kind() {
    let (dir, file) = (Dir::new("componente"), bytes(5, 200_000));
    let server = Server::new(Setup { file: file.clone(), etag: "\"v1\"", cut: Some(50_000), ..Default::default() });
    let mut ui = Ui::new();
    aylis_providers::register(&mut ui);
    let layout = json!({ "aylis": 1, "root": { "class": "HttpClient", "name": "http", "resume_downloads": true, "base_url": format!("http://127.0.0.1:{}", server.port) } });
    aylis_json::load_value(&mut ui, &layout, None).unwrap();
    let id = ui.find("http").unwrap();
    let results: std::rc::Rc<std::cell::RefCell<Vec<HttpResult>>> = Default::default();
    for event in ["on_response", "on_error"] {
        let log = results.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push(HttpResult::from_args(args).unwrap()));
    }
    let text = |t: &str| PropValue::String(t.into());
    let run = |ui: &mut Ui, method: &str, args: &[PropValue]| {
        ui.invoke(id, method, args).unwrap();
        for _ in 0..2000 {
            ui.process_posted();
            if let Some(r) = results.borrow_mut().pop() {
                return r;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("sem resposta");
    };
    let path = text(&dir.file().to_string_lossy());
    let r = run(&mut ui, "download", &[text("/arquivo"), path.clone()]);
    assert_eq!((r.error_kind, r.status, dir.part()), (HttpErrorKind::Network, 0, 50_000), "{}", r.error);
    server.change(|s| s.cut = None);
    let r = run(&mut ui, "download", &[text("/arquivo"), path]);
    assert_eq!((r.error_kind, r.status), (HttpErrorKind::None, 206), "{}", r.error);
    assert!(std::fs::read(dir.file()).unwrap() == file);
    server.change(|s| s.status = Some("404 X"));
    let r = run(&mut ui, "get", &[text("/x")]);
    assert_eq!((r.error_kind, r.status, r.error.as_str()), (HttpErrorKind::Status, 404, ""));

    let mut ask = |method: &str, args: &[&str]| ui.invoke(id, method, &args.iter().map(|a| text(a)).collect::<Vec<_>>());
    assert_eq!(ask("build_url", &["/busca", r#"{"pagina": 2, "q": "café & pão"}"#]), Ok(text("/busca?pagina=2&q=caf%C3%A9%20%26%20p%C3%A3o")));
    assert_eq!(ask("percent_encode", &["a/b ç"]), Ok(text("a%2Fb%20%C3%A7")));
    assert!(ask("build_url", &["/busca", "q=1"]).is_err());
    assert_eq!(ui.get::<HttpClient>(id).unwrap().resolve("x"), format!("http://127.0.0.1:{}/x", server.port), "fora do navegador, nada muda");
}
