//! Os testes do navegador (`wasm-bindgen-test` com `run_in_browser`, como os do `aylis-web`) sem
//! `msedgedriver` nem `chromedriver` (decidido em 08/12): o driver teria de casar com a versão do
//! navegador e ser baixado de novo a cada atualização dele, fora da regra dos pacotes.
//!
//! No lugar dele:
//! 1. o `wasm-bindgen-test-runner` roda em modo servidor (`NO_HEADLESS`), numa porta livre de
//!    `127.0.0.1` (`WASM_BINDGEN_TEST_ADDRESS`), e serve a página que roda os testes;
//! 2. o Edge ou o Chrome instalado abre sem janela (`--headless=new`), com um perfil
//!    temporário e o protocolo de depuração (CDP) numa porta escolhida por ele, só em
//!    `127.0.0.1` (o padrão do `--remote-debugging-port`);
//! 3. pelo CDP (o WebSocket do `tungstenite`, que o crate já usa), uma aba vai para a página e
//!    o texto do `<pre id="output">` é lido até aparecer a linha `test result:` do libtest.
//!
//! O CDP não muda de uma versão do navegador para outra nas três chamadas usadas
//! (`Target.createTarget`, `Target.attachToTarget` e `Runtime.evaluate`), então a atualização do
//! navegador não quebra nada. O `aylis-tool test-all` roda assim os alvos de `tests/` do
//! `aylis-web`; sem navegador, sem o runner ou sem o alvo `wasm32`, pula com aviso. O
//! `aylis-tool browser-test` faz o mesmo para um `.wasm` e serve de runner do cargo:
//!
//! ```text
//! $env:CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER = "aylis-tool browser-test"
//! cargo test -p aylis-web --target wasm32-unknown-unknown
//! ```

use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// O programa do `wasm-bindgen` que serve os testes.
pub const RUNNER: &str = "wasm-bindgen-test-runner";

/// O alvo do Rust dos testes do navegador.
pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// Sem nenhuma linha nova na página por este tempo, os testes pararam (o wasm não carregou, um
/// teste travou): não espera o prazo inteiro do alvo.
const IDLE: Duration = Duration::from_secs(180);

/// O texto da página que o runner preenche (o `Browser` do `wasm-bindgen-test` escreve nele).
const OUTPUT_JS: &str = "(() => { const o = document.getElementById('output'); return o ? o.textContent : ''; })()";

/// O `wasm-bindgen-test-runner`: no `PATH` ou na pasta de binários do cargo (`cargo install
/// wasm-bindgen-cli` grava lá).
pub fn runner() -> Option<PathBuf> {
    crate::find_in_path(RUNNER).or_else(|| {
        let home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| {
            let user = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
            Some(PathBuf::from(user).join(".cargo"))
        })?;
        Some(home.join("bin").join(crate::env::exe(RUNNER))).filter(|p| p.is_file())
    })
}

/// A versão do runner (`wasm-bindgen-test-runner 0.2.129` → `0.2.129`).
pub fn runner_version(runner: &Path) -> Option<String> {
    let out = crate::env::output_within(crate::process::quiet(Command::new(runner).arg("--version")), crate::env::PROCESS_LIMIT).ok()?;
    String::from_utf8_lossy(&out.stdout).split_whitespace().last().map(str::to_string)
}

/// A versão do `wasm-bindgen` no `Cargo.lock` do workspace: o runner tem de ser a mesma.
pub fn locked_bindgen_version(lock: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "name = \"wasm-bindgen\"" {
            return lines.next()?.trim().strip_prefix("version = \"")?.strip_suffix('"').map(str::to_string);
        }
    }
    None
}

/// O Edge ou o Chrome instalado (`AYLIS_BROWSER` escolhe outro, um Chromium qualquer).
pub fn browser() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("AYLIS_BROWSER").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(chosen);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for (var, rel) in [
            ("ProgramFiles(x86)", r"Microsoft\Edge\Application\msedge.exe"),
            ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
            ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
            ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
            ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
        ] {
            if let Some(dir) = std::env::var_os(var) {
                candidates.push(PathBuf::from(dir).join(rel));
            }
        }
    } else if cfg!(target_os = "macos") {
        candidates.push("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge".into());
        candidates.push("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into());
        candidates.push("/Applications/Chromium.app/Contents/MacOS/Chromium".into());
    }
    candidates.into_iter().find(|p| p.is_file()).or_else(|| {
        ["microsoft-edge", "microsoft-edge-stable", "google-chrome", "google-chrome-stable", "chromium", "chromium-browser"].into_iter().find_map(crate::find_in_path)
    })
}

