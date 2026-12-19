//! A API sob carga: milhares de conexões ao mesmo tempo, handlers em paralelo e arquivos grandes.
//!
//! **Nada é gravado no disco**: o servidor e os clientes rodam neste processo, pelo `127.0.0.1`, e
//! os arquivos são gerados e conferidos na memória, aos pedaços. O resultado só sai na tela. A
//! exceção é o `what_the_statistics_cost`, que mede justamente a gravação dos números (um SQLite de
//! poucos MB na pasta temporária, apagado no fim); nenhum arquivo transferido passa por ele.
//!
//! Os testes leves rodam sempre (conferem que está certo, não a velocidade). Os de medição:
//!
//! ```text
//! cargo test --release -p aylis-api --features server --test load -- --ignored --nocapture --test-threads=1
//! ```
#![cfg(feature = "server")]

use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use aylis_api::{ApiContext, ApiError, ApiMessage, ApiRequest, ApiResponse, ApiServer, ApiSocket, register_events, register_route, register_socket};
use aylis_core::Ui;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Barrier;

const MB: u64 = 1024 * 1024;

// ---------------------------------------------------------------------------
// Os arquivos de mentira

/// Um número primo: o conteúdo não se repete no tamanho dos blocos lidos, e um pedaço trocado de
/// lugar aparece.
const PERIOD: usize = 65_521;

fn pattern() -> &'static [u8] {
    static PATTERN: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    PATTERN.get_or_init(|| {
        let mut x = 0x9e37_79b9_u32;
        (0..PERIOD)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 24) as u8
            })
            .collect()
    })
}

fn start_of(file: u64, at: u64) -> usize {
    ((at + file * 7919) % PERIOD as u64) as usize
}

/// Escreve em `out` o conteúdo do arquivo `file` a partir de `at`.
fn fill(file: u64, at: u64, mut out: &mut [u8]) {
    let mut i = start_of(file, at);
    while !out.is_empty() {
        let n = out.len().min(PERIOD - i);
        out[..n].copy_from_slice(&pattern()[i..i + n]);
        out = &mut out[n..];
        i = 0;
    }
}

/// O pedaço é mesmo o do arquivo `file` em `at`?
fn same(file: u64, at: u64, mut data: &[u8]) -> bool {
    let mut i = start_of(file, at);
    while !data.is_empty() {
        let n = data.len().min(PERIOD - i);
        if data[..n] != pattern()[i..i + n] {
            return false;
        }
        data = &data[n..];
        i = 0;
    }
    true
}

/// Um arquivo do tamanho que for, gerado enquanto é lido.
struct Fake {
    file: u64,
    size: u64,
    at: u64,
}

