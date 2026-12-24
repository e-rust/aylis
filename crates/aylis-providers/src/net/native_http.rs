//! O HTTP do Aylis fora do navegador: o `ureq` (rustls, as raízes do Mozilla embutidas ou, com
//! o `system_roots` do projeto, o verificador do sistema) em quatro threads de trabalho,
//! criadas no primeiro pedido e paradas no `recv` depois (parado não gasta). Os redirecionamentos são seguidos aqui, um a um, para conferir cada endereço:
//! sem descer de `https` para `http`, e sem levar `Authorization`/`Cookie` para outro host.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::error::{HttpError, HttpErrorKind};
use super::resume::Partial;
use super::Done;
use aylis_core::providers::{HttpOnProgress, HttpRequest, HttpResponse, HttpStream, HttpStreamEvent, HttpStreamEvents};

const WORKERS: usize = 4;

/// O `User-Agent` padrão.
const USER_AGENT: &str = concat!("aylis/", env!("CARGO_PKG_VERSION"));

/// O pedido, se continua um download interrompido e quem espera.
type Job = (HttpRequest, bool, Done);

fn queue() -> &'static Mutex<Sender<Job>> {
    static QUEUE: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..WORKERS {
            let rx = rx.clone();
            let _ = std::thread::Builder::new().name(format!("aylis-http-client-{i}")).spawn(move || worker(&rx));
        }
        Mutex::new(tx)
    })
}

fn worker(rx: &Mutex<Receiver<Job>>) {
    let mut system_roots = aylis_core::providers::system_roots();
    let mut client = agent(system_roots);
    loop {
        let job = match rx.lock() {
            Ok(r) => r.recv(),
            Err(_) => return,
        };
        let Ok((request, resume, done)) = job else { return };
        // O app ligou ou desligou as raízes do sistema depois do primeiro pedido.
        if aylis_core::providers::system_roots() != system_roots {
            system_roots = !system_roots;
            client = agent(system_roots);
        }
        done(run(&client, request, resume));
    }
}

/// O agente, com as raízes do sistema ([`aylis_core::providers::set_system_roots`]) ou as do
/// Mozilla embutidas.
fn agent(system_roots: bool) -> ureq::Agent {
    config(system_roots).build().into()
}

fn config(system_roots: bool) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let tls = ureq::tls::TlsConfig::builder().root_certs(root_certs(system_roots)).build();
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .tls_config(tls)
        // O status volta como resposta (um 404 não é falha de transporte).
        .http_status_as_error(false)
        // Os redirecionamentos são seguidos em `run`, conferidos um a um.
        .max_redirects(0)
        // O proxy é decidido por pedido (`follow`), não pelas variáveis de ambiente do `ureq`.
        .proxy(None)
}

/// Uma resposta lida aos poucos, numa thread só dela. O agente também é só dela: encerrá-lo
/// interrompe a leitura parada, sem esperar o próximo byte do servidor.
struct NativeStream {
    agent: Option<ureq::Agent>,
    closed: Arc<AtomicBool>,
}

impl HttpStream for NativeStream {}

impl Drop for NativeStream {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        if let Some(agent) = self.agent.take() {
            agent.shutdown();
        }
    }
}

pub(super) fn stream(mut request: HttpRequest, idle_ms: u32, mut events: HttpStreamEvents) -> Option<Box<dyn HttpStream>> {
    if request.header_value("user-agent").is_none() {
        request.set_header("User-Agent", &aylis_core::providers::http_user_agent());
    }
    let time = |ms: u32| (ms > 0).then(|| Duration::from_millis(u64::from(ms)));
    let open = time(request.timeout_ms);
    let agent: ureq::Agent = config(aylis_core::providers::system_roots()).timeout_resolve(open).timeout_connect(open).timeout_recv_response(open).timeout_per_read(time(idle_ms)).build().into();
    let closed = Arc::new(AtomicBool::new(false));
    let (reader, flag) = (agent.clone(), closed.clone());
    let spawned = std::thread::Builder::new().name("aylis-http-events".into()).spawn(move || {
        let reason = read_stream(&reader, request, idle_ms, &flag, &mut events).err().unwrap_or_default();
        if !flag.load(Ordering::Acquire) {
            events(HttpStreamEvent::Closed { reason });
        }
    });
    if let Err(e) = spawned {
        aylis_core::stderr_line!("HTTP: sem thread: {e}");
        return None;
    }
    Some(Box::new(NativeStream { agent: Some(agent), closed }))
}