/// O alvo `wasm32-unknown-unknown` está instalado no Rust que compila em `root`.
pub fn wasm_target_installed(root: &Path) -> bool {
    let out = crate::env::output_within(crate::process::quiet(Command::new("rustc").args(["--print", "sysroot"]).current_dir(root)), crate::env::PROCESS_LIMIT);
    let Ok(out) = out else { return false };
    let sysroot = String::from_utf8_lossy(&out.stdout).trim().to_string();
    !sysroot.is_empty() && Path::new(&sysroot).join("lib").join("rustlib").join(WASM_TARGET).is_dir()
}

/// O runner e o navegador, quando a máquina tem tudo para rodar os testes do navegador; senão,
/// o que falta, dito como aviso (o `test-all` pula e mostra).
pub fn ready(root: &Path) -> Result<(PathBuf, PathBuf), String> {
    if !wasm_target_installed(root) {
        return Err(format!("falta o alvo {WASM_TARGET} do Rust (rustup target add {WASM_TARGET})"));
    }
    let runner = runner().ok_or_else(|| format!("falta o {RUNNER} (cargo install wasm-bindgen-cli, na versão do wasm-bindgen do Cargo.lock)"))?;
    let locked = std::fs::read_to_string(root.join("Cargo.lock")).ok().and_then(|t| locked_bindgen_version(&t));
    if let (Some(locked), Some(found)) = (locked, runner_version(&runner)) {
        if locked != found {
            return Err(format!("o {RUNNER} é o {found}, e o Cargo.lock usa o wasm-bindgen {locked} (cargo install wasm-bindgen-cli --version {locked})"));
        }
    }
    let browser = browser().ok_or("nenhum Edge ou Chrome instalado (AYLIS_BROWSER aponta outro)")?;
    Ok((runner, browser))
}

/// Um processo que é encerrado (com os que ele abriu) quando sai de cena.
struct Owned(Child);

impl Drop for Owned {
    fn drop(&mut self) {
        crate::test_all::kill_tree(&mut self.0);
    }
}

/// Uma porta livre em `127.0.0.1`.
fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| format!("porta livre: {e}"))?;
    listener.local_addr().map(|a| a.port()).map_err(|e| format!("porta livre: {e}"))
}

/// Lê a saída de um processo numa thread, juntando num texto.
fn collect(pipe: Option<impl Read + Send + 'static>, into: Arc<Mutex<String>>) {
    let Some(mut pipe) = pipe else { return };
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            if let Ok(mut text) = into.lock() {
                text.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        }
    });
}

/// O endereço que o runner anuncia (`Interactive browsers tests are now available at
/// http://127.0.0.1:8000`).
pub fn announced_url(output: &str) -> Option<String> {
    let at = output.find("http://")?;
    Some(output[at..].split_whitespace().next()?.to_string())
}

/// A porta e o caminho do CDP que o navegador grava no perfil (`DevToolsActivePort`: a porta
/// na primeira linha e o caminho do WebSocket na segunda).
pub fn devtools_endpoint(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();
    path.starts_with('/').then(|| format!("ws://127.0.0.1:{port}{path}"))
}

/// Uma conexão com o navegador pelo CDP.
struct Cdp {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    next: u64,
}

impl Cdp {
    fn connect(url: &str) -> Result<Cdp, String> {
        let (socket, _) = tungstenite::connect(url).map_err(|e| format!("CDP {url}: {e}"))?;
        if let MaybeTlsStream::Plain(s) = socket.get_ref() {
            s.set_read_timeout(Some(Duration::from_millis(200))).map_err(|e| e.to_string())?;
        }
        Ok(Cdp { socket, next: 0 })
    }

