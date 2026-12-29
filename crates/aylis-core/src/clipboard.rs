//! A área de transferência do app: texto, HTML, imagem e os formatos do próprio app (os
//! componentes copiados no designer, um desenho, um registro), num lugar só.
//!
//! Quem copia monta um [`ClipboardContent`] com tudo o que sabe dar (o texto para os outros
//! apps e o formato próprio para quem entende) e grava com [`set`]; quem cola pede o formato
//! que quer ([`text`], [`html`], [`image`], [`data`]).
//!
//! A plataforma ([`ClipboardService`]) guarda o que souber: o Windows guarda tudo; o Linux e
//! o macOS, texto, HTML e imagem; o Android também; o navegador, o texto. O que ela
//! não guardar fica numa cópia no próprio processo, que vale enquanto ninguém copiar outra
//! coisa (a plataforma conta as mudanças ou, sem isso, o texto dela continua o mesmo). Sem
//! serviço nenhum (testes, o designer), só a cópia do processo.

use std::borrow::Cow;

use crate::image::{Image, ImageSource};
use crate::platform::ClipboardService;
use crate::{ComponentId, Ui};

/// O texto simples.
pub const TEXT: &str = "text/plain";
/// O HTML (a página com o que foi copiado).
pub const HTML: &str = "text/html";
/// A imagem (uma [`Image`]: pixels ou um arquivo PNG, JPEG...).
pub const IMAGE: &str = "image";
/// Os componentes copiados no designer da IDE (o JSON do form, só os nós copiados).
pub const COMPONENTS: &str = "application/x-aylis-components+json";
/// Os arquivos copiados (no Explorer, no Finder): a lista de `file://`, um por linha. No
/// Windows vira o `CF_HDROP`; no navegador, fica no processo.
pub const FILES: &str = "text/uri-list";

/// Os tipos de imagem aceitos do teclado do celular quando o campo não diz os seus.
pub const KEYBOARD_IMAGES: &[&str] = &["image/png", "image/jpeg", "image/gif", "image/webp"];

/// Os tipos de imagem que o campo com o foco aceita do teclado (a figurinha, o GIF): os do
/// `keyboard_image_types` dele, ou os de sempre. Sem o `on_keyboard_image` ligado, nenhum, e o
/// teclado diz que o app não aceita.
pub fn keyboard_image_types(ui: &Ui, form: ComponentId) -> Vec<String> {
    let Some(field) = ui.focused(form).filter(|&f| ui.listens(f, "on_keyboard_image")) else { return Vec::new() };
    let own = ui.get_prop(field, "keyboard_image_types").and_then(|v| v.to_list()).unwrap_or_default();
    let own: Vec<String> = own.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    if own.is_empty() { KEYBOARD_IMAGES.iter().map(|t| t.to_string()).collect() } else { own }
}

/// O teclado mandou uma imagem: a plataforma já a gravou em `path` (o cache do app), e o campo
/// com o foco avisa no `on_keyboard_image`. `false`: o campo de agora não recebe imagem.
pub fn keyboard_image(ui: &mut Ui, form: ComponentId, path: &str) -> bool {
    let Some(field) = ui.focused(form).filter(|&f| ui.listens(f, "on_keyboard_image")) else { return false };
    ui.fire(field, "on_keyboard_image", &crate::EventArgs::Text(path.to_string()));
    true
}

/// Os pixels RGBA (sem pré-multiplicar) de uma imagem: os RGBA como estão, os BGRA
/// convertidos. Um arquivo codificado fica para quem sabe decodificar (a plataforma, o
/// PaintBox): `None`.
pub fn rgba(image: &Image) -> Option<(u32, u32, Cow<'_, [u8]>)> {
    match image.source() {
        ImageSource::Rgba { width, height, pixels } => Some((*width, *height, Cow::Borrowed(pixels))),
        ImageSource::Bgra { width, height, pixels } => {
            let mut out = pixels.clone();
            out.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
            Some((*width, *height, Cow::Owned(out)))
        }
        ImageSource::Rgba16 { width, height, pixels } => Some((*width, *height, Cow::Owned(crate::image::rgba16_to_rgba8(pixels)))),
        ImageSource::Encoded(_) => None,
    }
}

/// O que vai para a área de transferência de uma vez: o que estava sai.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipboardContent {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image: Option<Image>,
    /// Os formatos do app: o nome (um tipo MIME, como [`COMPONENTS`]) e os bytes.
    pub data: Vec<(String, Vec<u8>)>,
}