fn read_stream(agent: &ureq::Agent, mut request: HttpRequest, idle_ms: u32, closed: &AtomicBool, events: &mut HttpStreamEvents) -> Result<(), String> {
    use std::io::Read;
    let (response, _) = follow(agent, &mut request, None).map_err(String::from)?;
    if closed.load(Ordering::Acquire) || !events(HttpStreamEvent::Open { status: response.status().as_u16(), headers: headers_of(&response) }) {
        return Ok(());
    }
    let mut body = response.into_body().into_reader();
    let mut buffer = vec![0; 16 * 1024];
    loop {
        match body.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                if closed.load(Ordering::Acquire) || !events(HttpStreamEvent::Data(buffer[..n].to_vec())) {
                    return Ok(());
                }
            }
            Err(e) => {
                return Err(match e.get_ref().and_then(|e| e.downcast_ref::<ureq::Error>()) {
                    Some(ureq::Error::Timeout(_)) => format!("HTTP: o servidor ficou {idle_ms} ms sem mandar nada"),
                    _ => format!("HTTP: {e}"),
                });
            }
        }
    }
}

fn headers_of(response: &ureq::http::Response<ureq::Body>) -> Vec<(String, String)> {
    response.headers().iter().map(|(k, v)| (k.as_str().to_ascii_lowercase(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect()
}

/// O verificador do sistema no Windows, no macOS e no Linux; no Android (lá ele exige o JNI) e
/// no iOS ficam as raízes embutidas.
fn root_certs(system_roots: bool) -> ureq::tls::RootCerts {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    if system_roots {
        return ureq::tls::RootCerts::PlatformVerifier;
    }
    let _ = system_roots;
    ureq::tls::RootCerts::WebPki
}

/// O pedido na thread de quem chama (o `http_blocking`), com um agente compartilhado (as
/// conexões abertas voltam para ele e servem ao próximo pedido).
pub(super) fn blocking(mut request: HttpRequest, resume: bool) -> Result<HttpResponse, HttpError> {
    static AGENTS: [OnceLock<ureq::Agent>; 2] = [OnceLock::new(), OnceLock::new()];
    if request.header_value("user-agent").is_none() {
        request.set_header("User-Agent", &aylis_core::providers::http_user_agent());
    }
    let system_roots = aylis_core::providers::system_roots();
    let agent = AGENTS[usize::from(system_roots)].get_or_init(|| agent(system_roots));
    run(agent, request, resume)
}

/// Põe o pedido na fila das threads de trabalho.
pub(super) fn send(mut request: HttpRequest, resume: bool, done: Done) {
    // Sem `User-Agent` no pedido nem no provedor: o do app (o nome e a versão do projeto).
    if request.header_value("user-agent").is_none() {
        request.set_header("User-Agent", &aylis_core::providers::http_user_agent());
    }
    let job = (request, resume, done);
    let (_, _, done) = match queue().lock() {
        Ok(q) => match q.send(job) {
            Ok(()) => return,
            Err(e) => e.0,
        },
        Err(_) => job,
    };
    done(Err(HttpError::new(HttpErrorKind::Other, "HTTP: sem threads de trabalho")));
}

/// O pedido, com os redirecionamentos e os limites. Com o `cancel`, numa thread e num agente só
/// dele: o cancelamento responde na hora e fecha esse agente (a conexão, sem mexer nos outros
/// pedidos). No Windows, fechar o socket não acorda a leitura parada noutra thread: ela termina
/// no próximo pedaço que chegar (e para ali) ou no prazo, e a resposta já foi descartada.
pub(crate) fn run(agent: &ureq::Agent, request: HttpRequest, resume: bool) -> Result<HttpResponse, HttpError> {
    let Some(cancel) = request.cancel.clone() else { return run_with(agent, request, resume) };
    if cancel.is_cancelled() {
        return Err(HttpError::cancelled());
    }
    let own = self::agent(aylis_core::providers::system_roots());
    let (tx, rx) = std::sync::mpsc::channel::<Result<HttpResponse, HttpError>>();
    let (closing, cancelled) = (own.clone(), tx.clone());
    cancel.on_cancel(move || {
        let _ = cancelled.send(Err(HttpError::cancelled()));
        closing.shutdown();
    });
    std::thread::Builder::new()
        .name("aylis-http-cancelable".into())
        .spawn(move || {
            let _ = tx.send(run_with(&own, request, resume));
        })
        .map_err(|e| HttpError::new(HttpErrorKind::Other, format!("HTTP: sem thread: {e}")))?;
    let result = rx.recv().unwrap_or_else(|_| Err(HttpError::cancelled()));
    if cancel.is_cancelled() {
        return Err(HttpError::cancelled());
    }
    result
}

/// O erro ao ler (ou ao gravar) o corpo; `path`: o arquivo que recebia.
fn body_error(e: &std::io::Error, request: &HttpRequest, path: Option<&std::path::Path>) -> HttpError {
    if e.kind() == std::io::ErrorKind::Interrupted {
        return HttpError::cancelled();
    }
    match (e.get_ref().and_then(|e| e.downcast_ref::<ureq::Error>()), path) {
        (Some(ureq::Error::BodyExceedsLimit(_)), _) => HttpError::too_large(request.response_limit()),
        (Some(other), _) => describe(other, request),
        (None, Some(path)) => HttpError::new(HttpErrorKind::File, format!("HTTP: {}: {e}", path.display())),
        (None, None) => HttpError::new(HttpErrorKind::Network, format!("HTTP: {e}")),
    }
}

/// O download que continua de onde parou (veja [`super::resume`]).
fn run_resuming(agent: &ureq::Agent, request: HttpRequest, path: &std::path::Path, deadline: Option<Instant>) -> Result<HttpResponse, HttpError> {
    let mut partial = Partial::open(path, request.url.trim())?;
    // O segundo pedido é o do começo, quando o servidor recusa a continuação.
    for _ in 0..2 {
        let mut request = request.clone();
        partial.ask(&mut request);
        let (response, url) = match follow(agent, &mut request, deadline) {
            Ok(r) => r,
            Err(e) => {
                partial.stop(true);
                return Err(e);
            }
        };
        let (status, headers) = (response.status().as_u16(), headers_of(&response));
        if !(200..300).contains(&status) && status != 416 {
            // Um erro do servidor não estraga o que já chegou.
            partial.stop(true);
            return finish_in_memory(response, &request, url);
        }
        if !partial.answered(status, &headers)? {
            continue;
        }
        if status == 416 {
            partial.stop(false);
            return finish_in_memory(response, &request, url);
        }
        let limit = request.response_limit();
        if partial.total.unwrap_or(partial.from()) > limit {
            partial.stop(false);
            return Err(HttpError::too_large(limit));
        }
        let mut progress = request.on_progress.clone().map(|sink| Progress { received: partial.from(), total: partial.total.unwrap_or(0), sink, last: None });
        let reader = response.into_body().into_with_config().limit(limit - partial.from()).reader();
        let mut body = Counted { inner: reader, progress: progress.as_mut(), cancel: request.cancel.clone() };
        if let Err(e) = copy(&mut body, partial.file()?, &request, path) {
            partial.stop(e.kind != HttpErrorKind::TooLarge);
            return Err(e);
        }
        drop(body);
        let file = partial.finish()?;
        if let Some(p) = &progress {
            p.finish();
        }
        return Ok(HttpResponse { status, headers, body: Vec::new(), url, file: Some(file) });
    }
    partial.stop(false);
    Err(HttpError::new(HttpErrorKind::Other, "HTTP: o servidor não aceitou mandar o arquivo do começo"))
}

/// Copia o corpo para o arquivo, separando a falha da rede da do disco.
fn copy(body: &mut impl std::io::Read, file: &mut std::fs::File, request: &HttpRequest, path: &std::path::Path) -> Result<(), HttpError> {
    use std::io::Write;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match body.read(&mut buffer).map_err(|e| body_error(&e, request, None))? {
            0 => return Ok(()),
            n => file.write_all(&buffer[..n]).map_err(|e| HttpError::new(HttpErrorKind::File, format!("HTTP: {}: {e}", path.display())))?,
        }
    }
}

/// O corpo inteiro na memória.
fn finish_in_memory(response: ureq::http::Response<ureq::Body>, request: &HttpRequest, url: String) -> Result<HttpResponse, HttpError> {
    use std::io::Read;
    let (status, headers) = (response.status().as_u16(), headers_of(&response));
    let mut progress = request.on_progress.clone().map(|sink| Progress::new(sink, &headers));
    let reader = response.into_body().into_with_config().limit(request.response_limit()).reader();
    let mut body = Vec::new();
    Counted { inner: reader, progress: progress.as_mut(), cancel: request.cancel.clone() }.read_to_end(&mut body).map_err(|e| body_error(&e, request, None))?;
    if let Some(p) = &progress {
        p.finish();
    }
    Ok(HttpResponse { status, headers, body, url, file: None })
}

fn run_with(agent: &ureq::Agent, mut request: HttpRequest, resume: bool) -> Result<HttpResponse, HttpError> {
    let deadline = (request.timeout_ms > 0).then(|| Instant::now() + Duration::from_millis(u64::from(request.timeout_ms)));
    if let Some(path) = request.save_to.clone().filter(|_| resume && Partial::accepts(&request)) {
        return run_resuming(agent, request, &path, deadline);
    }
    let (response, url) = follow(agent, &mut request, deadline)?;
    let status = response.status().as_u16();
    let Some(path) = request.save_to.as_deref().filter(|_| (200..300).contains(&status)) else { return finish_in_memory(response, &request, url) };
    let headers = headers_of(&response);
    let mut progress = request.on_progress.clone().map(|sink| Progress::new(sink, &headers));
    let reader = response.into_body().into_with_config().limit(request.response_limit()).reader();
    let mut body = Counted { inner: reader, progress: progress.as_mut(), cancel: request.cancel.clone() };
    save(&mut body, path).map_err(|e| body_error(&e, &request, Some(path)))?;
    drop(body);
    if let Some(p) = &progress {
        p.finish();
    }
    Ok(HttpResponse { status, headers, body: Vec::new(), url, file: Some(path.to_path_buf()) })
}

/// O progresso de uma resposta: juntado (no máximo um aviso a cada 100 ms) e um no fim.
struct Progress {
    sink: HttpOnProgress,
    received: u64,
    /// O `content-length` (0: sem ele, ou com o corpo comprimido, que chega maior que ele).
    total: u64,
    last: Option<Instant>,
}

impl Progress {
    const EVERY: Duration = Duration::from_millis(100);

    fn new(sink: HttpOnProgress, headers: &[(String, String)]) -> Self {
        let header = |name: &str| headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim());
        let compressed = header("content-encoding").is_some_and(|e| !e.is_empty() && !e.eq_ignore_ascii_case("identity"));
        let total = if compressed { 0 } else { header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0) };
        Self { sink, received: 0, total, last: None }
    }

    fn add(&mut self, n: usize) {
        self.received += n as u64;
        if self.last.is_none_or(|t| t.elapsed() >= Self::EVERY) {
            self.last = Some(Instant::now());
            self.sink.call(self.received, self.total);
        }
    }

    /// O aviso do fim: recebidos = total (sem o tamanho, o total vira o que chegou).
    fn finish(&self) {
        self.sink.call(self.received, self.received);
    }
}

