//! O WebSocket do Aylis fora do navegador: o `tungstenite` com rustls (as raízes do Mozilla
//! embutidas, sem OpenSSL), uma thread por conexão e outra que só espera o soquete ter dados. O
//! `tungstenite` não lê e escreve ao mesmo tempo no mesmo soquete com TLS: a thread da conexão
//! dorme na fila dela, onde chegam o que a tela manda e o aviso de que há o que ler. Parada, a
//! conexão não gasta nada (antes ela acordava a cada 50 ms, o que pesava na bateria do celular), e
//! a mensagem do app sai na hora. As threads acabam quando a conexão fecha.

use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use aylis_core::providers::{WebSocketConnection, WebSocketEvent, WebSocketEvents, WebSocketRequest};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::frame::CloseFrame;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Connector, Error, Message, WebSocket};

/// O prazo da espera por dados. Ela acaba ao fechar o soquete; o prazo é a garantia.
const WATCH: Duration = Duration::from_secs(60);
/// Quanto esperar a resposta do servidor depois de pedir o fechamento.
const CLOSE_WAIT: Duration = Duration::from_secs(5);

enum Out {
    Text(String),
    Binary(Vec<u8>),
    Close(u16, String),
    /// O componente foi liberado: fecha sem avisar ninguém.
    Gone,
    /// O soquete tem dados (ou acabou); quem espera só volta a olhar depois da leitura.
    Readable,
}

struct NativeWs {
    tx: Sender<Out>,
}

impl WebSocketConnection for NativeWs {
    fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.tx.send(Out::Text(text.to_string())).map_err(|_| "WebSocket: a conexão fechou".to_string())
    }

    fn send_binary(&mut self, data: &[u8]) -> Result<(), String> {
        self.tx.send(Out::Binary(data.to_vec())).map_err(|_| "WebSocket: a conexão fechou".to_string())
    }

    fn close(&mut self, code: u16, reason: &str) {
        let _ = self.tx.send(Out::Close(code, reason.to_string()));
    }
}

impl Drop for NativeWs {
    fn drop(&mut self) {
        let _ = self.tx.send(Out::Gone);
    }
}

pub(super) fn connect(request: WebSocketRequest, mut events: WebSocketEvents) -> Box<dyn WebSocketConnection> {
    let (tx, rx) = channel();
    let wake = tx.clone();
    let spawned = std::thread::Builder::new().name("aylis-websocket".into()).spawn(move || run(&request, wake, &rx, &mut events));
    if let Err(e) = spawned {
        // A thread não nasceu: os eventos (que foram com ela) não chegam; a conexão fica morta.
        aylis_core::stderr_line!("WebSocket: sem thread: {e}");
    }
    Box::new(NativeWs { tx })
}

fn tls() -> Result<Arc<rustls::ClientConfig>, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn tcp(socket: &mut Socket) -> &mut TcpStream {
    match socket.get_mut() {
        MaybeTlsStream::Rustls(s) => s.get_mut(),
        MaybeTlsStream::Plain(s) => s,
        _ => unreachable!("só há TCP puro e rustls"),
    }
}