impl ClipboardContent {
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: Some(text.into()), ..Default::default() }
    }

    pub fn image(image: Image) -> Self {
        Self { image: Some(image), ..Default::default() }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn with_html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }

    pub fn with_image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Acrescenta (ou troca) um formato do app.
    pub fn with_data(mut self, format: &str, bytes: impl Into<Vec<u8>>) -> Self {
        self.data.retain(|(f, _)| f != format);
        self.data.push((format.to_string(), bytes.into()));
        self
    }

    /// Os bytes de um formato do app.
    pub fn get_data(&self, format: &str) -> Option<&[u8]> {
        self.data.iter().find(|(f, _)| f == format).map(|(_, b)| b.as_slice())
    }

    /// Se tem o formato (`TEXT`, `HTML`, `IMAGE` ou um do app).
    pub fn has(&self, format: &str) -> bool {
        match format {
            TEXT => self.text.is_some(),
            HTML => self.html.is_some(),
            IMAGE => self.image.is_some(),
            _ => self.get_data(format).is_some(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_none() && self.html.is_none() && self.image.is_none() && self.data.is_empty()
    }
}

/// A cópia no processo do que foi gravado por último, com a marca da plataforma de quando
/// foi gravado: se a marca mudou, outro app copiou por cima e a cópia não vale mais.
#[derive(Default)]
pub struct LocalClipboard {
    content: ClipboardContent,
    mark: Option<Mark>,
}

#[derive(PartialEq)]
enum Mark {
    Sequence(u64),
    Text(Option<String>),
}

fn mark(service: &mut dyn ClipboardService) -> Mark {
    match service.sequence() {
        Some(n) => Mark::Sequence(n),
        None => Mark::Text(service.get_text()),
    }
}

/// A cópia do processo, se ainda vale.
fn local(ui: &mut Ui) -> Option<&ClipboardContent> {
    let services = ui.services_mut();
    let valid = match services.clipboard.as_deref_mut() {
        Some(service) => services.clipboard_local.mark.as_ref() == Some(&mark(service)),
        None => true,
    };
    valid.then_some(&services.clipboard_local.content)
}

/// Grava `content` (o que estava sai).
pub fn set(ui: &mut Ui, content: ClipboardContent) {
    let services = ui.services_mut();
    let mark = services.clipboard.as_deref_mut().map(|service| {
        service.set_content(&content);
        mark(service)
    });
    services.clipboard_local = LocalClipboard { content, mark };
}

/// Grava só o texto.
pub fn set_text(ui: &mut Ui, text: &str) {
    set(ui, ClipboardContent::text(text));
}

/// Esvazia.
pub fn clear(ui: &mut Ui) {
    set(ui, ClipboardContent::default());
}

/// O texto (o de outro app também).
pub fn text(ui: &mut Ui) -> Option<String> {
    let native = ui.services_mut().clipboard.as_deref_mut().and_then(|s| s.get_text());
    native.or_else(|| local(ui)?.text.clone()).filter(|t| !t.is_empty())
}

/// O HTML.
pub fn html(ui: &mut Ui) -> Option<String> {
    let native = ui.services_mut().clipboard.as_deref_mut().and_then(|s| s.get_html());
    native.or_else(|| local(ui)?.html.clone())
}

/// A imagem: a gravada por este app sai igual, sem passar pela conversão da plataforma.
pub fn image(ui: &mut Ui) -> Option<Image> {
    if let Some(image) = local(ui).and_then(|c| c.image.clone()) {
        return Some(image);
    }
    ui.services_mut().clipboard.as_deref_mut().and_then(|s| s.get_image())
}

/// Os bytes de um formato do app (de outra instância também, onde a plataforma guarda).
pub fn data(ui: &mut Ui, format: &str) -> Option<Vec<u8>> {
    // Os arquivos, os do sistema antes: onde ele não conta as cópias, a marca é o texto, e uma
    // cópia de arquivos de outro programa não o muda.
    if format == FILES
        && let Some(bytes) = ui.services_mut().clipboard.as_deref_mut().and_then(|s| s.get_data(format))
    {
        return Some(bytes);
    }
    if let Some(bytes) = local(ui).and_then(|c| c.get_data(format)) {
        return Some(bytes.to_vec());
    }
    ui.services_mut().clipboard.as_deref_mut().and_then(|s| s.get_data(format))
}

/// Os arquivos copiados (vazio: nenhum).
pub fn files(ui: &mut Ui) -> Vec<String> {
    data(ui, FILES).map(|bytes| paths_from_uri_list(&String::from_utf8_lossy(&bytes))).unwrap_or_default()
}

/// Grava os arquivos (o que estava sai): colar no Explorer copia os arquivos.
pub fn set_files(ui: &mut Ui, paths: &[String]) {
    set(ui, ClipboardContent::default().with_data(FILES, uri_list(paths)));
}

/// Os caminhos como `text/uri-list` (`file:///C:/pasta/a%20b.txt`, um por linha).
pub fn uri_list(paths: &[String]) -> String {
    paths.iter().map(|p| file_uri(p)).collect::<Vec<_>>().join("\r\n")
}

/// O `file://` de um caminho (as barras do Windows viram `/`; o que não é letra, número ou
/// `-._~/:` vai em `%XX`).
pub fn file_uri(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut out = String::from("file://");
    if !path.starts_with('/') {
        out.push('/');
    }
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Os caminhos de um `text/uri-list` (as linhas `#` e as que não são `file://` ficam de fora).
pub fn paths_from_uri_list(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(path_of_uri).collect()
}

/// O caminho de um `file://` (`None` para outro esquema).
pub fn path_of_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    // `file://host/...`: o caminho começa na primeira barra depois do host.
    let rest = if rest.starts_with('/') { rest } else { &rest[rest.find('/')?..] };
    let mut bytes = Vec::with_capacity(rest.len());
    let raw = rest.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(b) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                bytes.push(b);
                i += 3;
                continue;
            }
        }
        bytes.push(raw[i]);
        i += 1;
    }
    let path = String::from_utf8(bytes).ok()?;
    // `/C:/pasta` é o caminho do Windows `C:\pasta`.
    let windows = path.len() > 2 && path.as_bytes()[0] == b'/' && path.as_bytes()[2] == b':' && path.as_bytes()[1].is_ascii_alphabetic();
    Some(if windows { path[1..].replace('/', "\\") } else { path })
}