    /// Manda um comando (numa sessão de aba, com `session`) e espera a resposta dele; os
    /// eventos no meio são ignorados.
    fn call(&mut self, method: &str, params: Value, session: Option<&str>, timeout: Duration) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        self.socket.send(Message::text(message.to_string())).map_err(|e| format!("CDP {method}: {e}"))?;
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            match self.socket.read() {
                Ok(Message::Text(text)) => {
                    let Ok(reply) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                    if reply["id"].as_u64() != Some(id) {
                        continue;
                    }
                    if let Some(error) = reply.get("error") {
                        return Err(format!("CDP {method}: {}", error["message"].as_str().unwrap_or("erro")));
                    }
                    return Ok(reply["result"].clone());
                }
                Ok(Message::Close(_)) => return Err("o navegador fechou a conexão do CDP".into()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => return Err(format!("CDP {method}: {e}")),
            }
        }
        Err(format!("o navegador não respondeu ao {method}"))
    }
}

/// Como terminou uma rodada no navegador.
#[derive(Debug, PartialEq)]
pub enum Finished {
    /// A página chegou à linha `test result:`: o texto dela, para o `test_all::parse_output`.
    Done(String),
    /// Passou do prazo (ou a página parou de andar): o que ela tinha.
    TimedOut(String),
}

