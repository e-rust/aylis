//! O [`EventStreamClient`]: lê os eventos que um servidor manda aos poucos por HTTP (SSE, o
//! `text/event-stream`), com reconexão. É o par de leitura do `WebSocketClient`: a conexão só
//! recebe, e o que o app manda vai em pedidos comuns, pelo `HttpClient`.

use aylis_core::prop::PropKind;
use aylis_core::providers::{HttpRequest, HttpStream, HttpStreamEvent, HttpStreamEvents, Provided};
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, EventValue, MethodInfo, PropValue, RecordInfo, Ui, properties};
use serde::{Deserialize, Serialize};

use super::{HTTP_HEADER, HttpClient, backoff_ms, check_headers, from_event, parse_headers, to_json};

/// Um evento que chegou.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerEvent {
    /// O nome do evento (`message` quando o servidor não dá um).
    pub event: String,
    pub data: String,
    /// O último `id` que o servidor mandou (vazio se ele não usa).
    pub id: String,
}

/// O registro do [`ServerEvent`] no acesso tipado.
pub const SERVER_EVENT: RecordInfo = RecordInfo { name: "ServerEvent", fields: &[("event", PropKind::String), ("data", PropKind::String), ("id", PropKind::String)] };

impl EventValue for ServerEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&SERVER_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

/// O fim de uma conexão do [`EventStreamClient`] (o `on_close`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventStreamClose {
    /// O status HTTP (401: falta entrar, ou o token venceu; 0: o servidor não respondeu).
    pub status: i64,
    pub reason: String,
    pub reconnecting: bool,
    /// Daqui a quanto tenta, em milissegundos (0 sem reconexão).
    pub retry_ms: i64,
}

/// O registro do [`EventStreamClose`] no acesso tipado.
pub const EVENT_STREAM_CLOSE: RecordInfo = RecordInfo {
    name: "EventStreamClose",
    fields: &[("status", PropKind::Int), ("reason", PropKind::String), ("reconnecting", PropKind::Bool), ("retry_ms", PropKind::Int)],
};

impl EventValue for EventStreamClose {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(PropKind::Record(&EVENT_STREAM_CLOSE));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

// ---------------------------------------------------------------------------
// O formato

#[derive(Debug, PartialEq)]
enum Parsed {
    Event(ServerEvent),
    /// O servidor diz quanto esperar antes de reconectar, em milissegundos.
    Retry(u64),
}

/// Separa os eventos dos bytes que chegam (um pedaço pode trazer meio evento ou vários).
#[derive(Default)]
struct Parser {
    line: Vec<u8>,
    /// A linha anterior acabou em `\r`: um `\n` agora é o resto do mesmo fim de linha.
    after_cr: bool,
    /// Já passou a primeira linha (só nela pode haver um BOM).
    started: bool,
    event: String,
    data: String,
    id: String,
}

impl Parser {
    /// Erro: um evento passou de `limit` bytes.
    fn feed(&mut self, bytes: &[u8], limit: usize, out: &mut Vec<Parsed>) -> Result<(), String> {
        for part in bytes.split_inclusive(|b| matches!(b, b'\r' | b'\n')) {
            let (end, text) = match part {
                [text @ .., end @ (b'\r' | b'\n')] => (Some(*end), text),
                text => (None, text),
            };
            if std::mem::take(&mut self.after_cr) && text.is_empty() && end == Some(b'\n') {
                continue;
            }
            if self.line.len() + self.data.len() + text.len() > limit {
                return Err(format!("evento maior que o limite ({limit} bytes)"));
            }
            self.line.extend_from_slice(text);
            if let Some(end) = end {
                self.after_cr = end == b'\r';
                let line = std::mem::take(&mut self.line);
                self.take_line(&line, out);
            }
        }
        Ok(())
    }

