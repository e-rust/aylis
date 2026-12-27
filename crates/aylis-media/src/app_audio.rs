//! O som de programas no Linux: só o de um processo e dos filhos dele (`process:<pid>`) ou o de
//! todos menos o do próprio app (`loopback:exclude-self`), pelo protocolo do PulseAudio (o
//! PipeWire atende pelo `pipewire-pulse`).
//!
//! Cada saída de som de um programa (`sink input`) que vale ganha uma gravação presa a ela
//! (`direct_on_input`), todas numa conexão só; as saídas que aparecem e somem chegam pelo
//! `subscribe`. As gravações são somadas pelo relógio: a cada volta sai o que o tempo pede
//! (com 60 ms de folga), com silêncio onde nenhum programa tocou. Assim a gravação segue o
//! tempo mesmo sem som, como a do Windows.

use std::collections::HashMap;
use std::ffi::CString;
use std::io::{BufReader, Cursor, Read};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pulseaudio::protocol::{self, ChannelMap, ChannelPosition, Command, Prop, Props, SampleFormat, SampleSpec, TagStructRead, TagStructReader};

/// A taxa e os canais pedidos (o servidor converte o de cada programa).
pub(crate) const RATE: u32 = 48_000;
pub(crate) const CHANNELS: u16 = 2;
/// O atraso da mistura: o que chega depois dele vira silêncio na gravação.
const SLACK: Duration = Duration::from_millis(60);

/// De quem é o som.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    ExcludeSelf,
    Include(u32),
}

/// Os pais de cada processo (o `/proc/<pid>/stat`).
fn parents() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    let Ok(dir) = std::fs::read_dir("/proc") else { return out };
    for entry in dir.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else { continue };
        // `pid (nome) estado ppid ...`: o nome pode ter espaços e parênteses.
        let Some(rest) = stat.rfind(')').map(|i| &stat[i + 1..]) else { continue };
        if let Some(ppid) = rest.split_whitespace().nth(1).and_then(|p| p.parse().ok()) {
            out.insert(pid, ppid);
        }
    }
    out
}

/// `pid` é `root` ou descende dele.
fn in_tree(pid: u32, root: u32, parents: &HashMap<u32, u32>) -> bool {
    let mut at = pid;
    for _ in 0..64 {
        if at == root {
            return true;
        }
        match parents.get(&at) {
            Some(&p) if p != 0 && p != at => at = p,
            _ => return false,
        }
    }
    false
}

/// A saída de som vale para o alvo.
fn wanted(pid: Option<u32>, target: Target, parents: &HashMap<u32, u32>) -> bool {
    match (target, pid) {
        (Target::Include(root), Some(pid)) => in_tree(pid, root, parents),
        (Target::Include(_), None) => false,
        // Sem pid (um som do sistema), entra: não é do app.
        (Target::ExcludeSelf, Some(pid)) => !in_tree(pid, std::process::id(), parents),
        (Target::ExcludeSelf, None) => true,
    }
}

/// Uma conexão com o servidor de som.
pub(crate) struct Conn {
    pub(crate) sock: BufReader<UnixStream>,
    pub(crate) version: u16,
    seq: u32,
}