/// Abre: o TCP com prazo, o TLS e o aperto de mão do WebSocket.
fn open(request: &WebSocketRequest) -> Result<(Socket, String), String> {
    let mut req = request.url.as_str().into_client_request().map_err(|e| format!("WebSocket: endereço inválido: {e}"))?;
    let uri = req.uri().clone();
    let host = uri.host().ok_or("WebSocket: endereço sem host")?.trim_start_matches('[').trim_end_matches(']').to_string();
    let secure = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    for (k, v) in &request.headers {
        let name = tungstenite::http::HeaderName::from_bytes(k.as_bytes()).map_err(|e| format!("WebSocket: cabeçalho '{k}': {e}"))?;
        let value = tungstenite::http::HeaderValue::from_str(v).map_err(|e| format!("WebSocket: cabeçalho '{k}': {e}"))?;
        req.headers_mut().insert(name, value);
    }
    if !request.protocols.is_empty() {
        let value = tungstenite::http::HeaderValue::from_str(&request.protocols.join(", ")).map_err(|e| format!("WebSocket: subprotocolo: {e}"))?;
        req.headers_mut().insert("Sec-WebSocket-Protocol", value);
    }
    let timeout = (request.connect_timeout_ms > 0).then(|| Duration::from_millis(u64::from(request.connect_timeout_ms)));
    let addrs: Vec<_> = (host.as_str(), port).to_socket_addrs().map_err(|e| format!("WebSocket: {host}: {e}"))?.collect();
    let mut last = format!("WebSocket: {host}: sem endereço");
    let mut stream = None;
    for addr in addrs {
        let attempt = match timeout {
            Some(t) => TcpStream::connect_timeout(&addr, t),
            None => TcpStream::connect(addr),
        };
        match attempt {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = format!("WebSocket: {host}:{port}: {e}"),
        }
    }
    let stream = stream.ok_or(last)?;
    let _ = stream.set_nodelay(true);
    // O aperto de mão inteiro (TLS e HTTP) dentro do prazo de abrir.
    stream.set_read_timeout(timeout).map_err(|e| e.to_string())?;
    stream.set_write_timeout(timeout).map_err(|e| e.to_string())?;
    let limit = usize::try_from(request.message_limit()).unwrap_or(usize::MAX);
    let config = WebSocketConfig::default().max_message_size(Some(limit)).max_frame_size(Some(limit));
    let connector = if secure { Connector::Rustls(tls()?) } else { Connector::Plain };
    let (mut socket, response) = tungstenite::client_tls_with_config(req, stream, Some(config), Some(connector)).map_err(|e| match e {
        tungstenite::HandshakeError::Interrupted(_) => "WebSocket: prazo esgotado ao abrir".to_string(),
        tungstenite::HandshakeError::Failure(Error::Io(io)) if matches!(io.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => "WebSocket: prazo esgotado ao abrir".to_string(),
        tungstenite::HandshakeError::Failure(e) => format!("WebSocket: {e}"),
    })?;
    let protocol = response.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let tcp = tcp(&mut socket);
    tcp.set_read_timeout(Some(WATCH)).map_err(|e| e.to_string())?;
    tcp.set_write_timeout(Some(Duration::from_secs(30))).map_err(|e| e.to_string())?;
    Ok((socket, protocol))
}

/// Espera o soquete ter dados, sem tirá-los, e avisa. Só olha de novo com o `next` (a leitura acabou): o
/// modo sem espera da leitura vale para as duas pontas do soquete. Acaba com a thread da conexão.
fn watch(stream: &TcpStream, wake: &Sender<Out>, next: &Receiver<()>) {
    while next.recv().is_ok() {
        while let Err(e) = stream.peek(&mut [0]) {
            if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) {
                break;
            }
        }
        if wake.send(Out::Readable).is_err() {
            return;
        }
    }
}

/// Fecha o soquete ao sair, seja qual for o motivo: é o que solta quem espera os dados.
struct Shut(TcpStream);