    fn take_line(&mut self, line: &[u8], out: &mut Vec<Parsed>) {
        let line = if std::mem::replace(&mut self.started, true) { line } else { line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line) };
        let line = String::from_utf8_lossy(line);
        if line.is_empty() {
            let event = std::mem::take(&mut self.event);
            let mut data = std::mem::take(&mut self.data);
            // Sem nenhuma linha `data`, não é um evento.
            if data.pop().is_some() {
                out.push(Parsed::Event(ServerEvent { event: if event.is_empty() { "message".into() } else { event }, data, id: self.id.clone() }));
            }
            return;
        }
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.event = value.to_string(),
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
            }
            "id" if !value.contains('\0') => self.id = value.to_string(),
            "retry" if value.bytes().all(|b| b.is_ascii_digit()) => out.extend(value.parse().ok().map(Parsed::Retry)),
            // Um comentário (`:`, que mantém a conexão viva) ou um campo que o formato não tem.
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// A conexão

/// O que vai da conexão para a tela.
enum Arrived {
    Open,
    Items(Vec<Parsed>),
    Closed { status: u16, reason: String, retry: bool },
}

/// Transforma a resposta do provedor no que a tela recebe. `false` pede para o provedor parar.
fn reader(limit: usize, last_id: String, mut arrived: impl FnMut(Arrived) + Send + 'static) -> HttpStreamEvents {
    let mut parser = Parser { id: last_id, ..Default::default() };
    let mut status = 0;
    let mut done = false;
    Box::new(move |event| {
        if done {
            return false;
        }
        match event {
            HttpStreamEvent::Open { status: got, headers } => {
                status = got;
                let kind = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-type")).map_or("", |(_, v)| v.as_str());
                let (reason, retry) = if got == 204 {
                    // O jeito de o servidor dizer "não volte".
                    ("o servidor encerrou os eventos".to_string(), false)
                } else if !(200..300).contains(&got) {
                    // Com a mesma credencial e o mesmo endereço, um 4xx se repetiria.
                    (format!("HTTP {got}"), got >= 500 || matches!(got, 408 | 425 | 429))
                } else if !kind.trim().to_ascii_lowercase().starts_with("text/event-stream") {
                    (format!("a resposta não é uma lista de eventos (text/event-stream), e sim \"{kind}\""), false)
                } else {
                    arrived(Arrived::Open);
                    return true;
                };
                done = true;
                arrived(Arrived::Closed { status, reason, retry });
            }
            HttpStreamEvent::Data(bytes) => {
                let mut items = Vec::new();
                let fed = parser.feed(&bytes, limit, &mut items);
                if !items.is_empty() {
                    arrived(Arrived::Items(items));
                }
                if let Err(reason) = fed {
                    done = true;
                    arrived(Arrived::Closed { status, reason, retry: false });
                }
            }
            HttpStreamEvent::Closed { reason } => {
                done = true;
                arrived(Arrived::Closed { status, reason, retry: true });
            }
        }
        !done
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    /// Parado (ou desligado pelo app).
    #[default]
    Idle,
    Connecting,
    Open,
    /// Esperando para reconectar.
    Waiting,
    /// Acabou sem reconectar (o endereço, a credencial): só uma propriedade nova ou o `connect`
    /// tentam de novo.
    Stopped,
}

/// Uma conexão de eventos do servidor (SSE, componente não visual), com reconexão. `url` é o
/// endereço; com o `http_client`, ele pode ser só o caminho, e a conexão usa o `base_url`, os
/// cabeçalhos (a credencial) e o provedor daquele `HttpClient`, relidos a cada reconexão.
///
/// Caiu sem o app pedir: com `auto_reconnect`, tenta de novo depois de `reconnect_delay` (ou do
/// tempo que o servidor mandou no `retry`), dobrando a espera a cada falha até
/// `reconnect_max_delay`, e diz ao servidor o último evento que recebeu (`Last-Event-ID`). Uma
/// recusa (401, 403, 404...) não se repete sozinha: entre de novo e chame o `connect`.
///
/// Eventos, na thread da tela: `on_open`, `on_event` (um [`ServerEvent`]), `on_close` (um
/// [`EventStreamClose`]) e `on_error` (o texto da falha, antes do `on_close`).
pub struct EventStreamClient {
    /// O endereço dos eventos; com o `http_client`, pode ser só o caminho.
    pub url: String,
    /// O `HttpClient` de onde vêm o começo do endereço, a credencial e o provedor.
    pub http_client: Option<ComponentId>,
    /// Outros cabeçalhos (a lista de `{name, value}`); vencem os do `http_client`.
    pub headers: String,
    /// Conecta (fora do designer); desligado, fecha.
    pub active: bool,
    /// Reconecta sozinho quando a conexão cai.
    pub auto_reconnect: bool,
    /// A primeira espera para reconectar, em milissegundos.
    pub reconnect_delay: u32,
    /// A maior espera para reconectar, em milissegundos.
    pub reconnect_max_delay: u32,
    /// O prazo para o servidor responder, em milissegundos (0: sem prazo).
    pub connect_timeout: u32,
    /// Sem chegar nada por este tempo, a conexão é dada como perdida, em milissegundos (0:
    /// espera para sempre). Os servidores mandam um sinal de vida a cada 15 a 30 segundos.
    pub idle_timeout: u32,
    /// O maior evento aceito, em bytes (acima disso a conexão fecha).
    pub max_message_size: u32,
    /// Aceita `http://` sem TLS para fora deste computador (o `http_client` também pode aceitar).
    pub allow_http: bool,
    /// O `id` do último evento recebido. Guarde-o para continuar de onde parou em outra execução.
    pub last_event_id: String,
    stream: Option<Box<dyn HttpStream>>,
    state: State,
    /// A conexão atual (o que chega de uma antiga é descartado).
    generation: u64,
    /// Falhas seguidas (a espera dobra a cada uma).
    failures: u32,
    retry: Option<u64>,
    /// A espera que o servidor pediu.
    server_delay: Option<u64>,
}

impl Default for EventStreamClient {
    fn default() -> Self {
        Self {
            url: String::new(),
            http_client: None,
            headers: String::new(),
            active: false,
            auto_reconnect: true,
            reconnect_delay: 1_000,
            reconnect_max_delay: 30_000,
            connect_timeout: 10_000,
            idle_timeout: 90_000,
            max_message_size: 1024 * 1024,
            allow_http: false,
            last_event_id: String::new(),
            stream: None,
            state: State::Idle,
            generation: 0,
            failures: 0,
            retry: None,
            server_delay: None,
        }
    }
}

impl EventStreamClient {
    /// A conexão está aberta.
    pub fn connected(&self) -> bool {
        self.state == State::Open
    }

    fn set_connected(&mut self, _: bool) {}

    /// O pedido, com o que vem do `http_client`, e o provedor dele.
    fn request(&self, ui: &Ui) -> (HttpRequest, Option<ComponentId>) {
        let mut request = HttpRequest::get(self.url.trim());
        for (name, value) in parse_headers(&self.headers) {
            request.set_header(&name, value);
        }
        request.set_header("Accept", "text/event-stream");
        request.set_header("Cache-Control", "no-cache");
        if !self.last_event_id.is_empty() {
            request.set_header("Last-Event-ID", &self.last_event_id);
        }
        let mut provider = None;
        if let Some(http) = self.http_client.and_then(|h| ui.get::<HttpClient>(h)) {
            request = http.prepare(request);
            provider = http.provider;
        }
        request.allow_http |= self.allow_http;
        request.timeout_ms = self.connect_timeout;
        (request, provider)
    }

    /// Abre (fecha a anterior, se houver), com o componente fora do `Ui` (dentro dos métodos dele).
    fn open(&mut self, ui: &mut Ui, id: ComponentId) {
        self.stop(ui);
        self.state = State::Connecting;
        let (request, provider) = self.request(ui);
        let (generation, poster) = (self.generation, ui.poster());
        if let Err(reason) = request.check_url(&request.url).and_then(|()| check_headers(&request.headers)) {
            // A configuração: esperar não muda nada.
            return poster.post_to(id, move |ui| arrived(ui, id, generation, Arrived::Closed { status: 0, reason, retry: false }));
        }
        let events = reader(self.max_message_size.max(1) as usize, self.last_event_id.clone(), move |what| {
            poster.post_to(id, move |ui| arrived(ui, id, generation, what));
        });
        self.stream = match provider.and_then(|p| ui.provided(p)) {
            Some(Provided::Http(p)) => p.stream(request, self.idle_timeout, events),
            _ => super::default_stream(request, self.idle_timeout, events),
        };
    }

    /// Solta a conexão e o timer, sem avisar.
    fn stop(&mut self, ui: &mut Ui) {
        if let Some(t) = self.retry.take() {
            ui.clear_timeout(t);
        }
        // O que ainda estiver a caminho é da conexão antiga.
        self.generation += 1;
        self.stream = None;
        self.state = State::Idle;
    }

    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            return;
        }
        if !self.active {
            self.stop(ctx.ui);
        } else if matches!(self.state, State::Idle | State::Stopped) {
            self.open(ctx.ui, ctx.id);
        }
    }
}

/// O que chegou da conexão `generation`, na thread da tela.
fn arrived(ui: &mut Ui, id: ComponentId, generation: u64, what: Arrived) {
    // Um handler pode desligar, religar ou liberar o componente no meio do caminho.
    fn current(ui: &mut Ui, id: ComponentId, generation: u64) -> Option<&mut EventStreamClient> {
        ui.get_mut::<EventStreamClient>(id).filter(|c| c.generation == generation)
    }
    let Some(client) = current(ui, id, generation) else { return };
    match what {
        Arrived::Open => {
            client.state = State::Open;
            client.failures = 0;
            ui.fire(id, "on_open", &EventArgs::None);
        }
        Arrived::Items(items) => {
            for item in items {
                let Some(client) = current(ui, id, generation) else { return };
                match item {
                    Parsed::Retry(ms) => client.server_delay = Some(ms),
                    Parsed::Event(event) => {
                        client.last_event_id.clone_from(&event.id);
                        ui.fire(id, "on_event", &EventArgs::Text(to_json(&event)));
                    }
                }
            }
        }
        Arrived::Closed { status, reason, retry } => {
            client.stream = None;
            let reconnecting = retry && client.active && client.auto_reconnect;
            let mut retry_ms = 0;
            if reconnecting {
                if client.state != State::Open {
                    client.failures = client.failures.saturating_add(1);
                }
                let first = client.server_delay.unwrap_or(u64::from(client.reconnect_delay));
                retry_ms = backoff_ms(first, u64::from(client.reconnect_max_delay), client.failures);
                client.state = State::Waiting;
                let timer = ui.set_timeout(retry_ms, move |ui| {
                    if current(ui, id, generation).is_some_and(|c| c.state == State::Waiting) {
                        // Pelo `invoke`, que tira o componente do `Ui` enquanto abre.
                        let _ = ui.invoke(id, "reconnect", &[]);
                    }
                });
                if let Some(c) = current(ui, id, generation) {
                    c.retry = Some(timer);
                }
            } else {
                client.state = State::Stopped;
                client.failures = 0;
            }
            if !reason.is_empty() {
                ui.fire(id, "on_error", &EventArgs::Text(reason.clone()));
            }
            if current(ui, id, generation).is_some() {
                let close = EventStreamClose { status: i64::from(status), reason, reconnecting, retry_ms: i64::try_from(retry_ms).unwrap_or(i64::MAX) };
                ui.fire(id, "on_close", &EventArgs::Text(to_json(&close)));
            }
        }
    }
}

impl Component for EventStreamClient {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "EventStreamClient"
    }

