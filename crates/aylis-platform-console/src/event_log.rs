//! O Log de Eventos do Windows (Visualizador de Eventos → Logs do Windows → Aplicativo): onde os
//! erros de um serviço aparecem, já que a saída de erro dele não vai a lugar nenhum.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const EVENTLOG_ERROR_TYPE: u16 = 1;
const EVENTLOG_WARNING_TYPE: u16 = 2;
/// O texto do evento tem um limite de 31.839 caracteres.
const MAX_TEXT: usize = 30_000;
/// O log é de todos os programas do computador: um banco fora do ar, com um erro por pedido, não
/// pode expulsar o que há nele. Passou disto na janela, o resto é só contado.
const MAX_PER_WINDOW: u32 = 60;
const WINDOW: Duration = Duration::from_secs(60);

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegisterEventSourceW(server: *const u16, source: *const u16) -> isize;
    fn ReportEventW(log: isize, kind: u16, category: u16, id: u32, user: *const c_void, strings: u16, data_size: u32, texts: *const *const u16, data: *const c_void) -> i32;
    fn RegCreateKeyExW(key: isize, sub_key: *const u16, reserved: u32, class: *const u16, options: u32, access: u32, security: *const c_void, result: *mut isize, disposition: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
    fn RegDeleteKeyW(key: isize, sub_key: *const u16) -> i32;
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
const KEY_SET_VALUE: u32 = 0x2;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;

/// O log aberto (o `HANDLE` do `RegisterEventSourceW`, que vale até o processo terminar).
static LOG: OnceLock<isize> = OnceLock::new();
static RATE: Mutex<Rate> = Mutex::new(Rate { start: None, count: 0 });

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|&c| c != 0).chain([0]).collect()
}

fn source_key(source: &str) -> Vec<u16> {
    wide(&format!("SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\{source}"))
}

/// Um nome que cabe numa chave só do registro.
fn valid_source(source: &str) -> bool {
    !source.trim().is_empty() && source.len() <= 200 && !source.contains(['\\', '/'])
}

/// Abre o log com o nome do serviço como origem. Sem isto, o [`write`] não faz nada.
pub fn open(source: &str) {
    if LOG.get().is_some() || !valid_source(source) {
        return;
    }
    let name = wide(source);
    // SAFETY: `name` termina em zero e vive na chamada; o nulo é este computador.
    let handle = unsafe { RegisterEventSourceW(std::ptr::null(), name.as_ptr()) };
    if handle != 0 {
        let _ = LOG.set(handle);
    }
}

/// Grava uma linha como aviso.
pub fn write(text: &str) {
    let now = Instant::now();
    let (allowed, skipped) = RATE.lock().map_or((true, 0), |mut r| r.take(now));
    if skipped > 0 {
        report(EVENTLOG_WARNING_TYPE, &format!("{skipped} mensagem(ns) a mais não entraram no log (o limite é de {MAX_PER_WINDOW} por minuto)"));
    }
    if allowed {
        report(EVENTLOG_WARNING_TYPE, text);
    }
}

/// Os pânicos também vão para o log, como erro (e seguem para quem os tratava).
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(EVENTLOG_ERROR_TYPE, &info.to_string());
        before(info);
    }));
}

fn report(kind: u16, text: &str) {
    let Some(&log) = LOG.get() else { return };
    let text = wide(&text.chars().take(MAX_TEXT / 2).collect::<String>());
    let texts = [text.as_ptr()];
    // SAFETY: `log` veio do `RegisterEventSourceW` e vale de qualquer thread; `texts` tem um texto
    // terminado em zero, que vive na chamada; sem usuário nem dados.
    unsafe { ReportEventW(log, kind, 0, 1, std::ptr::null(), 1, 0, texts.as_ptr(), std::ptr::null()) };
}