/// Um leitor que conta o que passa por ele e para no cancelamento.
struct Counted<'a, R> {
    inner: R,
    progress: Option<&'a mut Progress>,
    cancel: Option<aylis_core::providers::HttpCancel>,
}

impl<R: std::io::Read> std::io::Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.as_ref().is_some_and(|c| c.is_cancelled()) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, aylis_core::providers::HTTP_CANCELLED));
        }
        let n = self.inner.read(buf)?;
        if let Some(p) = self.progress.as_deref_mut().filter(|_| n > 0) {
            p.add(n);
        }
        Ok(n)
    }
}

/// Manda e segue os redirecionamentos, conferindo cada endereço: a resposta (o corpo ainda por
/// ler) e o endereço final.
fn follow(agent: &ureq::Agent, request: &mut HttpRequest, deadline: Option<Instant>) -> Result<(ureq::http::Response<ureq::Body>, String), HttpError> {
    let mut url = request.url.trim().to_string();
    let mut redirects = 0;
    loop {
        request.check_url(&url).map_err(HttpError::invalid)?;
        let proxy = super::proxy::proxy_for(request, &url).map_err(HttpError::invalid)?;
        let remaining = match deadline {
            Some(d) => {
                let left = d.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(HttpError::new(HttpErrorKind::Timeout, format!("HTTP: prazo esgotado ({} ms)", request.timeout_ms)));
                }
                Some(left)
            }
            None => None,
        };
        let mut builder = ureq::http::Request::builder().method(request.method.as_str()).uri(url.as_str());
        for (k, v) in &request.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        // O prazo de conectar (achar o endereço e abrir a conexão, com o TLS), dentro do total.
        let connect = (request.connect_timeout_ms > 0).then(|| Duration::from_millis(u64::from(request.connect_timeout_ms)));
        let response = if request.body.is_empty() {
            let r = builder.body(()).map_err(|e| HttpError::invalid(format!("HTTP: pedido inválido: {e}")))?;
            agent.run(agent.configure_request(r).timeout_global(remaining).timeout_resolve(connect).timeout_connect(connect).proxy(proxy.clone()).build())
        } else {
            let r = builder.body(request.body.clone()).map_err(|e| HttpError::invalid(format!("HTTP: pedido inválido: {e}")))?;
            agent.run(agent.configure_request(r).timeout_global(remaining).timeout_resolve(connect).timeout_connect(connect).proxy(proxy.clone()).build())
        }
        .map_err(|e| describe(&e, request))?;
        let status = response.status().as_u16();
        let location = response.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string);
        if (300..400).contains(&status) && status != 304 && redirects < request.max_redirects {
            if let Some(location) = location {
                redirects += 1;
                let next = join(&url, &location);
                if url.to_ascii_lowercase().starts_with("https:") && next.to_ascii_lowercase().starts_with("http:") && !request.allow_http {
                    return Err(HttpError::invalid(format!("HTTP: redirecionamento de https para http recusado ({next})")));
                }
                if aylis_core::providers::url_host(&next) != aylis_core::providers::url_host(&url) {
                    // Outro host não recebe as credenciais deste.
                    request.headers.retain(|(k, _)| !matches!(k.to_ascii_lowercase().as_str(), "authorization" | "cookie" | "proxy-authorization"));
                }
                if status == 303 || (matches!(status, 301 | 302) && request.method == "POST") {
                    // Como os navegadores: o 303 (e o 301/302 de um POST) segue com GET, sem corpo.
                    request.method = "GET".into();
                    request.body.clear();
                    request.headers.retain(|(k, _)| !matches!(k.to_ascii_lowercase().as_str(), "content-type" | "content-length"));
                }
                url = next;
                continue;
            }
        }
        return Ok((response, url));
    }
}