    properties! {
        url: String => "Behavior",
        http_client: Option<ComponentId> => "Behavior",
        headers: String as RecordList(&HTTP_HEADER) => "Behavior",
        active: bool => "Behavior",
        auto_reconnect: bool => "Behavior",
        reconnect_delay: u32 as Duration => "Behavior",
        reconnect_max_delay: u32 as Duration => "Behavior",
        connect_timeout: u32 as Duration => "Behavior",
        idle_timeout: u32 as Duration => "Behavior",
        max_message_size: u32 => "Behavior",
        allow_http: bool => "Behavior",
        last_event_id: String => "Behavior";
        events: on_open: (), on_event: ServerEvent, on_close: EventStreamClose, on_error: String;
        computed: connected: bool => connected / set_connected
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_event")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("connect", &[], None), MethodInfo::new("disconnect", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "connect" => {
                self.active = true;
                self.failures = 0;
                if !ctx.ui.design_mode() {
                    self.open(ctx.ui, ctx.id);
                }
            }
            // Da própria espera: a contagem de falhas continua.
            "reconnect" if self.active => self.open(ctx.ui, ctx.id),
            "disconnect" => {
                self.active = false;
                self.stop(ctx.ui);
            }
            _ => return Err(format!("EventStreamClient não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "url" | "http_client" | "headers" | "allow_http" | "max_message_size" if self.active && self.state != State::Idle && !ctx.ui.design_mode() => {
                // Religa com a configuração nova.
                self.failures = 0;
                self.open(ctx.ui, ctx.id);
            }
            "active" => {
                self.failures = 0;
                self.sync(ctx);
            }
            _ => {}
        }
    }
}

