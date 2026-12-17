//! Os corpos que passam aos pedaços (os arquivos, nos dois sentidos) e a conexão que não anda.
//!
//! A memória por conexão é a de um pedaço, e não a do arquivo: mil downloads de 1 GB custam o
//! mesmo que mil de 1 MB.

use std::io::{self, Read, Seek, SeekFrom};
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use aylis_core::messages::{t, tf};
use http_body_util::BodyExt;
use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::Sleep;

use crate::ApiError;
use crate::context::Source;
use crate::metrics::Counters;

/// O pedaço lido por vez. Maior quase não acelera; menor gasta mais com a troca de thread.
const CHUNK: usize = 64 * 1024;

// ---------------------------------------------------------------------------
// A resposta

/// Uma leitura numa thread de bloqueio: a fonte volta junto, para a próxima.
type Reading = JoinHandle<(Box<dyn Read + Send>, io::Result<Bytes>)>;

enum State {
    /// Antes do primeiro pedaço: de onde começar.
    Start(Source, u64),
    Idle(Box<dyn Read + Send>),
    Reading(Reading),
    Done,
}

/// O corpo de uma resposta lido enquanto a rede o leva. A leitura (o disco) fica nas threads de
/// bloqueio, um pedaço por vez: um cliente lento não prende thread nenhuma.
pub(crate) struct Outgoing {
    state: State,
    /// Quanto falta; `None`: até a fonte acabar.
    left: Option<u64>,
    path: String,
    /// Onde somar o que foi mandado.
    pub counted: Option<Arc<Counters>>,
}

impl Outgoing {
    pub fn new(source: Source, start: u64, length: Option<u64>, path: String) -> Self {
        Self { state: State::Start(source, start), left: length, path, counted: None }
    }

    fn fail(&mut self, e: io::Error) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        self.state = State::Done;
        // O status já foi: só resta cortar a conexão, para o arquivo não parecer inteiro.
        aylis_core::stderr_line!("API: {:?}: o envio parou no meio: {e}", self.path);
        Poll::Ready(Some(Err(e)))
    }
}