/// Grava `body` em `path`, aos poucos: primeiro num `.part` ao lado, e o nome certo só no fim
/// (uma queda no meio não deixa um arquivo pela metade nem estraga o que havia).
pub(super) fn save(body: &mut dyn std::io::Read, path: &std::path::Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    // Um nome por pedido: dois para o mesmo arquivo não escrevem um no outro.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{}.part", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let part = path.with_file_name(name);
    let written = std::fs::File::create(&part).and_then(|mut f| {
        std::io::copy(body, &mut f)?;
        f.sync_all()
    });
    written.and_then(|()| std::fs::rename(&part, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

fn describe(e: &ureq::Error, request: &HttpRequest) -> HttpError {
    use ureq::Error as E;
    let kind = match e {
        E::Timeout(_) => HttpErrorKind::Timeout,
        E::Tls(_) | E::Pem(_) | E::Rustls(_) | E::TlsRequired => HttpErrorKind::Tls,
        // O rustls entrega a recusa do certificado como dados inválidos da conexão.
        E::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => HttpErrorKind::Tls,
        E::Io(e) if e.kind() == std::io::ErrorKind::TimedOut => HttpErrorKind::Timeout,
        E::Io(_) | E::HostNotFound | E::ConnectionFailed | E::ConnectProxyFailed(_) => HttpErrorKind::Network,
        E::Http(_) | E::BadUri(_) | E::InvalidProxyUrl | E::RequireHttpsOnly(_) => HttpErrorKind::Invalid,
        E::BodyExceedsLimit(_) => HttpErrorKind::TooLarge,
        _ => HttpErrorKind::Other,
    };
    HttpError::new(kind, match e {
        ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) if request.connect_timeout_ms > 0 => format!("HTTP: não conectou no prazo ({} ms)", request.connect_timeout_ms),
        ureq::Error::Timeout(_) => format!("HTTP: prazo esgotado ({} ms)", request.timeout_ms),
        other => format!("HTTP: {other}"),
    })
}

/// O endereço de um `Location` (absoluto, do mesmo host ou relativo ao caminho atual).
pub(crate) fn join(base: &str, location: &str) -> String {
    let location = location.trim();
    if location.contains("://") {
        return location.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(net) = location.strip_prefix("//") {
        return format!("{scheme}://{net}");
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(authority_end);
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{scheme}://{authority}{dir}{location}")
}

#[cfg(test)]
mod tests {
    use super::join;

    /// Com as raízes do sistema ligadas, o pedido chega ao TLS sem pânico (o `ureq` sem o
    /// verificador da plataforma entra em pânico ao montar o TLS), e a falha volta como erro.
    #[test]
    fn the_system_roots_switch_picks_the_platform_verifier() {
        let embedded = super::agent(false);
        assert!(matches!(embedded.config().tls_config().root_certs(), ureq::tls::RootCerts::WebPki));
        let system = super::agent(true);
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        assert!(matches!(system.config().tls_config().root_certs(), ureq::tls::RootCerts::PlatformVerifier));
        // Um servidor que aceita a conexão e fecha: o TLS é montado e o aperto de mão falha.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || drop(listener.accept()));
        let request = aylis_core::providers::HttpRequest::get(format!("https://127.0.0.1:{port}/"));
        let result = super::run(&system, request, false);
        assert!(result.is_err(), "{:?}", result.map(|r| r.status));
        let _ = server.join();
    }

    #[test]
    fn location_joins_like_a_browser() {
        assert_eq!(join("https://a.com/x/y?q=1", "https://b.com/z"), "https://b.com/z");
        assert_eq!(join("https://a.com/x/y?q=1", "/z"), "https://a.com/z");
        assert_eq!(join("https://a.com/x/y?q=1", "z"), "https://a.com/x/z");
        assert_eq!(join("https://a.com", "z"), "https://a.com/z");
        assert_eq!(join("http://a.com:8080/x/", "//c.com/w"), "http://c.com/w");
    }
}