impl Read for Fake {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = (self.size.saturating_sub(self.at)).min(out.len() as u64) as usize;
        fill(self.file, self.at, &mut out[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Fake {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = match to {
            SeekFrom::Start(n) => n,
            SeekFrom::End(n) => self.size.saturating_add_signed(n),
            SeekFrom::Current(n) => self.at.saturating_add_signed(n),
        };
        Ok(self.at)
    }
}

// ---------------------------------------------------------------------------
// O servidor

fn server(props: Value) -> (Ui, u16) {
    server_with(props, None)
}

fn server_with(props: Value, resources: Option<Box<dyn aylis_core::platform::ResourceService>>) -> (Ui, u16) {
    let mut all = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "log": false });
    for (k, v) in props.as_object().unwrap() {
        all[k] = v.clone();
    }
    let int = |name: &str| json!({ "name": name, "kind": "integer", "required": true });
    let route = |name: &str, path: &str, params: Value| json!({ "class": "ApiRoute", "name": format!("rot_{name}"), "path": path, "handler": name, "access": "public", "params": params });
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmCarga", "children": [
        all,
        { "class": "ApiModule", "name": "modCarga", "children": [
            route("eco", "/eco/{n}", json!([int("n")])),
            route("espera", "/espera/{ms}", json!([int("ms")])),
            route("conta", "/conta/{n}", json!([int("n")])),
            { "class": "ApiRoute", "name": "rot_guardada", "path": "/guardada/{n}", "handler": "conta", "access": "public", "params": [int("n")], "cache_time": 600_000 },
            route("baixar", "/arquivos/{id}/{tamanho}", json!([int("id"), int("tamanho")])),
            route("fluxo", "/fluxo/{id}/{tamanho}", json!([int("id"), int("tamanho")])),
            route("cortado", "/cortado", json!([])),
            route("arquivo", "/arquivo", json!([])),
            route("avisar", "/avisar", json!([int("n")])),
            { "class": "ApiRoute", "name": "rot_conversa", "kind": "websocket", "path": "/conversa", "handler": "conversa", "access": "public" },
            { "class": "ApiRoute", "name": "rot_avisos", "kind": "events", "path": "/avisos", "handler": "avisos", "access": "public" },
            { "class": "ApiRoute", "name": "rot_enviar", "methods": "post", "path": "/arquivos/{id}", "handler": "enviar", "access": "public",
              "params": [int("id")], "stream_body": true, "max_body": 1_i64 << 40 },
            { "class": "ApiRoute", "name": "rot_pouco", "methods": "post", "path": "/pouco", "handler": "pouco", "access": "public", "stream_body": true, "max_body": 1000 },
            { "class": "ApiRoute", "name": "rot_ignora", "methods": "post", "path": "/ignora", "handler": "ignora", "access": "public", "stream_body": true, "max_body": 1_i64 << 40 }
        ] } ] } });
    let mut ui = Ui::new();
    if resources.is_some() {
        ui.services_mut().resources = resources;
    }
    ui.register_class::<aylis_controls_system::DataModule>("Standard");
    aylis_api::register(&mut ui);
    register_route(&mut ui, "dmCarga.eco", |r, _: &ApiContext| Ok(ApiResponse::json(&json!({ "n": r.required::<i64>("n")? }))));
    register_route(&mut ui, "dmCarga.espera", |r, _| {
        std::thread::sleep(Duration::from_millis(r.required::<i64>("ms")? as u64));
        Ok(ApiResponse::no_content())
    });
    register_route(&mut ui, "dmCarga.conta", |r, _| {
        let mut x = r.required::<i64>("n")? as u64 | 1;
        for _ in 0..4_000_000 {
            x = x.wrapping_mul(6_364_136_223_846_793_005).rotate_left(17) ^ 0x55;
        }
        Ok(ApiResponse::json(&x))
    });
    register_route(&mut ui, "dmCarga.baixar", |r, _| {
        let fake = Fake { file: r.required::<i64>("id")? as u64, size: r.required::<i64>("tamanho")? as u64, at: 0 };
        Ok(ApiResponse::seekable("application/octet-stream", fake)?.with_header("etag", "\"v1\""))
    });
    register_route(&mut ui, "dmCarga.fluxo", |r, _| Ok(ApiResponse::stream("application/octet-stream", None, Fake { file: r.required::<i64>("id")? as u64, size: r.required::<i64>("tamanho")? as u64, at: 0 })));
    // Promete mais do que tem.
    register_route(&mut ui, "dmCarga.cortado", |_, _| Ok(ApiResponse::stream("application/octet-stream", Some(MB), Fake { file: 1, size: MB / 2, at: 0 })));
    register_route(&mut ui, "dmCarga.arquivo", |_, _| ApiResponse::file(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).map(|r| r.with_download("relatório \"final\".toml")));
    register_route(&mut ui, "dmCarga.enviar", |r, ctx| {
        let file = r.required::<i64>("id")? as u64;
        let mut body = ctx.reader()?;
        let mut part = vec![0; 64 * 1024];
        let mut at = 0;
        loop {
            let n = body.read(&mut part)?;
            if n == 0 {
                return Ok(ApiResponse::json(&at));
            }
            if !same(file, at, &part[..n]) {
                return Err(ApiError::bad_request(format!("conteúdo errado perto de {at}")));
            }
            at += n as u64;
        }
    });
    register_route(&mut ui, "dmCarga.pouco", |_, ctx| {
        std::io::copy(&mut ctx.reader()?, &mut std::io::sink())?;
        Ok(ApiResponse::no_content())
    });
    let enter = |_: &ApiRequest, socket: &ApiSocket, _: &ApiContext| {
        socket.join("todos");
        Ok(())
    };
    register_socket(&mut ui, "dmCarga.conversa", enter, |_, _, _, _| Ok(()), |_, _, _| Ok(()));
    register_events(&mut ui, "dmCarga.avisos", enter);
    register_route(&mut ui, "dmCarga.avisar", |r, ctx| Ok(ApiResponse::json(&ctx.sockets("todos").send(ApiMessage::text(format!("aviso {};", r.required::<i64>("n")?))))));
    register_route(&mut ui, "dmCarga.ignora", |_, _| Err(ApiError::conflict("já existe")));
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", true).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    let s = ui.get::<ApiServer>(id).unwrap();
    assert!(s.running(), "{}", s.last_error());
    let port = s.url().rsplit(':').next().unwrap().trim_end_matches('/').parse().unwrap();
    (ui, port)
}

// ---------------------------------------------------------------------------
// O cliente

struct Client {
    stream: TcpStream,
    buffer: Vec<u8>,
    /// O que sobrou da leitura anterior em `buffer`.
    ready: std::ops::Range<usize>,
}

struct Head {
    text: String,
    status: u16,
    length: u64,
}

impl Client {
    async fn connect(port: u16) -> std::io::Result<Client> {
        let stream = TcpStream::connect(("127.0.0.1", port)).await?;
        stream.set_nodelay(true)?;
        // Ao fechar, a porta de saída volta na hora: o sistema tem só 16 mil, e milhares de conexões
        // por rodada esgotariam as do cliente (não as do servidor, que usa uma só).
        #[allow(deprecated)]
        stream.set_linger(Some(Duration::ZERO))?;
        Ok(Client { stream, buffer: vec![0; 64 * 1024], ready: 0..0 })
    }