impl Drop for Shut {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

fn run(request: &WebSocketRequest, wake: Sender<Out>, rx: &Receiver<Out>, events: &mut WebSocketEvents) {
    let opened = open(request).and_then(|(mut socket, protocol)| {
        let (watched, shut) = tcp(&mut socket).try_clone().and_then(|a| Ok((a, tcp(&mut socket).try_clone()?))).map_err(|e| format!("WebSocket: {e}"))?;
        let (next, ready) = channel();
        std::thread::Builder::new().name("aylis-websocket-wait".into()).spawn(move || watch(&watched, &wake, &ready)).map_err(|e| format!("WebSocket: sem thread: {e}"))?;
        Ok((socket, protocol, next, Shut(shut)))
    });
    let (mut socket, protocol, next, _shut) = match opened {
        Ok(s) => s,
        Err(e) => {
            events(WebSocketEvent::Error(e.clone()));
            events(WebSocketEvent::Closed { code: 1006, reason: e });
            return;
        }
    };
    events(WebSocketEvent::Open { protocol });
    let mut close: Option<(u16, String)> = None;
    // Quando desistir da resposta do servidor ao fechamento (`None`: não está fechando).
    let mut closing: Option<Instant> = None;
    // A primeira volta lê sem esperar: o aperto de mão pode ter trazido a primeira mensagem junto.
    let mut first = true;
    loop {
        if !std::mem::take(&mut first) {
            let out = match closing {
                Some(until) => rx.recv_timeout(until.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let bye = |socket: &mut Socket, code: CloseCode, reason: String| {
                let _ = socket.close(Some(CloseFrame { code, reason: reason.into() }));
                let _ = socket.flush();
                Some(Instant::now() + CLOSE_WAIT)
            };
            match out {
                Ok(Out::Readable) => {}
                Ok(Out::Text(t)) => {
                    let _ = socket.send(Message::text(t));
                    continue;
                }
                Ok(Out::Binary(b)) => {
                    let _ = socket.send(Message::binary(b));
                    continue;
                }
                Ok(Out::Close(code, reason)) => {
                    if closing.is_none() {
                        closing = bye(&mut socket, CloseCode::from(code), reason);
                    }
                    continue;
                }
                Ok(Out::Gone) => {
                    if closing.is_none() {
                        closing = bye(&mut socket, CloseCode::Away, String::new());
                    }
                    continue;
                }
                // O servidor não respondeu ao fechamento.
                Err(_) => {
                    let (code, reason) = close.unwrap_or((1000, String::new()));
                    events(WebSocketEvent::Closed { code, reason });
                    return;
                }
            }
        }
        // Tudo o que já chegou, sem esperar pelo resto.
        let _ = tcp(&mut socket).set_nonblocking(true);
        let end = read_all(&mut socket, events, &mut close);
        let _ = tcp(&mut socket).set_nonblocking(false);
        let Some(end) = end else {
            // O pong do ping, a resposta ao fechamento.
            let _ = socket.flush();
            let _ = next.send(());
            continue;
        };
        match end {
            Error::ConnectionClosed | Error::AlreadyClosed => {
                let (code, reason) = close.unwrap_or((if closing.is_some() { 1000 } else { 1005 }, String::new()));
                events(WebSocketEvent::Closed { code, reason });
                return;
            }
            Error::Capacity(e) => {
                let reason = format!("mensagem maior que o limite: {e}");
                events(WebSocketEvent::Error(format!("WebSocket: {reason}")));
                let _ = socket.close(Some(CloseFrame { code: CloseCode::Size, reason: "".into() }));
                let _ = socket.flush();
                events(WebSocketEvent::Closed { code: 1009, reason });
                return;
            }
            e => {
                let reason = e.to_string();
                if closing.is_none() {
                    events(WebSocketEvent::Error(format!("WebSocket: {reason}")));
                }
                let (code, reason) = close.unwrap_or((1006, reason));
                events(WebSocketEvent::Closed { code, reason });
                return;
            }
        }
    }
}

/// Lê até não haver mais nada; o erro que acabou com a conexão, se acabou.
fn read_all(socket: &mut Socket, events: &mut WebSocketEvents, close: &mut Option<(u16, String)>) -> Option<Error> {
    loop {
        match socket.read() {
            Ok(Message::Text(t)) => events(WebSocketEvent::Text(t.to_string())),
            Ok(Message::Binary(b)) => events(WebSocketEvent::Binary(b.to_vec())),
            Ok(Message::Close(Some(f))) => *close = Some((u16::from(f.code), f.reason.to_string())),
            Ok(_) => {}
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return None,
            Err(e) => return Some(e),
        }
    }
}