impl aylis_core::Timed for EventStreamClient {
    // Carregado de um form com `active` ligado, conecta na primeira volta do timer (o `load` não
    // passa pelo `property_changed`); depois o timer para.
    fn timer_interval(&self) -> Option<f64> {
        (self.active && self.state == State::Idle).then_some(0.05)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() {
            // No designer não conecta; o timer não volta a pedir.
            self.state = State::Stopped;
            return;
        }
        self.sync(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(chunks: &[&[u8]], limit: usize) -> (Vec<Parsed>, Result<(), String>) {
        let (mut parser, mut out) = (Parser::default(), Vec::new());
        for c in chunks {
            if let Err(e) = parser.feed(c, limit, &mut out) {
                return (out, Err(e));
            }
        }
        (out, Ok(()))
    }

    fn event(event: &str, data: &str, id: &str) -> Parsed {
        Parsed::Event(ServerEvent { event: event.into(), data: data.into(), id: id.into() })
    }

    #[test]
    fn the_events_do_not_depend_on_how_the_bytes_are_cut() {
        let text = "\u{feff}: oi\nretry: 500\n\nid: 7\nevent: novo\r\ndata: ação\r\ndata:  dois\r\n\r\ndata\n\nevent: vazio\n\nretry: já\ndata: {\"a\":1}\r\rdata: sem fim".as_bytes();
        let expected = [Parsed::Retry(500), event("novo", "ação\n dois", "7"), event("message", "", "7"), event("message", "{\"a\":1}", "7")];
        assert_eq!(parse(&[text], 100).0, expected);
        for size in 1..9 {
            assert_eq!(parse(&text.chunks(size).collect::<Vec<_>>(), 100).0, expected, "em pedaços de {size}");
        }
    }

    #[test]
    fn an_endless_event_stops_at_the_limit() {
        assert!(parse(&[b"data: 12345\n", b"data: 67890\n\n"], 12).1.is_err());
        assert!(parse(&[&[b'x'; 20]], 12).1.is_err(), "uma linha que não acaba");
        assert_eq!(parse(&[b"data: 12345\n\n", b"data: 67890\n\n"], 12).0.len(), 2, "o limite é de cada um");
    }
}