    async fn head(&mut self) -> std::io::Result<Head> {
        let bad = |m: &str| std::io::Error::other(m.to_string());
        self.buffer.copy_within(self.ready.clone(), 0);
        self.ready = 0..self.ready.len();
        loop {
            if let Some(end) = self.buffer[self.ready.clone()].windows(4).position(|w| w == b"\r\n\r\n") {
                let text = std::str::from_utf8(&self.buffer[self.ready.start..self.ready.start + end]).map_err(|_| bad("cabeçalho"))?.to_ascii_lowercase();
                self.ready.start += end + 4;
                let status = text.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| bad("sem status"))?;
                let length = text.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.parse().ok()).unwrap_or(0);
                return Ok(Head { text, status, length });
            }
            let n = self.stream.read(&mut self.buffer[self.ready.end..]).await?;
            if n == 0 {
                return Err(bad("a conexão fechou"));
            }
            self.ready.end += n;
        }
    }

    /// Lê o corpo aos pedaços, sem guardar.
    async fn body(&mut self, length: u64, mut each: impl FnMut(u64, &[u8])) -> std::io::Result<()> {
        let mut at = 0;
        while at < length {
            if self.ready.is_empty() {
                let n = self.stream.read(&mut self.buffer).await?;
                if n == 0 {
                    return Err(std::io::Error::other(format!("cortado em {at} de {length}")));
                }
                self.ready = 0..n;
            }
            let n = (self.ready.len() as u64).min(length - at) as usize;
            each(at, &self.buffer[self.ready.start..self.ready.start + n]);
            self.ready.start += n;
            at += n as u64;
        }
        Ok(())
    }

    async fn get(&mut self, path: &str) -> std::io::Result<(u16, Vec<u8>)> {
        self.stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await?;
        let head = self.head().await?;
        let mut body = Vec::new();
        self.body(head.length, |_, part| body.extend_from_slice(part)).await?;
        Ok((head.status, body))
    }

    async fn ask(&mut self, method: &str, path: &str, headers: &str) -> std::io::Result<Head> {
        self.stream.write_all(format!("{method} {path} HTTP/1.1\r\nHost: x\r\n{headers}\r\n").as_bytes()).await?;
        self.head().await
    }

    /// Envia um arquivo aos pedaços; o servidor confere o conteúdo e devolve o tamanho.
    async fn upload(&mut self, file: u64, size: u64) -> std::io::Result<u64> {
        self.stream.write_all(format!("POST /arquivos/{file} HTTP/1.1\r\nHost: x\r\nContent-Length: {size}\r\n\r\n").as_bytes()).await?;
        let mut part = vec![0; 64 * 1024];
        let mut at = 0;
        while at < size {
            let n = (size - at).min(part.len() as u64) as usize;
            fill(file, at, &mut part[..n]);
            self.stream.write_all(&part[..n]).await?;
            at += n as u64;
        }
        let head = self.head().await?;
        let mut body = Vec::new();
        self.body(head.length, |_, p| body.extend_from_slice(p)).await?;
        if head.status == 200 && body == size.to_string().as_bytes() { Ok(size) } else { Err(std::io::Error::other(format!("{}: {}", head.status, String::from_utf8_lossy(&body)))) }
    }

    /// Baixa o arquivo conferindo cada byte; devolve quantos vieram.
    async fn download(&mut self, file: u64, size: u64) -> std::io::Result<u64> {
        self.stream.write_all(format!("GET /arquivos/{file}/{size} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await?;
        let head = self.head().await?;
        let mut right = head.status == 200 && head.length == size;
        self.body(head.length, |at, part| right &= same(file, at, part)).await?;
        if right { Ok(size) } else { Err(std::io::Error::other(format!("conteúdo errado (status {})", head.status))) }
    }
}

// ---------------------------------------------------------------------------
// A medição

/// Os tempos dos pedidos, e os erros.
#[derive(Default)]
struct Times {
    all: Vec<Duration>,
    errors: Vec<String>,
}

impl Times {
    fn show(mut self, name: &str, wall: Duration) -> Summary {
        self.all.sort_unstable();
        let at = |q: f64| self.all.get(((self.all.len() as f64 - 1.0) * q).max(0.0) as usize).copied().unwrap_or_default();
        let s = Summary { ok: self.all.len(), errors: self.errors.len(), per_second: self.all.len() as f64 / wall.as_secs_f64(), p50: at(0.5), p99: at(0.99), max: at(1.0) };
        println!(
            "{name:<46} {:>8} ok {:>5} erros {:>9.0}/s   p50 {:>8.2} ms   p99 {:>8.2} ms   pior {:>8.2} ms",
            s.ok,
            s.errors,
            s.per_second,
            s.p50.as_secs_f64() * 1e3,
            s.p99.as_secs_f64() * 1e3,
            s.max.as_secs_f64() * 1e3
        );
        if let Some(e) = self.errors.first() {
            println!("    o primeiro erro: {e}");
        }
        s
    }
}

#[allow(dead_code)]
struct Summary {
    ok: usize,
    errors: usize,
    per_second: f64,
    p50: Duration,
    p99: Duration,
    max: Duration,
}

/// `connections` conexões abertas juntas, cada uma com `each` pedidos em seguida. O caminho sai de
/// `path(conexão, pedido)`, e `check` confere a resposta (a de um pedido nunca vai para outro).
fn hammer(name: &str, port: u16, connections: usize, each: usize, path: fn(usize, usize) -> String, check: fn(usize, usize, u16, &[u8]) -> bool) -> Summary {
    client_runtime().block_on(async move {
        let barrier = Arc::new(Barrier::new(connections + 1));
        let tasks: Vec<_> = (0..connections)
            .map(|c| {
                let barrier = barrier.clone();
                tokio::spawn(async move {
                    let mut t = Times::default();
                    barrier.wait().await;
                    let mut client = match Client::connect(port).await {
                        Ok(c) => c,
                        Err(e) => {
                            t.errors.push(format!("ao conectar: {e}"));
                            return t;
                        }
                    };
                    for r in 0..each {
                        let started = Instant::now();
                        match client.get(&path(c, r)).await {
                            Ok((status, body)) if check(c, r, status, &body) => t.all.push(started.elapsed()),
                            Ok((status, body)) => t.errors.push(format!("resposta errada: {status} {}", String::from_utf8_lossy(&body))),
                            Err(e) => {
                                t.errors.push(e.to_string());
                                break;
                            }
                        }
                    }
                    t
                })
            })
            .collect();
        barrier.wait().await;
        let started = Instant::now();
        let mut total = Times::default();
        for t in tasks {
            let t = t.await.unwrap();
            total.all.extend(t.all);
            total.errors.extend(t.errors);
        }
        total.show(name, started.elapsed())
    })
}

fn client_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(8).enable_all().build().unwrap()
}