/// Roda os testes de um `.wasm` (compilado para `wasm32-unknown-unknown`) no navegador, até o
/// prazo `limit`. `args` vai para o runner depois do arquivo (o filtro do libtest, por exemplo).
pub fn run(runner: &Path, browser: &Path, wasm: &Path, args: &[String], limit: Duration) -> Result<Finished, String> {
    let started = Instant::now();
    let deadline = started + limit;
    // 1. O runner servindo a página.
    let port = free_port()?;
    let address = format!("127.0.0.1:{port}");
    let server_output = Arc::new(Mutex::new(String::new()));
    let mut command = Command::new(runner);
    crate::process::quiet(&mut command)
        .arg(wasm)
        .args(args)
        .env("NO_HEADLESS", "1")
        .env("WASM_BINDGEN_TEST_ADDRESS", &address)
        .env_remove("WASM_BINDGEN_TEST_ONLY_NODE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut server = Owned(command.spawn().map_err(|e| format!("{}: {e}", runner.display()))?);
    crate::process::kill_with_parent(&server.0);
    collect(server.0.stdout.take(), server_output.clone());
    collect(server.0.stderr.take(), server_output.clone());
    let socket: SocketAddr = address.parse().map_err(|e| format!("{address}: {e}"))?;
    let server_text = || server_output.lock().map(|t| t.clone()).unwrap_or_default();
    // O runner prepara o JavaScript antes de abrir a porta (alguns segundos num `.wasm` grande).
    let serving = started + Duration::from_secs(120).min(limit);
    loop {
        if TcpStream::connect_timeout(&socket, Duration::from_millis(300)).is_ok() {
            break;
        }
        if let Ok(Some(status)) = server.0.try_wait() {
            return Err(format!("o {RUNNER} terminou ({status}) sem servir a página:\n{}", server_text()));
        }
        if Instant::now() >= serving {
            return Err(format!("o {RUNNER} não abriu {address}:\n{}", server_text()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let url = announced_url(&server_text()).unwrap_or_else(|| format!("http://{address}"));

    // 2. O navegador sem janela, com um perfil só desta rodada (outro perfil não se mistura com o
    // navegador aberto do usuário).
    let profile = std::env::temp_dir().join(format!("aylis-browser-{}-{port}", std::process::id()));
    let _ = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).map_err(|e| format!("{}: {e}", profile.display()))?;
    let result = (|| -> Result<Finished, String> {
        let mut command = Command::new(browser);
        crate::process::quiet(&mut command)
            .arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--headless=new",
                "--remote-debugging-port=0",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-extensions",
                "--disable-background-networking",
                "--disable-sync",
                "--mute-audio",
                "about:blank",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut chrome = Owned(command.spawn().map_err(|e| format!("{}: {e}", browser.display()))?);
        crate::process::kill_with_parent(&chrome.0);
        let active = profile.join("DevToolsActivePort");
        let opening = Instant::now() + Duration::from_secs(60);
        let endpoint = loop {
            if let Some(endpoint) = std::fs::read_to_string(&active).ok().as_deref().and_then(devtools_endpoint) {
                break endpoint;
            }
            if let Ok(Some(status)) = chrome.0.try_wait() {
                return Err(format!("{} terminou ({status}) sem abrir o CDP", browser.display()));
            }
            if Instant::now() >= opening {
                return Err(format!("{} não abriu o CDP em 60 s", browser.display()));
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let mut cdp = Cdp::connect(&endpoint)?;
        let step = Duration::from_secs(30);
        let target = cdp.call("Target.createTarget", json!({ "url": url }), None, step)?;
        let target = target["targetId"].as_str().ok_or("o navegador não criou a aba")?.to_string();
        let session = cdp.call("Target.attachToTarget", json!({ "targetId": target, "flatten": true }), None, step)?;
        let session = session["sessionId"].as_str().ok_or("o navegador não deu a sessão da aba")?.to_string();

        // 3. O texto da página até a linha de resultado.
        let mut last = String::new();
        let mut changed = Instant::now();
        let finished = loop {
            // Uma avaliação no meio da navegação falha ("contexto destruído"): tenta de novo.
            if let Ok(reply) = cdp.call("Runtime.evaluate", json!({ "expression": OUTPUT_JS, "returnByValue": true }), Some(&session), step) {
                let text = reply["result"]["value"].as_str().unwrap_or_default().to_string();
                if text.contains("test result: ") {
                    break Finished::Done(text);
                }
                if text != last {
                    last = text;
                    changed = Instant::now();
                }
            }
            if Instant::now() >= deadline || changed.elapsed() >= IDLE {
                break Finished::TimedOut(format!("{last}\n{}", server_text()));
            }
            std::thread::sleep(Duration::from_millis(300));
        };
        let _ = cdp.call("Browser.close", json!({}), None, Duration::from_secs(5));
        // Fechou pelo CDP; se não, o `Drop` encerra.
        let closing = Instant::now() + Duration::from_secs(5);
        while Instant::now() < closing && matches!(chrome.0.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(100));
        }
        drop(chrome);
        Ok(finished)
    })();
    drop(server);
    // O perfil, depois que o navegador soltou os arquivos.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&profile).is_ok() || !profile.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_devtools_port_file_gives_the_websocket() {
        assert_eq!(devtools_endpoint("53211\n/devtools/browser/0b1c-2d\n").as_deref(), Some("ws://127.0.0.1:53211/devtools/browser/0b1c-2d"));
        assert_eq!(devtools_endpoint("53211\r\n/devtools/browser/x\r\n").as_deref(), Some("ws://127.0.0.1:53211/devtools/browser/x"));
        assert_eq!(devtools_endpoint("53211\n"), None, "o arquivo ainda pela metade");
        assert_eq!(devtools_endpoint(""), None);
    }

    #[test]
    fn the_runner_address_and_the_locked_version_are_read() {
        let out = "Interactive browsers tests are now available at http://127.0.0.1:51234\n\nNote that interactive mode is enabled";
        assert_eq!(announced_url(out).as_deref(), Some("http://127.0.0.1:51234"));
        assert_eq!(announced_url("nada"), None);
        let lock = "[[package]]\nname = \"wasm-bindgen-test\"\nversion = \"0.3.79\"\n\n[[package]]\nname = \"wasm-bindgen\"\nversion = \"0.2.129\"\nsource = \"registry\"\n";
        assert_eq!(locked_bindgen_version(lock).as_deref(), Some("0.2.129"));
    }

    /// O caminho inteiro, quando a máquina tem o navegador, o runner e um `.wasm` de teste já
    /// compilado (`AYLIS_BROWSER_TEST_WASM`, para conferir à mão; o `test-all` roda o do
    /// `aylis-web` de verdade).
    #[test]
    #[ignore]
    fn a_wasm_test_runs_in_the_installed_browser() {
        let Some(wasm) = std::env::var_os("AYLIS_BROWSER_TEST_WASM").map(PathBuf::from) else {
            return eprintln!("[aylis-skip] sem AYLIS_BROWSER_TEST_WASM, pulado");
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (runner, browser) = match ready(&root) {
            Ok(found) => found,
            Err(why) => return eprintln!("[aylis-skip] pulado: {why}"),
        };
        let finished = run(&runner, &browser, &wasm, &[], Duration::from_secs(600)).unwrap();
        let Finished::Done(text) = finished else { panic!("{finished:?}") };
        let outcome = crate::test_all::parse_output(&text).expect("a linha de resultado");
        assert!(outcome.ok() && outcome.passed > 0, "{text}");
    }
}