impl Conn {
    pub(crate) fn open(name: &str) -> Result<Self, String> {
        let path = pulseaudio::socket_path_from_env().ok_or_else(|| aylis_core::messages::t("o servidor de som não respondeu"))?;
        let stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
        let mut sock = BufReader::new(stream);
        let mut cookie = pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        // O PulseAudio derruba a conexão com um cookie de outro tamanho; sem o arquivo, vão zeros (e
        // o servidor aceita pelo usuário).
        cookie.resize(256, 0);
        let auth = protocol::AuthParams { version: protocol::MAX_VERSION, supports_shm: false, supports_memfd: false, cookie };
        protocol::write_command_message(sock.get_mut(), 0, &Command::Auth(auth), protocol::MAX_VERSION).map_err(|e| e.to_string())?;
        let (_, reply) = protocol::read_reply_message::<protocol::AuthReply>(&mut sock, protocol::MAX_VERSION).map_err(|e| e.to_string())?;
        let version = protocol::MAX_VERSION.min(reply.version);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, CString::new(name).unwrap_or_default());
        protocol::write_command_message(sock.get_mut(), 1, &Command::SetClientName(props), version).map_err(|e| e.to_string())?;
        protocol::read_reply_message::<protocol::SetClientNameReply>(&mut sock, version).map_err(|e| e.to_string())?;
        Ok(Self { sock, version, seq: 2 })
    }

    pub(crate) fn send(&mut self, command: &Command) -> Result<u32, String> {
        self.seq += 1;
        protocol::write_command_message(self.sock.get_mut(), self.seq, command, self.version).map_err(|e| e.to_string())?;
        Ok(self.seq)
    }

    pub(crate) fn ask<R: protocol::CommandReply>(&mut self, command: Command) -> Result<R, String> {
        self.send(&command)?;
        protocol::read_reply_message::<R>(&mut self.sock, self.version).map(|(_, r)| r).map_err(|e| e.to_string())
    }

    /// As saídas de som dos programas que valem para o alvo agora.
    fn inputs(&mut self, target: Target) -> Result<Vec<u32>, String> {
        let inputs: protocol::SinkInputInfoList = self.ask(Command::GetSinkInputInfoList)?;
        let clients: protocol::ClientInfoList = if inputs.is_empty() { Vec::new() } else { self.ask(Command::GetClientInfoList)? };
        let parents = parents();
        let pid_of = |props: &Props| props.get(Prop::ApplicationProcessId).and_then(|b| std::str::from_utf8(b.strip_suffix(&[0]).unwrap_or(b)).ok()?.parse::<u32>().ok());
        Ok(inputs
            .iter()
            .filter(|i| {
                let client = i.client_index.and_then(|c| clients.iter().find(|x| x.index == c));
                let pid = pid_of(&i.props).or_else(|| client.and_then(|c| pid_of(&c.props)));
                wanted(pid, target, &parents)
            })
            .map(|i| i.index)
            .collect())
    }
}

/// Uma gravação presa a uma saída de programa.
struct Stream {
    input: u32,
    /// Onde a próxima amostra dela entra na mistura (em amostras, contando os canais, a partir
    /// do começo da mistura).
    at: usize,
}

/// A mistura das gravações, pelo relógio.
struct Mix {
    buffer: Vec<f32>,
    /// Amostras já entregues desde o começo.
    sent: u64,
    started: Instant,
}

impl Mix {
    /// Soma `samples` na posição da gravação (o que chegou tarde demais cai fora).
    fn add(&mut self, stream: &mut Stream, samples: &[f32]) {
        // Muito adiantada (o relógio do servidor corre um pouco diferente): volta para perto.
        let limit = (RATE as usize * CHANNELS as usize) / 2;
        if stream.at > self.buffer.len() + limit {
            stream.at = self.buffer.len();
        }
        let end = stream.at + samples.len();
        if self.buffer.len() < end {
            self.buffer.resize(end, 0.0);
        }
        for (slot, s) in self.buffer[stream.at..end].iter_mut().zip(samples) {
            *slot += s;
        }
        stream.at = end;
    }

    /// Entrega o que o relógio pede (com a folga), com silêncio onde não chegou nada.
    fn flush(&mut self, streams: &mut HashMap<u32, Stream>, take: &mut dyn FnMut(&mut dyn Iterator<Item = f32>)) {
        let due = self.started.elapsed().saturating_sub(SLACK);
        let frames = (due.as_secs_f64() * f64::from(RATE)) as u64;
        let target = frames * u64::from(CHANNELS);
        if target <= self.sent {
            return;
        }
        let count = (target - self.sent) as usize;
        if self.buffer.len() < count {
            self.buffer.resize(count, 0.0);
        }
        take(&mut self.buffer.drain(..count).map(|s| s.clamp(-1.0, 1.0)));
        self.sent = target;
        for s in streams.values_mut() {
            s.at = s.at.saturating_sub(count);
        }
    }
}