/// Se há o formato (`TEXT`, `HTML`, `IMAGE` ou um do app) para colar.
pub fn has(ui: &mut Ui, format: &str) -> bool {
    if local(ui).is_some_and(|c| c.has(format)) {
        return true;
    }
    let Some(service) = ui.services_mut().clipboard.as_deref_mut() else { return false };
    match format {
        TEXT => service.get_text().is_some_and(|t| !t.is_empty()),
        _ => service.has(format),
    }
}

/// A área de transferência numa thread própria, com uma fila só: a gravação
/// ([`set_content`](ClipboardService::set_content)) volta na hora, e as gravações saem na ordem
/// em que foram pedidas. Uma leitura espera a fila esvaziar (lê o que acabou de ser gravado). O
/// erro de gravação vai ao log (o stderr).
///
/// Por quê: no Windows, a gravação abre a área de transferência, e com outro programa segurando
/// ela (um gerenciador de área de transferência, uma sessão remota) a abertura tenta de novo e
/// esperava na thread da tela, que travava. O desktop usa sempre; o navegador e o celular, não.
///
/// O [`sequence`](ClipboardService::sequence) nunca espera a fila: com gravações na fila, é a
/// marca da última pedida; depois, a mesma marca enquanto ninguém copiar por cima (o número do
/// sistema ou, sem ele, o texto, conferidos logo depois de cada gravação). Assim a cópia do
/// processo ([`set`]) vale desde a hora da gravação.
pub struct QueuedClipboard {
    sender: Option<std::sync::mpsc::Sender<Request>>,
    /// Gravações pedidas e ainda não feitas.
    pending: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// O número da última gravação pedida.
    last_write: u64,
    /// Avisa quando a thread termina (o `Drop` espera um pouco a fila sair).
    done: Option<std::sync::mpsc::Receiver<()>>,
}

/// O bit das marcas das gravações do próprio processo (as do sistema ficam sem ele).
const OWN_WRITE: u64 = 1 << 63;

/// Quanto o `Drop` espera as gravações da fila ao fechar o app.
const DRAIN_ON_DROP: std::time::Duration = std::time::Duration::from_secs(1);

type Read = Box<dyn FnOnce(&mut dyn ClipboardService) + Send>;

enum Request {
    Write(Box<ClipboardContent>, u64),
    Read(Read),
    Sequence(std::sync::mpsc::Sender<u64>),
}

/// A marca do que está agora na área de transferência: o número do sistema ou, sem ele, um
/// resumo do texto.
fn current_mark(service: &mut dyn ClipboardService) -> u64 {
    use std::hash::{Hash, Hasher};
    match service.sequence() {
        Some(n) => n & !OWN_WRITE,
        None => {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            service.get_text().hash(&mut h);
            h.finish() & !OWN_WRITE
        }
    }
}