/// A memória deste processo (o servidor e os clientes) agora, em MB.
#[cfg(windows)]
fn memory_mb() -> u64 {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quotas: [usize; 4],
        pagefile: usize,
        peak_pagefile: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
    // SAFETY: o handle é o deste processo, e `c` tem o tamanho dito em `cb`.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    c.pagefile as u64 / MB
}

#[cfg(not(windows))]
fn memory_mb() -> u64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    text.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Roda `job` olhando a memória; devolve o resultado e quanto ela subiu no pior momento (MB).
fn watching_memory<T>(job: impl FnOnce() -> T) -> (T, u64) {
    let before = memory_mb();
    let peak = Arc::new(AtomicU64::new(before));
    let on = Arc::new(());
    let (p, alive) = (peak.clone(), Arc::downgrade(&on));
    let watcher = std::thread::spawn(move || {
        while alive.upgrade().is_some() {
            p.fetch_max(memory_mb(), Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let out = job();
    drop(on);
    watcher.join().unwrap();
    (out, peak.load(Ordering::Relaxed).saturating_sub(before))
}

fn echo_path(c: usize, r: usize) -> String {
    format!("/eco/{}", c * 100_000 + r)
}

fn echo_is_mine(c: usize, r: usize, status: u16, body: &[u8]) -> bool {
    status == 200 && body == format!("{{\"n\":{}}}", c * 100_000 + r).as_bytes()
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Down,
    Up,
}

/// `clients` transferências ao mesmo tempo, `each` arquivos de `size` por conexão, conferidos byte
/// a byte. Devolve quanto a memória subiu (MB) e os erros.
fn transfer(name: &str, way: Way, port: u16, clients: u64, each: u64, size: u64) -> (u64, usize) {
    let failed = Arc::new(AtomicUsize::new(0));
    let first = Arc::new(std::sync::Mutex::new(String::new()));
    let ((bytes, wall), memory) = watching_memory(|| {
        client_runtime().block_on(async {
            let started = Instant::now();
            let tasks: Vec<_> = (0..clients)
                .map(|c| {
                    let (failed, first) = (failed.clone(), first.clone());
                    tokio::spawn(async move {
                        let mut got = 0;
                        let run = async {
                            let mut client = Client::connect(port).await?;
                            for f in 0..each {
                                got += if way == Way::Down { client.download(c * each + f, size).await? } else { client.upload(c * each + f, size).await? };
                            }
                            Ok::<_, std::io::Error>(())
                        };
                        if let Err(e) = run.await {
                            failed.fetch_add(1, Ordering::Relaxed);
                            *first.lock().unwrap() = e.to_string();
                        }
                        got
                    })
                })
                .collect();
            let mut bytes = 0;
            for t in tasks {
                bytes += t.await.unwrap();
            }
            (bytes, started.elapsed())
        })
    });
    let failed = failed.load(Ordering::Relaxed);
    let rate = bytes as f64 / MB as f64 / wall.as_secs_f64();
    println!("{name:<46} {:>6} MB em {:>6.2} s = {rate:>6.0} MB/s ({:.0} TB/dia)   {failed} erros   memória +{memory} MB", bytes / MB, wall.as_secs_f64(), rate * 86_400.0 / 1024.0 / 1024.0);
    if failed > 0 {
        println!("    um dos erros: {}", first.lock().unwrap());
    }
    (memory, failed)
}

// ---------------------------------------------------------------------------
// As medições

#[test]
#[ignore = "medição: em release, uma por vez"]
fn small_requests() {
    let (_ui, port) = server(json!({}));
    hammer("aquecimento", port, 50, 200, echo_path, echo_is_mine);
    for (connections, each) in [(1, 5000), (100, 2000), (1000, 200), (5000, 40), (10_000, 20)] {
        let s = hammer(&format!("pedido pequeno, {connections} conexões juntas"), port, connections, each, echo_path, echo_is_mine);
        assert_eq!(s.errors, 0);
    }
    // Com uma linha por pedido na saída (o padrão do componente).
    let (_ui, port) = server(json!({ "log": true }));
    let s = hammer("pedido pequeno, com o log ligado", port, 1000, 200, echo_path, echo_is_mine);
    assert_eq!(s.errors, 0);
}

/// A mesma conta em cada pedido e guardada (o `cache_time`).
#[test]
#[ignore = "medição: em release, uma por vez"]
fn kept_replies() {
    let (_ui, port) = server(json!({}));
    let path = |kept: bool| if kept { |_, r| format!("/guardada/{}", r % 50) } else { (|_, r| format!("/conta/{}", r % 50)) as fn(usize, usize) -> String };
    let slow = hammer("handler que calcula, sem guardar", port, 100, 20, path(false), |_, _, s, _| s == 200);
    let kept = hammer("o mesmo, guardado (50 respostas)", port, 100, 2000, path(true), |_, _, s, _| s == 200);
    assert!(slow.errors + kept.errors == 0 && kept.per_second > slow.per_second * 5.0);
    // O que se paga numa rota que já era rápida.
    hammer("pedido pequeno, sem guardar", port, 100, 2000, echo_path, echo_is_mine);
}

#[test]
#[ignore = "medição: em release, uma por vez"]
fn handlers_use_every_core() {
    for workers in [1, 16, 64] {
        let (_ui, port) = server(json!({ "workers": workers }));
        hammer(&format!("handler que calcula, {workers} threads"), port, 64, 10, |c, r| format!("/conta/{}", c * 100 + r), |_, _, s, _| s == 200);
    }
    for workers in [0, 512] {
        let (_ui, port) = server(json!({ "workers": workers }));
        hammer(&format!("handler que espera 50 ms (banco), workers {workers}"), port, 1000, 5, |_, _| "/espera/50".into(), |_, _, s, _| s == 204);
    }
}

#[test]
#[ignore = "medição: em release, uma por vez"]
fn big_files() {
    let (_ui, port) = server(json!({}));
    for (way, verb) in [(Way::Down, "downloads"), (Way::Up, "uploads")] {
        for (clients, each, size) in [(1, 1, 8192), (100, 5, 20), (100, 1, 512), (1000, 2, 20), (3000, 1, 10)] {
            let (memory, errors) = transfer(&format!("{clients} {verb} juntos de {size} MB"), way, port, clients, each, size * MB);
            assert_eq!(errors, 0);
            // Conta o servidor e os clientes: nunca perto do que está em trânsito.
            assert!(memory < 200 + clients, "a memória subiu {memory} MB");
        }
    }
}

/// Os pedidos pequenos enquanto milhares de downloads lentos estão abertos: um cliente lento não
/// prende thread, e ninguém espera por ele.
#[test]
#[ignore = "medição: em release, uma por vez"]
fn slow_clients_do_not_hold_the_others() {
    let (_ui, port) = server(json!({}));
    hammer("pedido pequeno, sem ninguém lento", port, 100, 500, echo_path, echo_is_mine);
    let slow = client_runtime();
    let open = Arc::new(AtomicUsize::new(0));
    let (_, memory) = watching_memory(|| {
        for c in 0..3000 {
            let open = open.clone();
            slow.spawn(async move {
                let mut client = Client::connect(port).await.unwrap();
                client.ask("GET", &format!("/arquivos/{c}/{}", 1024 * MB), "").await.unwrap();
                open.fetch_add(1, Ordering::Relaxed);
                loop {
                    let _ = client.stream.read(&mut client.buffer[..1024]).await;
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            });
        }
        let until = Instant::now() + Duration::from_secs(30);
        while open.load(Ordering::Relaxed) < 3000 {
            assert!(Instant::now() < until, "só {} abriram", open.load(Ordering::Relaxed));
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    println!("3000 downloads lentos de 1 GB abertos: memória +{memory} MB");
    let s = hammer("pedido pequeno, com 3000 downloads lentos", port, 100, 500, echo_path, echo_is_mine);
    assert_eq!(s.errors, 0);
    transfer("downloads rápidos, com 3000 lentos", Way::Down, port, 50, 2, 50 * MB);
    slow.shutdown_background();
}

/// Tudo ao mesmo tempo, por `AYLIS_LOAD_SECONDS` (padrão: 30): pedidos, downloads, uploads e quem
/// desiste no meio. A memória não pode crescer com o tempo.
/// Milhares de conexões abertas: o que cada uma custa parada, e um aviso a todas.
#[test]
#[ignore = "medição: em release, uma por vez"]
fn thousands_of_open_connections() {
    const N: usize = 10_000;
    let (_ui, port) = server(json!({ "max_sockets": N + 10, "max_connections": N + 10 }));
    let runtime = client_runtime();
    let before = memory_mb();
    let began = Instant::now();
    let ready = Arc::new(Barrier::new(N + 1));
    let clients: Vec<_> = (0..N)
        .map(|i| {
            let ready = ready.clone();
            runtime.spawn(async move {
                // Aos poucos: abrir tudo no mesmo instante esgota as portas do Windows, não o servidor.
                tokio::time::sleep(Duration::from_millis(i as u64 / 4)).await;
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let socket = i % 2 == 0;
                let ask = if socket { "/conversa HTTP/1.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n" } else { "/avisos HTTP/1.1\r\n" };
                s.write_all(format!("GET {ask}Host: x\r\n\r\n").as_bytes()).await.unwrap();
                let mut got = Vec::new();
                let mut data = [0; 1024];
                let until = async |s: &mut TcpStream, got: &mut Vec<u8>, data: &mut [u8], end: &str| {
                    while !String::from_utf8_lossy(got).contains(end) {
                        let n = s.read(data).await.unwrap();
                        assert!(n > 0, "a conexão caiu: {}", String::from_utf8_lossy(got));
                        got.extend_from_slice(&data[..n]);
                    }
                };
                until(&mut s, &mut got, &mut data, if socket { "\r\n\r\n" } else { "retry:" }).await;
                assert!(got.starts_with(if socket { b"HTTP/1.1 101" } else { b"HTTP/1.1 200" }), "{}", String::from_utf8_lossy(&got));
                ready.wait().await;
                for round in 0..10 {
                    until(&mut s, &mut got, &mut data, &format!("aviso {round};")).await;
                }
                Instant::now()
            })
        })
        .collect();
    runtime.block_on(ready.wait());
    println!("{N} conexões abertas em {:.1} s, {} MB a mais (com os clientes, neste processo)", began.elapsed().as_secs_f64(), memory_mb().saturating_sub(before));
    let began = Instant::now();
    runtime.block_on(async {
        for round in 0..10 {
            let mut c = Client::connect(port).await.unwrap();
            let (status, body) = c.get(&format!("/avisar?n={round}")).await.unwrap();
            assert_eq!((status, &body[..]), (200, N.to_string().as_bytes()));
        }
    });
    let last = runtime.block_on(async {
        let mut last = began;
        for c in clients {
            last = last.max(c.await.unwrap());
        }
        last
    });
    println!("10 avisos a todas ({} mensagens) em {:.2} s", N * 10, (last - began).as_secs_f64());
}

#[test]
#[ignore = "medição: em release, uma por vez"]
fn a_long_mixed_load() {
    let seconds = std::env::var("AYLIS_LOAD_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let (_ui, port) = server(json!({}));
    let until = Instant::now() + Duration::from_secs(seconds);
    let (requests, bytes, quits, errors) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(std::sync::Mutex::new(Vec::<String>::new())));
    let runtime = client_runtime();
    let started = Instant::now();
    for c in 0..1200_u64 {
        let (requests, bytes, quits, errors) = (requests.clone(), bytes.clone(), quits.clone(), errors.clone());
        runtime.spawn(async move {
            let run = async {
                let mut client = Client::connect(port).await?;
                let mut round = 0_u64;
                while Instant::now() < until {
                    round += 1;
                    match c % 12 {
                        0..=1 => _ = bytes.fetch_add(client.download(c + round, 8 * MB).await?, Ordering::Relaxed),
                        2 => _ = bytes.fetch_add(client.upload(c + round, 8 * MB).await?, Ordering::Relaxed),
                        3 => {
                            // Desiste no meio, e volta com outra conexão.
                            client.ask("GET", &format!("/arquivos/{c}/{}", 64 * MB), "").await?;
                            client = Client::connect(port).await?;
                            client.stream.write_all(b"POST /arquivos/1 HTTP/1.1\r\nHost: x\r\nContent-Length: 9999999\r\n\r\nabc").await?;
                            client = Client::connect(port).await?;
                            quits.fetch_add(2, Ordering::Relaxed);
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                        _ => {
                            let (status, body) = client.get(&echo_path(c as usize, round as usize)).await?;
                            if !echo_is_mine(c as usize, round as usize, status, &body) {
                                return Err(std::io::Error::other("a resposta de outro pedido"));
                            }
                            requests.fetch_add(1, Ordering::Relaxed);
                            tokio::time::sleep(Duration::from_millis(5)).await;
                        }
                    }
                }
                Ok::<_, std::io::Error>(())
            };
            if let Err(e) = run.await {
                errors.lock().unwrap().push(format!("cliente {}: {e}", c % 12));
            }
        });
    }
    let mut memory = Vec::new();
    while Instant::now() < until {
        std::thread::sleep(Duration::from_secs(1));
        memory.push(memory_mb());
    }
    runtime.shutdown_timeout(Duration::from_secs(10));
    let wall = started.elapsed().as_secs_f64();
    let errors = errors.lock().unwrap();
    let half = memory.len() / 2;
    let (first, last) = (memory[memory.len() / 4..half].iter().max().copied().unwrap_or(0), memory[half..].iter().max().copied().unwrap_or(0));
    println!(
        "mistura por {seconds} s, 1200 conexões: {:.0} pedidos/s, {:.0} MB/s, {} desistências, {} erros; memória {first} MB na primeira metade e {last} MB na segunda",
        requests.load(Ordering::Relaxed) as f64 / wall,
        bytes.load(Ordering::Relaxed) as f64 / MB as f64 / wall,
        quits.load(Ordering::Relaxed),
        errors.len()
    );
    assert!(errors.is_empty(), "{:?}", &errors[..errors.len().min(5)]);
    assert!(last < first + first / 4 + 50, "a memória cresce: {memory:?}");
}

// ---------------------------------------------------------------------------
// Está certo? (leves, rodam sempre)

#[test]
fn every_reply_goes_to_its_request() {
    let (_ui, port) = server(json!({}));
    let s = hammer("500 conexões juntas", port, 500, 10, echo_path, echo_is_mine);
    assert_eq!((s.ok, s.errors), (5000, 0));
    // Mais conexões que vagas: esperam a vez, sem erro.
    let (_ui, port) = server(json!({ "max_connections": 20 }));
    let s = hammer("200 conexões em 20 vagas", port, 200, 3, echo_path, echo_is_mine);
    assert_eq!((s.ok, s.errors), (600, 0));
}

#[test]
fn files_go_both_ways_in_pieces() {
    let (_ui, port) = server(json!({}));
    for way in [Way::Down, Way::Up] {
        let (memory, errors) = transfer("20 arquivos de 32 MB", way, port, 20, 1, 32 * MB);
        assert_eq!(errors, 0);
        assert!(memory < 200, "640 MB em trânsito, e a memória subiu {memory} MB");
    }
}

#[test]
fn part_of_a_file_and_what_did_not_change() {
    let (_ui, port) = server(json!({}));
    client_runtime().block_on(async {
        let mut c = Client::connect(port).await.unwrap();
        let path = "/arquivos/5/100000";
        for (range, status, at, count) in [("bytes=70000-70999", 206, 70_000, 1000), ("bytes=99990-", 206, 99_990, 10), ("bytes=-10", 206, 99_990, 10), ("bytes=0-1,5-6", 200, 0, 100_000)] {
            let head = c.ask("GET", path, &format!("Range: {range}\r\n")).await.unwrap();
            assert_eq!((head.status, head.length), (status, count), "{range}: {}", head.text);
            assert_eq!(head.text.contains(&format!("content-range: bytes {at}-{}/100000", at + count - 1)), status == 206);
            c.body(count, |i, part| assert!(same(5, at + i, part))).await.unwrap();
        }
        let head = c.ask("GET", path, "Range: bytes=100000-\r\n").await.unwrap();
        assert!(head.status == 416 && head.text.contains("content-range: bytes */100000"), "{}", head.text);
        // O arquivo mudou desde o começo do download: vai inteiro.
        let head = c.ask("GET", path, "Range: bytes=5-\r\nIf-Range: \"v0\"\r\n").await.unwrap();
        assert_eq!((head.status, head.length), (200, 100_000));
        c.body(head.length, |_, _| {}).await.unwrap();
        assert_eq!(c.ask("GET", path, "If-None-Match: \"v1\"\r\n").await.unwrap().status, 304);
        let head = c.ask("HEAD", path, "").await.unwrap();
        assert_eq!((head.status, head.length), (200, 100_000));
        assert!(head.text.contains("accept-ranges: bytes"));

        // Um arquivo do disco (só lido), com o nome para baixar.
        let head = c.ask("GET", "/arquivo", "").await.unwrap();
        let real = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
        let mut body = Vec::new();
        c.body(head.length, |_, p| body.extend_from_slice(p)).await.unwrap();
        assert!(body == real && head.text.contains("etag: \""), "{}", head.text);
        assert!(head.text.contains("attachment; filename=\"relat_rio _final_.toml\"; filename*=utf-8''relat%c3%b3rio%20%22final%22.toml"), "{}", head.text);
    });
}

#[test]
fn a_body_without_a_size_and_one_cut_short() {
    let (_ui, port) = server(json!({}));
    client_runtime().block_on(async {
        let mut c = Client::connect(port).await.unwrap();
        let head = c.ask("GET", "/fluxo/3/300000", "Connection: close\r\n").await.unwrap();
        assert!(head.status == 200 && head.text.contains("transfer-encoding: chunked"), "{}", head.text);
        let mut raw = c.buffer[c.ready.clone()].to_vec();
        c.stream.read_to_end(&mut raw).await.unwrap();
        let (mut at, mut rest) = (0_u64, &raw[..]);
        loop {
            let line = rest.windows(2).position(|w| w == b"\r\n").unwrap();
            let size = usize::from_str_radix(std::str::from_utf8(&rest[..line]).unwrap(), 16).unwrap();
            if size == 0 {
                break;
            }
            assert!(same(3, at, &rest[line + 2..line + 2 + size]));
            at += size as u64;
            rest = &rest[line + 2 + size + 2..];
        }
        assert_eq!(at, 300_000);

        // Veio menos do que o prometido: quem baixa vê o corte.
        let mut c = Client::connect(port).await.unwrap();
        let head = c.ask("GET", "/cortado", "").await.unwrap();
        assert_eq!((head.status, head.length), (200, MB));
        assert!(c.body(head.length, |_, _| {}).await.is_err());
    });
}

#[test]
fn an_upload_over_the_limit_or_left_halfway_frees_its_place() {
    let (_ui, port) = server(json!({ "request_timeout": 300 }));
    client_runtime().block_on(async {
        let mut c = Client::connect(port).await.unwrap();
        assert_eq!(c.ask("POST", "/pouco", "Content-Length: 1001\r\n").await.unwrap().status, 413);
        // Sem dizer o tamanho: o limite vale na leitura.
        let mut c = Client::connect(port).await.unwrap();
        let body = format!("7d0\r\n{}\r\n0\r\n\r\n", "x".repeat(2000));
        c.stream.write_all(format!("POST /pouco HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n{body}").as_bytes()).await.unwrap();
        assert_eq!(c.head().await.unwrap().status, 413);
        // O handler recusa sem ler o arquivo.
        let mut c = Client::connect(port).await.unwrap();
        assert_eq!(c.ask("POST", "/ignora", "Content-Length: 50000000\r\n").await.unwrap().status, 409);
        // Parou de mandar: o prazo é o tempo sem chegar nada.
        let mut c = Client::connect(port).await.unwrap();
        c.stream.write_all(b"POST /arquivos/1 HTTP/1.1\r\nHost: x\r\nContent-Length: 5000\r\n\r\n").await.unwrap();
        assert_eq!(c.head().await.unwrap().status, 408);
        // Mais desistências que threads de upload (1024): as vagas voltam.
        for _ in 0..12 {
            let mut gone = Vec::new();
            for _ in 0..100 {
                let mut c = Client::connect(port).await.unwrap();
                c.stream.write_all(b"POST /arquivos/1 HTTP/1.1\r\nHost: x\r\nContent-Length: 5000\r\n\r\n").await.unwrap();
                gone.push(c);
            }
        }
        // Um envio mais demorado que o prazo, mas sem parar, vai até o fim.
        let mut c = Client::connect(port).await.unwrap();
        c.stream.write_all(b"POST /arquivos/1 HTTP/1.1\r\nHost: x\r\nContent-Length: 8000\r\n\r\n").await.unwrap();
        let mut part = vec![0; 1000];
        for i in 0..8 {
            fill(1, i * 1000, &mut part);
            c.stream.write_all(&part).await.unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(c.head().await.unwrap().status, 200);
    });
}

/// Quem para de receber perde a conexão, e a vaga volta para os outros.
#[test]
fn a_client_that_stops_reading_loses_the_connection() {
    let (_ui, port) = server(json!({ "request_timeout": 300, "max_connections": 2 }));
    client_runtime().block_on(async {
        let mut stuck = Vec::new();
        for _ in 0..2 {
            let mut c = Client::connect(port).await.unwrap();
            c.ask("GET", &format!("/arquivos/1/{}", 1024 * MB), "").await.unwrap();
            stuck.push(c);
        }
        let mut c = Client::connect(port).await.unwrap();
        let reply = tokio::time::timeout(Duration::from_secs(10), c.get("/eco/1")).await.expect("a vaga não voltou").unwrap();
        assert_eq!(reply.0, 200);
    });
}

/// O que guardar as estatísticas custa a cada pedido. Aqui há um arquivo: o SQLite delas, apagado no
/// fim.
#[test]
#[ignore = "medição: em release, uma por vez"]
#[cfg(feature = "stats")]
fn what_the_statistics_cost() {
    struct Page;
    impl aylis_core::platform::ResourceService for Page {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            (path == "assets/stats/index.html").then(|| b"x".to_vec())
        }

        fn list(&self, _: &str) -> Vec<String> {
            vec!["assets/stats/index.html".into()]
        }
    }
    let dir = std::env::temp_dir().join(format!("aylis-load-stats-{}", std::process::id()));
    let stats = json!({ "metrics": true, "stats_path": "/stats", "stats_page": "assets/stats", "stats_file": dir.join("stats.db") });
    for round in 0..3 {
        for (name, props) in [("sem métricas", json!({})), ("com as métricas", json!({ "metrics": true })), ("com as estatísticas guardadas", stats.clone())] {
            let (_ui, port) = server_with(props, Some(Box::new(Page)));
            let s = hammer(&format!("{name}, rodada {round}"), port, 200, 2000, echo_path, echo_is_mine);
            assert_eq!(s.errors, 0);
        }
    }
    println!("o arquivo: {} KB", std::fs::read_dir(&dir).unwrap().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>() / 1024);
    let _ = std::fs::remove_dir_all(&dir);
}