fn read_chunk(source: &mut dyn Read, most: usize) -> io::Result<Bytes> {
    let mut chunk = vec![0; most];
    loop {
        match source.read(&mut chunk) {
            Ok(n) => {
                chunk.truncate(n);
                return Ok(Bytes::from(chunk));
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

impl Body for Outgoing {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        let this = &mut *self;
        loop {
            if this.left == Some(0) {
                this.state = State::Done;
            }
            let most = this.left.map_or(CHUNK, |n| n.min(CHUNK as u64) as usize);
            match std::mem::replace(&mut this.state, State::Done) {
                State::Done => return Poll::Ready(None),
                // Uma conexão que fica aberta tem o corpo dela (`live.rs`).
                State::Start(Source::Live(_) | Source::Shared(_), _) => {}
                State::Start(Source::Read(source, _), _) => this.state = State::Idle(source),
                State::Start(Source::Seek(mut source, _), start) => {
                    this.state = State::Reading(tokio::task::spawn_blocking(move || {
                        let read = source.seek(SeekFrom::Start(start)).and_then(|_| read_chunk(&mut source, most));
                        (Box::new(source) as Box<dyn Read + Send>, read)
                    }));
                }
                State::Idle(mut source) => {
                    this.state = State::Reading(tokio::task::spawn_blocking(move || {
                        let read = read_chunk(&mut source, most);
                        (source, read)
                    }));
                }
                State::Reading(mut reading) => {
                    let Poll::Ready(done) = Pin::new(&mut reading).poll(cx) else {
                        this.state = State::Reading(reading);
                        return Poll::Pending;
                    };
                    let (source, chunk) = match done {
                        Ok((source, Ok(chunk))) => (source, chunk),
                        Ok((_, Err(e))) => return this.fail(e),
                        // Um pânico na fonte do app.
                        Err(e) => return this.fail(io::Error::other(e)),
                    };
                    if chunk.is_empty() {
                        return match this.left {
                            Some(n) => this.fail(io::Error::new(io::ErrorKind::UnexpectedEof, format!("faltaram {n} bytes"))),
                            None => Poll::Ready(None),
                        };
                    }
                    if let Some(left) = &mut this.left {
                        *left -= chunk.len() as u64;
                    }
                    this.state = State::Idle(source);
                    if let Some(c) = &this.counted {
                        c.bytes_out.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                    }
                    return Poll::Ready(Some(Ok(Frame::data(chunk))));
                }
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        self.left == Some(0) || matches!(self.state, State::Done)
    }

    fn size_hint(&self) -> SizeHint {
        self.left.map_or_else(SizeHint::default, SizeHint::with_exact)
    }
}

/// O pedaço do arquivo que o `Range` pediu: o começo e o tamanho.
#[derive(Debug, PartialEq)]
pub(crate) enum Part {
    /// O arquivo todo (sem `Range`, ou um que não se atende: vários pedaços de uma vez).
    All,
    Some(u64, u64),
    /// Fora do arquivo (416).
    Outside,
}

pub(crate) fn part_of(range: Option<&str>, length: u64) -> Part {
    let Some((first, last)) = range.and_then(|r| r.trim().strip_prefix("bytes=")).filter(|r| !r.contains(',')).and_then(|r| r.split_once('-')) else { return Part::All };
    let (first, last) = (first.trim(), last.trim());
    if first.is_empty() {
        // Os últimos `last` bytes.
        return match last.parse::<u64>() {
            Err(_) => Part::All,
            Ok(0) => Part::Outside,
            Ok(_) if length == 0 => Part::Outside,
            Ok(n) => Part::Some(length.saturating_sub(n), n.min(length)),
        };
    }
    let Ok(first) = first.parse::<u64>() else { return Part::All };
    let last = match last {
        "" => u64::MAX,
        text => match text.parse::<u64>() {
            Ok(n) if n >= first => n,
            _ => return Part::All,
        },
    };
    if first >= length { Part::Outside } else { Part::Some(first, last.min(length - 1) - first + 1) }
}

// ---------------------------------------------------------------------------
// O pedido

/// O corpo de um pedido lido pelo handler, direto da rede. Lê numa thread de bloqueio.
pub(crate) struct IncomingReader {
    pub body: Incoming,
    pub handle: Handle,
    pub chunk: Bytes,
    pub limit: u64,
    pub received: u64,
    /// Quanto esperar sem chegar nada.
    pub idle: Duration,
    /// Onde somar o que chegou.
    pub counted: Option<Arc<Counters>>,
}

impl Read for IncomingReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.chunk.is_empty() {
            let frame = self.handle.block_on(async { tokio::time::timeout(self.idle, self.body.frame()).await });
            match frame {
                Err(_) => return Err(io::Error::new(io::ErrorKind::TimedOut, ApiError::new(408, t("O pedido demorou demais")))),
                Ok(None) => return Ok(0),
                Ok(Some(Err(_))) => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, ApiError::bad_request(t("Não consegui ler o corpo do pedido")))),
                Ok(Some(Ok(frame))) => {
                    let Ok(data) = frame.into_data() else { continue };
                    self.received += data.len() as u64;
                    if self.received > self.limit {
                        return Err(io::Error::other(ApiError::new(413, tf("O corpo do pedido passa de {0} bytes", &[&self.limit]))));
                    }
                    if let Some(c) = &self.counted {
                        c.bytes_in.fetch_add(data.len() as u64, Ordering::Relaxed);
                    }
                    self.chunk = data;
                }
            }
        }
        let n = self.chunk.len().min(out.len());
        out[..n].copy_from_slice(&self.chunk.split_to(n));
        Ok(n)
    }
}

// ---------------------------------------------------------------------------
// A conexão

/// Fecha a conexão de quem parou de receber: sem isso, um cliente que não lê guardaria a vaga e a
/// memória dela para sempre.
pub(crate) struct Moving {
    stream: TcpStream,
    idle: Duration,
    stuck: Option<Pin<Box<Sleep>>>,
    /// Já disse que acabou, e até quando espera o outro lado parar de mandar.
    closing: Option<Pin<Box<Sleep>>>,
}

/// Quanto esperar, no fim, por quem ainda está mandando o corpo de um pedido já recusado.
const LINGER: Duration = Duration::from_secs(3);

impl Moving {
    pub fn new(stream: TcpStream, idle: Duration) -> Self {
        Self { stream, idle, stuck: None, closing: None }
    }

    fn watch<T>(&mut self, cx: &mut Context<'_>, result: Poll<io::Result<T>>) -> Poll<io::Result<T>> {
        if result.is_ready() {
            self.stuck = None;
            return result;
        }
        let idle = self.idle;
        let stuck = self.stuck.get_or_insert_with(|| Box::pin(tokio::time::sleep(idle)));
        ready!(stuck.as_mut().poll(cx));
        Poll::Ready(Err(io::ErrorKind::TimedOut.into()))
    }
}

impl AsyncRead for Moving {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Moving {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write(cx, data);
        self.watch(cx, result)
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write_vectored(cx, data);
        self.watch(cx, result)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        // Fechar com dados ainda chegando derruba a conexão, e o sistema do outro lado joga fora a
        // resposta que ele não leu (o 413 de um arquivo grande demais): lê e descarta até ele parar.
        if self.closing.is_none() {
            ready!(Pin::new(&mut self.stream).poll_shutdown(cx))?;
            self.closing = Some(Box::pin(tokio::time::sleep(LINGER)));
        }
        let mut waste = [std::mem::MaybeUninit::uninit(); 8192];
        // Um pouco por vez: quem manda sem parar não prende a thread.
        for _ in 0..32 {
            if self.closing.as_mut().is_some_and(|c| c.as_mut().poll(cx).is_ready()) {
                return Poll::Ready(Ok(()));
            }
            let mut buffer = ReadBuf::uninit(&mut waste);
            match ready!(Pin::new(&mut self.stream).poll_read(cx, &mut buffer)) {
                Ok(()) if !buffer.filled().is_empty() => {}
                _ => return Poll::Ready(Ok(())),
            }
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

// ---------------------------------------------------------------------------
// O registro dos pedidos

/// As linhas que esperam a saída; passando disso, só se contam.
const LOG_LINES: usize = 10_000;

/// Escreve as linhas do log numa thread própria: um terminal lento (ou parado numa seleção de
/// texto) não segura os pedidos.
pub(crate) struct Log {
    lines: mpsc::SyncSender<Line>,
    lost: std::sync::atomic::AtomicUsize,
}

enum Line {
    Text(String),
    /// Avisa quando tudo o que veio antes já saiu.
    Flush(mpsc::Sender<()>),
}

impl Log {
    pub fn start() -> io::Result<Log> {
        let (lines, queue) = mpsc::sync_channel::<Line>(LOG_LINES);
        std::thread::Builder::new().name("aylis-api-log".into()).spawn(move || {
            use std::io::Write;
            while let Ok(first) = queue.recv() {
                let mut out = io::BufWriter::new(io::stdout().lock());
                let mut flushed = Vec::new();
                for line in std::iter::once(first).chain(queue.try_iter().take(LOG_LINES)) {
                    match line {
                        Line::Text(text) => {
                            let _ = writeln!(out, "{text}");
                        }
                        Line::Flush(done) => flushed.push(done),
                    }
                }
                let _ = out.flush();
                drop(out);
                for done in flushed {
                    let _ = done.send(());
                }
            }
        })?;
        Ok(Log { lines, lost: Default::default() })
    }

    pub fn line(&self, text: String) {
        use std::sync::atomic::Ordering::Relaxed;
        if self.lines.try_send(Line::Text(text)).is_err() {
            self.lost.fetch_add(1, Relaxed);
            return;
        }
        if self.lost.load(Relaxed) > 0 {
            let lost = self.lost.swap(0, Relaxed);
            if lost > 0 && self.lines.try_send(Line::Text(format!("... {lost} pedidos sem linha: a saída não acompanhou"))).is_err() {
                self.lost.fetch_add(lost, Relaxed);
            }
        }
    }

    /// Espera as linhas saírem (ao parar o servidor).
    pub fn flush(&self) {
        let (done, wait) = mpsc::channel();
        if self.lines.try_send(Line::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_picks_the_part_of_the_file() {
        assert_eq!(part_of(None, 100), Part::All);
        assert_eq!(part_of(Some("bytes=0-9"), 100), Part::Some(0, 10));
        assert_eq!(part_of(Some("bytes=90-"), 100), Part::Some(90, 10));
        assert_eq!(part_of(Some("bytes=90-500"), 100), Part::Some(90, 10));
        assert_eq!(part_of(Some("bytes=-5"), 100), Part::Some(95, 5));
        assert_eq!(part_of(Some("bytes=-500"), 100), Part::Some(0, 100));
        assert_eq!(part_of(Some("bytes=100-"), 100), Part::Outside);
        assert_eq!(part_of(Some("bytes=-0"), 100), Part::Outside);
        assert_eq!(part_of(Some("bytes=0-0"), 0), Part::Outside);
        for ignored in ["bytes=0-1,5-6", "bytes=9-3", "bytes=a-b", "linhas=0-1", "bytes=-"] {
            assert_eq!(part_of(Some(ignored), 100), Part::All, "{ignored}");
        }
    }
}