/// Registra a origem (precisa de administrador), para o Visualizador mostrar só o texto. As
/// mensagens são as do `EventCreate.exe` do Windows, em que o texto é o próprio evento.
pub fn register(source: &str) -> Result<(), String> {
    if !valid_source(source) {
        return Err(format!("'{source}' não serve como origem do Log de Eventos"));
    }
    let failed = |code: i32| Err(format!("o registro da origem do Log de Eventos falhou: {}", std::io::Error::from_raw_os_error(code)));
    let path = source_key(source);
    let mut key = 0isize;
    // SAFETY: `path` termina em zero; `key` recebe a chave aberta; o resto é opcional.
    let code = unsafe { RegCreateKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut()) };
    if code != 0 {
        return failed(code);
    }
    let file: Vec<u8> = wide("%SystemRoot%\\System32\\EventCreate.exe").iter().flat_map(|c| c.to_le_bytes()).collect();
    // Erro, aviso e informação.
    let types = 7u32.to_le_bytes();
    let (file_name, types_name) = (wide("EventMessageFile"), wide("TypesSupported"));
    // SAFETY: `key` está aberta para gravar; os nomes terminam em zero e os tamanhos são os dos
    // dados, que vivem nas chamadas; a chave é fechada uma vez.
    let code = unsafe {
        let a = RegSetValueExW(key, file_name.as_ptr(), 0, REG_EXPAND_SZ, file.as_ptr(), file.len() as u32);
        let b = RegSetValueExW(key, types_name.as_ptr(), 0, REG_DWORD, types.as_ptr(), types.len() as u32);
        RegCloseKey(key);
        if a != 0 { a } else { b }
    };
    if code != 0 { failed(code) } else { Ok(()) }
}

/// Tira o registro da origem. Os eventos já gravados ficam.
pub fn unregister(source: &str) {
    if valid_source(source) {
        let path = source_key(source);
        // SAFETY: `path` termina em zero e vive na chamada; só apaga uma chave sem subchaves.
        unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, path.as_ptr()) };
    }
}

/// Quantas mensagens saíram na janela de agora.
struct Rate {
    start: Option<Instant>,
    count: u32,
}

impl Rate {
    /// Se a mensagem de agora entra, e quantas ficaram de fora na janela que terminou.
    fn take(&mut self, now: Instant) -> (bool, u32) {
        let mut skipped = 0;
        if self.start.is_none_or(|s| now.duration_since(s) >= WINDOW) {
            skipped = self.count.saturating_sub(MAX_PER_WINDOW);
            *self = Rate { start: Some(now), count: 0 };
        }
        self.count = self.count.saturating_add(1);
        (self.count <= MAX_PER_WINDOW, skipped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_of_errors_does_not_fill_the_log() {
        let mut rate = Rate { start: None, count: 0 };
        let start = Instant::now();
        assert_eq!((0..100).filter(|_| rate.take(start).0).count(), 60);
        assert_eq!(rate.take(start + WINDOW), (true, 40), "a janela nova diz quantas ficaram de fora");
        assert_eq!(rate.take(start + WINDOW), (true, 0));
    }

    /// Grava no Log de Eventos deste computador (sem administrador) e lê de volta.
    #[test]
    #[ignore = "grava no Log de Eventos do computador"]
    fn the_message_reaches_the_event_viewer() {
        let source = format!("AylisTeste{}", std::process::id());
        open(&source);
        write("o banco não responde: login recusado");
        let query = format!("*[System[Provider[@Name='{source}']]]");
        let read = || std::process::Command::new("wevtutil").args(["qe", "Application", &format!("/q:{query}"), "/f:xml", "/uni:true"]).output().unwrap().stdout;
        let expected: Vec<u8> = "login recusado".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let found = (0..20).any(|_| {
            std::thread::sleep(Duration::from_millis(250));
            read().windows(expected.len()).any(|w| w == expected)
        });
        assert!(found);
    }

    #[test]
    fn a_source_never_leaves_its_key() {
        assert!(valid_source("MinhaApi") && !valid_source("a\\b") && !valid_source("..\\..\\x") && !valid_source(" "));
    }
}