/// Há o que ler em até `timeout` (o que já está no buffer conta).
pub(crate) fn readable(sock: &BufReader<UnixStream>, timeout: Duration) -> bool {
    use std::os::fd::AsRawFd;
    if !sock.buffer().is_empty() {
        return true;
    }
    let mut fd = libc::pollfd { fd: sock.get_ref().as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: um `pollfd` local, de um descritor aberto enquanto o `sock` existe.
    unsafe { libc::poll(&mut fd, 1, timeout.as_millis() as i32) > 0 }
}

/// O pacote lido inteiro: um comando (o canal `u32::MAX`) ou o som de uma gravação. Só é
/// chamado com algo para ler (sem prazo no meio de um pacote, que dessincronizaria a leitura).
pub(crate) fn read_packet(sock: &mut BufReader<UnixStream>) -> Result<(protocol::Descriptor, Vec<u8>), String> {
    let descriptor = protocol::read_descriptor(sock).map_err(|e| e.to_string())?;
    let mut payload = vec![0u8; descriptor.length as usize];
    sock.read_exact(&mut payload).map_err(|e| e.to_string())?;
    Ok((descriptor, payload))
}

/// Pede a gravação presa à saída `input`.
fn create(conn: &mut Conn, input: u32) -> Result<u32, String> {
    let spec = SampleSpec { format: SampleFormat::Float32Le, channels: CHANNELS as u8, sample_rate: RATE };
    let fragment = RATE * u32::from(CHANNELS) * 4 / 50; // 20 ms
    let mut params = protocol::RecordStreamParams {
        sample_spec: spec,
        channel_map: ChannelMap::new([ChannelPosition::FrontLeft, ChannelPosition::FrontRight]),
        direct_on_input_index: Some(input),
        buffer_attr: protocol::stream::BufferAttr { max_length: u32::MAX, target_length: u32::MAX, pre_buffering: u32::MAX, minimum_request_length: u32::MAX, fragment_size: fragment },
        ..Default::default()
    };
    params.flags.adjust_latency = true;
    params.props.set(Prop::MediaName, CString::new("aylis").unwrap_or_default());
    conn.send(&Command::CreateRecordStream(params))
}

/// A thread da entrada: grava os programas do alvo e entrega cada bloco a `take` (48 kHz,
/// estéreo) até `quit`.
pub(crate) fn run(target: Target, quit: &AtomicBool, ready: &std::sync::mpsc::Sender<Result<(), String>>, take: &mut dyn FnMut(&mut dyn Iterator<Item = f32>)) {
    let opened = (|| -> Result<(Conn, Conn), String> {
        let mut main = Conn::open("aylis")?;
        let query = Conn::open("aylis")?;
        // Os avisos das saídas de programa chegam na conexão das gravações.
        let seq = main.send(&Command::Subscribe(protocol::SubscriptionMask::SINK_INPUT))?;
        let _ = seq;
        protocol::read_ack_message(&mut main.sock).map_err(|e| e.to_string())?;
        Ok((main, query))
    })();
    let (mut main, mut query) = match opened {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut streams: HashMap<u32, Stream> = HashMap::new(); // pelo canal
    let mut pending: HashMap<u32, u32> = HashMap::new(); // seq do pedido → saída
    let mut mix = Mix { buffer: Vec::new(), sent: 0, started: Instant::now() };
    let mut refresh = true;
    while !quit.load(Ordering::Relaxed) {
        if std::mem::take(&mut refresh) {
            let Ok(now) = query.inputs(target) else { break };
            // As novas ganham gravação; as que saíram, o servidor mata sozinho (KILLED).
            for input in now {
                let known = streams.values().any(|s| s.input == input) || pending.values().any(|&i| i == input);
                if !known {
                    if let Ok(seq) = create(&mut main, input) {
                        pending.insert(seq, input);
                    }
                }
            }
        }
        // Volta a cada 10 ms sem pacote, para a mistura seguir o relógio.
        if !readable(&main.sock, Duration::from_millis(10)) {
            mix.flush(&mut streams, take);
            continue;
        }
        match read_packet(&mut main.sock) {
            Ok((descriptor, payload)) if descriptor.channel != u32::MAX => {
                if let Some(stream) = streams.get_mut(&descriptor.channel) {
                    let samples: Vec<f32> = payload.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                    mix.add(stream, &samples);
                }
            }
            Ok((_, payload)) => {
                let mut cursor = Cursor::new(payload);
                let Ok((seq, command)) = Command::read_tag_prefixed(&mut cursor, main.version) else { continue };
                match command {
                    Command::Reply => {
                        if let Some(input) = pending.remove(&seq) {
                            let mut ts = TagStructReader::new(&mut cursor, main.version);
                            if let Ok(reply) = protocol::CreateRecordStreamReply::read(&mut ts, main.version) {
                                let at = mix.buffer.len();
                                streams.insert(reply.channel, Stream { input, at });
                            }
                        }
                    }
                    // A saída recusou a gravação (sumiu no meio).
                    Command::Error(_) => {
                        pending.remove(&seq);
                    }
                    Command::RecordStreamKilled(channel) => {
                        streams.remove(&channel);
                    }
                    Command::SubscribeEvent(_) => refresh = true,
                    _ => {}
                }
            }
            Err(_) => break,
        }
        mix.flush(&mut streams, take);
    }
    for channel in streams.keys().copied().collect::<Vec<_>>() {
        let _ = main.send(&Command::DeleteRecordStream(channel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pedido de um app que grava a tela: o som de um programa e dos filhos dele (o navegador
    /// toca por um processo filho).
    #[test]
    fn the_process_tree_decides_whose_sound_is_recorded() {
        let parents = HashMap::from([(10, 1), (11, 10), (12, 11), (20, 1)]);
        assert!(wanted(Some(12), Target::Include(10), &parents));
        assert!(wanted(Some(10), Target::Include(10), &parents));
        assert!(!wanted(Some(20), Target::Include(10), &parents));
        assert!(!wanted(None, Target::Include(10), &parents));
        assert!(wanted(None, Target::ExcludeSelf, &parents));
    }

    #[test]
    fn the_mix_sums_follows_the_clock_and_fills_silence() {
        let started = Instant::now() - Duration::from_millis(160);
        let mut mix = Mix { buffer: Vec::new(), sent: 0, started };
        let mut streams = HashMap::from([(1, Stream { input: 5, at: 0 }), (2, Stream { input: 6, at: 0 })]);
        let a = vec![0.25f32; 960];
        mix.add(streams.get_mut(&1).unwrap(), &a);
        mix.add(streams.get_mut(&2).unwrap(), &a);
        let mut out = Vec::new();
        mix.flush(&mut streams, &mut |s| out.extend(s));
        // 100 ms (160 − a folga de 60) a 48 kHz estéreo: 9600 amostras, mais o que o relógio andou
        // até aqui; a soma no começo e silêncio depois.
        let most = (started.elapsed().as_secs_f64() - 0.060) * 48_000.0 * CHANNELS as f64;
        let slack = 2.0 * CHANNELS as f64;
        assert!(out.len() as f64 >= 9600.0 - slack && out.len() as f64 <= most + slack, "{} de {most}", out.len());
        assert_eq!(out[0], 0.5);
        assert_eq!(*out.last().unwrap(), 0.0);
        assert_eq!(streams[&1].at, 0);
    }
}