impl QueuedClipboard {
    /// Leva `service` para a thread da fila.
    pub fn new(service: impl ClipboardService + Send + 'static) -> Option<Self> {
        Self::spawn(move || Some(Box::new(service) as Box<dyn ClipboardService>))
    }

    /// Cria o serviço dentro da thread da fila (o que não pode mudar de thread nasce nela);
    /// `None` se ele não nascer ou a thread não abrir.
    pub fn spawn(create: impl FnOnce() -> Option<Box<dyn ClipboardService>> + Send + 'static) -> Option<Self> {
        use std::sync::atomic::Ordering;
        let (sender, requests) = std::sync::mpsc::channel::<Request>();
        let (ready_tx, ready) = std::sync::mpsc::channel::<bool>();
        let (done_tx, done) = std::sync::mpsc::channel::<()>();
        let pending = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let counter = pending.clone();
        std::thread::Builder::new()
            .name("aylis-clipboard".into())
            .spawn(move || {
                let Some(mut service) = create() else {
                    let _ = ready_tx.send(false);
                    return;
                };
                let _ = ready_tx.send(true);
                // A última gravação feita e a marca do sistema logo depois dela.
                let mut written: Option<(u64, u64)> = None;
                for request in requests {
                    match request {
                        Request::Write(content, id) => {
                            if let Err(e) = service.try_set_content(&content) {
                                crate::stderr_line!("aylis: área de transferência: a gravação falhou: {e}");
                            }
                            written = Some((id, current_mark(service.as_mut())));
                            counter.fetch_sub(1, Ordering::SeqCst);
                        }
                        Request::Read(read) => read(service.as_mut()),
                        Request::Sequence(answer) => {
                            let now = current_mark(service.as_mut());
                            let mark = match written {
                                Some((id, after)) if after == now => OWN_WRITE | id,
                                _ => now,
                            };
                            let _ = answer.send(mark);
                        }
                    }
                }
                let _ = done_tx.send(());
            })
            .ok()?;
        ready.recv().ok().filter(|&ok| ok)?;
        Some(Self { sender: Some(sender), pending, last_write: 0, done: Some(done) })
    }

    /// Quantas gravações ainda estão na fila.
    pub fn pending(&self) -> u64 {
        self.pending.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Roda `read` na thread, depois das gravações da fila, e espera a resposta.
    fn ask<T: Send + 'static>(&self, read: impl FnOnce(&mut dyn ClipboardService) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let request = Request::Read(Box::new(move |service| {
            let _ = tx.send(read(service));
        }));
        self.sender.as_ref()?.send(request).ok()?;
        rx.recv().ok()
    }
}

impl ClipboardService for QueuedClipboard {
    fn get_text(&mut self) -> Option<String> {
        self.ask(|s| s.get_text()).flatten()
    }

    fn set_text(&mut self, text: &str) {
        self.set_content(&ClipboardContent::text(text));
    }

    fn set_content(&mut self, content: &ClipboardContent) {
        let Some(sender) = self.sender.as_ref() else { return };
        self.last_write += 1;
        self.pending.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if sender.send(Request::Write(Box::new(content.clone()), self.last_write)).is_err() {
            self.pending.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            crate::stderr_line!("aylis: área de transferência: a thread da fila parou");
        }
    }

    fn get_html(&mut self) -> Option<String> {
        self.ask(|s| s.get_html()).flatten()
    }

    fn get_image(&mut self) -> Option<Image> {
        self.ask(|s| s.get_image()).flatten()
    }

    fn get_data(&mut self, format: &str) -> Option<Vec<u8>> {
        let format = format.to_string();
        self.ask(move |s| s.get_data(&format)).flatten()
    }

    fn has(&mut self, format: &str) -> bool {
        let format = format.to_string();
        self.ask(move |s| s.has(&format)).unwrap_or(false)
    }

    fn sequence(&mut self) -> Option<u64> {
        if self.pending() > 0 {
            return Some(OWN_WRITE | self.last_write);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.sender.as_ref()?.send(Request::Sequence(tx)).ok()?;
        rx.recv().ok()
    }
}

impl Drop for QueuedClipboard {
    /// Fecha a fila e espera um pouco as gravações que faltam: copiar e fechar o app logo em
    /// seguida não perde a cópia (o que o sistema guarda fica depois de o app sair).
    fn drop(&mut self) {
        self.sender = None;
        if let Some(done) = self.done.take() {
            let _ = done.recv_timeout(DRAIN_ON_DROP);
        }
    }
}
