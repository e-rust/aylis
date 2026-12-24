//! A captura contínua da tela: um monitor, uma janela ou uma área, quadro a quadro, para quem
//! grava ou transmite. Os quadros chegam numa thread de trabalho ([`capture_screen`]), em BGRA,
//! com o instante de cada um no relógio monotônico do sistema (o mesmo do som gravado junto).
//!
//! | Sistema | Como |
//! |---|---|
//! | Linux (Wayland e X11 com portal) | o portal ScreenCast escolhe a fonte na tela do sistema, e o PipeWire entrega os quadros (pelo GStreamer, o `pipewiresrc`) |
//! | Linux X11 | uma área ou uma janela sem perguntar (o `ximagesrc`) |
//! | Windows 10 (1903) e 11 | o Windows.Graphics.Capture: a tela do sistema para escolher, um monitor pela área, uma janela mesmo coberta (o `screen_capture_windows.rs`) |
//! | macOS 12.3 ou mais novo | o ScreenCaptureKit: o monitor principal, um monitor pela área, uma janela mesmo coberta (o `screen_capture_mac.rs`) |
//! | celular, navegador | não: o componente existe e avisa no `on_error` |
//!
//! O compositor do Wayland só manda um quadro quando a tela muda: com a tela parada, os quadros
//! param. Quem grava num ritmo fixo repete o último. O cursor vai desenhado no quadro, fica de
//! fora ou vem à parte (`separate`: o quadro sem ele e, em [`CapturedFrame::cursor`], a posição e
//! a imagem, para o app desenhar do jeito dele). À parte: no Windows pelo `GetCursorInfo`; no macOS
//! só a posição (o `CGEvent`); no X11 pelo XFixes; no Wayland, o modo
//! "metadados" do portal o `pipewiresrc` não entrega, e o quadro vem sem cursor e sem a posição.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::screen_changes::{ChangeTracker, ChangedRegion};
use aylis_core::{Canvas, Component, ComponentId, ControlBase, EventArgs, EventCtx, PaintCtx, RectF, Ui, properties};

/// O que capturar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureTarget {
    /// O usuário escolhe na tela do sistema (o portal): um monitor, uma janela ou os dois.
    Choose { monitors: bool, windows: bool },
    /// Um retângulo da área de trabalho, em pixels (no X11; no Wayland, o app não vê a tela).
    Area { x: i32, y: i32, width: u32, height: u32 },
    /// Uma janela de outro programa pelo número dela no sistema (o `id` do
    /// [`SystemWindow`](aylis_core::SystemWindow); no X11).
    Window(u64),
    /// Um nó do PipeWire que o app já tem (aberto por ele no portal ou no compositor), lido
    /// pela conexão padrão do PipeWire (no Linux).
    PipeWireNode(u32),
}

/// O cursor do mouse na captura.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureCursor {
    /// Desenhado no quadro.
    #[default]
    Embedded,
    /// Fora do quadro.
    Hidden,
    /// Fora do quadro, com a posição e a imagem à parte ([`CapturedFrame::cursor`]).
    Separate,
}

impl aylis_core::prop::PropEnum for CaptureCursor {
    const NAMES: &'static [&'static str] = &["embedded", "hidden", "separate"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Embedded, Self::Hidden, Self::Separate].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Como capturar.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureOptions {
    pub target: CaptureTarget,
    pub cursor: CaptureCursor,
    /// Quadros por segundo no máximo (0: os que o sistema mandar).
    pub fps: u32,
    /// A autorização guardada da última vez ([`CaptureSession::restore_token`]): com ela, o
    /// portal não pergunta de novo. Vazia na primeira vez.
    pub restore_token: String,
    /// Um pedaço do que foi escolhido (x, y, largura, altura, em pixels da fonte): a "área" no
    /// Wayland, onde o app não escolhe a área da tela.
    pub crop: Option<(u32, u32, u32, u32)>,
    /// Dizer o que mudou em cada quadro ([`CapturedFrame::changed`]). Compara com o anterior na
    /// thread da captura, e guarda uma cópia dele: desligado, não custa nada.
    pub changes: bool,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self { target: CaptureTarget::Choose { monitors: true, windows: true }, cursor: CaptureCursor::Embedded, fps: 0, restore_token: String::new(), crop: None, changes: false }
    }
}

/// Um quadro da tela: BGRA, `width * 4` bytes por linha.
pub struct CapturedFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
    /// O instante do quadro em nanossegundos do relógio monotônico do sistema
    /// (`CLOCK_MONOTONIC` no Linux, o `QueryPerformanceCounter` no Windows, o relógio da máquina
    /// no macOS).
    pub time_ns: u64,
    /// A posição do quadro na captura (0, 1, 2...).
    pub index: u64,
    /// O cursor à parte (com `cursor = separate`, onde o sistema diz): `None` sem ele.
    pub cursor: Option<&'a CapturedCursor>,
    /// As regiões que mudaram desde o quadro anterior (com `changes`; `None` sem ele). O primeiro
    /// quadro, e o que muda de tamanho, vem inteiro; vazio: nada mudou.
    pub changed: Option<&'a [ChangedRegion]>,
}

/// O cursor do mouse à parte do quadro: onde está e como é.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CapturedCursor {
    /// A ponta do cursor em pixels do quadro (fora dele, negativo ou além da largura).
    pub x: i32,
    pub y: i32,
    /// O cursor está à vista (o app ou o sistema pode escondê-lo, como num jogo).
    pub visible: bool,
    /// A imagem em RGBA (não pré-multiplicada) e o ponto dela que fica na posição.
    pub width: u32,
    pub height: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub image: Arc<Vec<u8>>,
    /// Muda quando a imagem muda (a seta virou a mão): compare para não copiar de novo.
    pub serial: u64,
}

/// O que a captura avisa: cada quadro (na thread da captura) e o fim (com o erro, se houve).
pub struct CaptureHandlers {
    pub frame: Box<dyn FnMut(&CapturedFrame) + Send>,
    pub ended: Box<dyn FnOnce(Option<String>) + Send>,
}

/// A captura em andamento: soltar (ou [`CaptureSession::stop`]) para.
pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    restore_token: String,
    backend: &'static str,
    frames: Arc<AtomicU64>,
}

impl CaptureSession {
    /// A autorização para a próxima vez (o portal): guarde e passe no
    /// [`CaptureOptions::restore_token`]. Vazia quando o sistema não guarda.
    pub fn restore_token(&self) -> &str {
        &self.restore_token
    }

    /// Por onde a captura vai: `"portal"`, `"pipewire"` (o nó dado), `"x11"`, `"wgc"` (o
    /// Windows.Graphics.Capture) ou `"screencapturekit"` (o macOS).
    pub fn backend(&self) -> &'static str {
        self.backend
    }

    /// Quantos quadros chegaram até agora.
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    /// Para e espera a thread da captura sair.
    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.halt();
    }
}

/// Começa a capturar. Com [`CaptureTarget::Choose`], espera o usuário escolher na tela do
/// sistema (chame fora da thread da tela). Os quadros vão para `handlers.frame` numa thread da
/// captura, e o fim para `handlers.ended`.
pub fn capture_screen(options: &CaptureOptions, handlers: CaptureHandlers) -> Result<CaptureSession, String> {
    let handlers = if options.changes { with_changes(handlers) } else { handlers };
    #[cfg(target_os = "linux")]
    return linux::start(options, handlers);
    #[cfg(windows)]
    return wgc::start(options, handlers);
    #[cfg(target_os = "macos")]
    return mac::start(options, handlers);
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = (options, handlers);
        Err(aylis_core::messages::t("A captura da tela não existe neste sistema."))
    }
}

/// O mesmo destino, com as regiões que mudaram em cada quadro.
fn with_changes(handlers: CaptureHandlers) -> CaptureHandlers {
    let CaptureHandlers { mut frame, ended } = handlers;
    let mut tracker = ChangeTracker::default();
    let frame = Box::new(move |f: &CapturedFrame| {
        let changed = tracker.update(f.width, f.height, f.pixels);
        frame(&CapturedFrame { width: f.width, height: f.height, pixels: f.pixels, time_ns: f.time_ns, index: f.index, cursor: f.cursor, changed: Some(changed) });
    });
    CaptureHandlers { frame, ended }
}

/// O pipeline do GStreamer de cada fonte (o fim, de onde sai o BGRA, é o mesmo).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn pipeline(source: &str, options: &CaptureOptions, size: Option<(u32, u32)>) -> String {
    let mut parts = vec![source.to_string()];
    if let (Some((x, y, w, h)), Some((sw, sh))) = (options.crop, size) {
        let (x, y) = (x.min(sw), y.min(sh));
        let (w, h) = (w.min(sw - x), h.min(sh - y));
        parts.push(format!("videocrop left={x} top={y} right={} bottom={}", sw - x - w, sh - y - h));
    }
    if options.fps > 0 {
        parts.push(format!("videorate drop-only=true max-rate={}", options.fps));
    }
    parts.push("videoconvert ! video/x-raw,format=BGRA ! appsink name=sink sync=false max-buffers=2 drop=true".into());
    parts.join(" ! ")
}

#[cfg(windows)]
#[path = "screen_capture_windows.rs"]
mod wgc;

#[cfg(target_os = "macos")]
#[path = "screen_capture_mac.rs"]
mod mac;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::gst::{GstScreen, ScreenPull};
    use crate::screen_portal;

    pub(super) fn start(options: &CaptureOptions, handlers: CaptureHandlers) -> Result<CaptureSession, String> {
        let pointer = options.cursor == CaptureCursor::Embedded;
        // O cursor à parte: no X11, pelo XFixes, com a origem da área ou da janela.
        let mut cursor_origin = None;
        let (description, portal, backend) = match &options.target {
            CaptureTarget::Choose { monitors, windows } => {
                let types = if *monitors { screen_portal::SOURCE_MONITOR } else { 0 } | if *windows { screen_portal::SOURCE_WINDOW } else { 0 };
                let cursor = if pointer { screen_portal::CURSOR_EMBEDDED } else { screen_portal::CURSOR_HIDDEN };
                let stream = screen_portal::open(types.max(1), cursor, &options.restore_token)?;
                let source = pipewire_source(Some(std::os::fd::AsRawFd::as_raw_fd(&stream.fd)), stream.node);
                (pipeline(&source, options, stream.size), Some(stream), "portal")
            }
            CaptureTarget::PipeWireNode(node) => (pipeline(&pipewire_source(None, *node), options, None), None, "pipewire"),
            CaptureTarget::Area { x, y, width, height } => {
                x11_only()?;
                let (w, h) = ((*width).max(1) as i32, (*height).max(1) as i32);
                let source = format!(
                    "ximagesrc startx={} starty={} endx={} endy={} use-damage=false show-pointer={pointer}{}",
                    x.max(&0),
                    y.max(&0),
                    x.max(&0) + w - 1,
                    y.max(&0) + h - 1,
                    framerate(options.fps)
                );
                cursor_origin = Some(crate::x11_cursor::Origin::Area((*x).max(0), (*y).max(0)));
                (pipeline(&source, options, Some((w as u32, h as u32))), None, "x11")
            }
            CaptureTarget::Window(id) => {
                x11_only()?;
                let source = format!("ximagesrc xid={id} use-damage=false show-pointer={pointer}{}", framerate(options.fps));
                cursor_origin = Some(crate::x11_cursor::Origin::Window(*id));
                (pipeline(&source, options, None), None, "x11")
            }
        };
        let mut screen = GstScreen::open(&description)?;
        let restore_token = portal.as_ref().map(|p| p.restore_token.clone()).unwrap_or_default();
        let stop = Arc::new(AtomicBool::new(false));
        let frames = Arc::new(AtomicU64::new(0));
        let (stop_t, frames_t) = (stop.clone(), frames.clone());
        let CaptureHandlers { mut frame, ended } = handlers;
        let separate = options.cursor == CaptureCursor::Separate;
        let cursor_origin = cursor_origin.filter(|_| separate);
        let thread = std::thread::Builder::new()
            .name("aylis-screen-capture".into())
            .spawn(move || {
                // A sessão do portal fica viva enquanto a captura roda (soltar fecha).
                let _portal = portal;
                let mut result = None;
                // A conexão do X para o cursor, nesta thread.
                let mut cursors = cursor_origin.and_then(crate::x11_cursor::CursorReader::open);
                while !stop_t.load(Ordering::SeqCst) {
                    let mut deliver = |s: &crate::gst::ScreenSample| {
                        let index = frames_t.fetch_add(1, Ordering::Relaxed);
                        let cursor = cursors.as_mut().and_then(|c| c.read());
                        frame(&CapturedFrame { width: s.width, height: s.height, pixels: s.pixels, time_ns: s.time_ns, index, cursor: cursor.as_ref(), changed: None });
                    };
                    match screen.pull(100, &mut deliver) {
                        Ok(()) | Err(ScreenPull::Idle) => {}
                        Err(ScreenPull::Ended(e)) => {
                            result = Some(e);
                            break;
                        }
                    }
                }
                drop(screen);
                // Parado pelo app: sem erro.
                ended(result.flatten());
            })
            .map_err(|e| e.to_string())?;
        Ok(CaptureSession { stop, thread: Some(thread), restore_token, backend, frames })
    }

    /// O `pipewiresrc` de um nó, pela conexão `fd` (a do portal) ou pela padrão. O tipo do fluxo
    /// (`media.type`) vai junto: sem ele, o WirePlumber 0.5 não liga o nó ("target not found").
    fn pipewire_source(fd: Option<i32>, node: u32) -> String {
        let fd = fd.map(|fd| format!("fd={fd} ")).unwrap_or_default();
        format!("pipewiresrc {fd}path={node} do-timestamp=true always-copy=true stream-properties=\"p,media.type=Video,media.category=Capture,media.role=Screen\"")
    }

    /// O `ximagesrc` lê a tela do X: numa sessão Wayland, o XWayland não tem as janelas nativas.
    fn x11_only() -> Result<(), String> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty()) || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"));
        if wayland {
            return Err(aylis_core::messages::t("no Wayland, a tela a capturar é escolhida pelo sistema (source = choose)"));
        }
        Ok(())
    }

    fn framerate(fps: u32) -> String {
        if fps > 0 { format!(" ! video/x-raw,framerate={fps}/1") } else { String::new() }
    }
}

/// A fonte da captura do componente [`ScreenCapture`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenSource {
    /// O usuário escolhe um monitor ou uma janela na tela do sistema.
    #[default]
    Choose,
    /// O usuário escolhe um monitor.
    ChooseMonitor,
    /// O usuário escolhe uma janela.
    ChooseWindow,
    /// A área `area_x`, `area_y`, `area_width`, `area_height` (X11, Windows e macOS).
    Area,
    /// A janela `window` de outro programa (X11, Windows e macOS).
    Window,
}

impl aylis_core::prop::PropEnum for ScreenSource {
    const NAMES: &'static [&'static str] = &["choose", "choose_monitor", "choose_window", "area", "window"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Choose, Self::ChooseMonitor, Self::ChooseWindow, Self::Area, Self::Window].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O último quadro, para a prévia (só com `preview` ligado).
type Latest = Arc<Mutex<Option<crate::Frame>>>;
/// O tratador dos quadros que o app pôs ([`ScreenCapture::set_frame_handler`]).
type Handler = Arc<Mutex<Option<Box<dyn FnMut(&CapturedFrame) + Send>>>>;

/// A captura contínua da tela (o monitor, uma janela ou uma área), com a prévia do que está
/// sendo capturado. `active` começa e para. O app recebe os quadros (BGRA, com o instante de
/// cada um) por [`ScreenCapture::set_frame_handler`], numa thread da captura; o `on_start`
/// traz a autorização para a próxima vez (guarde no `restore_token`).
pub struct ScreenCapture {
    pub base: ControlBase,
    /// O que capturar: o que o usuário escolher na tela do sistema (`choose`, `choose_monitor`,
    /// `choose_window`), a área ou a janela de outro programa.
    pub source: ScreenSource,
    /// A esquerda da área, em pixels da tela (com `source = area`).
    pub area_x: i32,
    /// O topo da área, em pixels da tela (com `source = area`).
    pub area_y: i32,
    /// A largura da área, em pixels (com `source = area`).
    pub area_width: u32,
    /// A altura da área, em pixels (com `source = area`).
    pub area_height: u32,
    /// A janela de outro programa (o `id` do `SystemWindow`), com `source = window`.
    pub window: i64,
    pub cursor: CaptureCursor,
    /// Quadros por segundo no máximo (0: os que o sistema mandar).
    pub fps: u32,
    /// Dizer a quem recebe os quadros o que mudou em cada um ([`CapturedFrame::changed`]).
    pub changes: bool,
    /// A autorização guardada do portal: com ela, não pergunta de novo.
    pub restore_token: String,
    /// Começa a capturar (e para, desligado).
    pub active: bool,
    /// Mostra o último quadro no componente.
    pub preview: bool,
    session: RefCell<Option<CaptureSession>>,
    latest: Latest,
    handler: Handler,
    /// Cada vez que liga, um número novo: o resultado de uma captura antiga não vale.
    generation: std::cell::Cell<u64>,
    error: RefCell<Option<String>>,
}

impl Default for ScreenCapture {
    fn default() -> Self {
        Self {
            base: ControlBase::new(320.0, 180.0),
            source: ScreenSource::Choose,
            area_x: 0,
            area_y: 0,
            area_width: 1280,
            area_height: 720,
            window: 0,
            cursor: CaptureCursor::Embedded,
            fps: 0,
            changes: false,
            restore_token: String::new(),
            active: false,
            preview: true,
            session: RefCell::default(),
            latest: Latest::default(),
            handler: Handler::default(),
            generation: std::cell::Cell::new(0),
            error: RefCell::default(),
        }
    }
}

impl ScreenCapture {
    /// Põe quem recebe os quadros (na thread da captura; não mexa na tela ali: volte por
    /// `post`). Vale para a captura em andamento e as próximas.
    pub fn set_frame_handler(ui: &Ui, id: ComponentId, handler: impl FnMut(&CapturedFrame) + Send + 'static) {
        if let Some(c) = ui.get::<ScreenCapture>(id) {
            *c.handler.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(handler));
        }
    }

    /// Quantos quadros a captura em andamento recebeu.
    pub fn frames(ui: &Ui, id: ComponentId) -> u64 {
        ui.get::<ScreenCapture>(id).and_then(|c| c.session.borrow().as_ref().map(CaptureSession::frames)).unwrap_or(0)
    }

    /// O último quadro (com `preview` ligado).
    pub fn frame(ui: &Ui, id: ComponentId) -> Option<crate::Frame> {
        ui.get::<ScreenCapture>(id).and_then(|c| c.latest.lock().ok().and_then(|f| f.clone()))
    }

    fn options(&self) -> CaptureOptions {
        let target = match self.source {
            ScreenSource::Choose => CaptureTarget::Choose { monitors: true, windows: true },
            ScreenSource::ChooseMonitor => CaptureTarget::Choose { monitors: true, windows: false },
            ScreenSource::ChooseWindow => CaptureTarget::Choose { monitors: false, windows: true },
            ScreenSource::Area => CaptureTarget::Area { x: self.area_x, y: self.area_y, width: self.area_width, height: self.area_height },
            ScreenSource::Window => CaptureTarget::Window(self.window.max(0) as u64),
        };
        CaptureOptions { target, cursor: self.cursor, fps: self.fps, restore_token: self.restore_token.clone(), crop: None, changes: self.changes }
    }

    /// Liga ou desliga conforme `active`. A escolha no portal espera o usuário: numa thread, e
    /// o resultado volta à tela por `post`.
    fn sync(&mut self, ctx: &mut EventCtx<'_>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        if let Some(old) = self.session.borrow_mut().take() {
            // Parar espera a thread da captura: fora da tela.
            std::thread::spawn(move || old.stop());
        }
        *self.error.borrow_mut() = None;
        if !self.active || ctx.ui.design_mode() {
            ctx.repaint();
            return;
        }
        let options = self.options();
        let (latest, handler, preview) = (self.latest.clone(), self.handler.clone(), self.preview);
        let (poster, id) = (ctx.ui.poster(), ctx.id);
        let ended_poster = poster.clone();
        std::thread::spawn(move || {
            let repaint = poster.clone();
            let last_repaint = Arc::new(AtomicU64::new(0));
            let frame = Box::new(move |f: &CapturedFrame| {
                if let Some(h) = handler.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    h(f);
                }
                if preview {
                    if let Ok(mut l) = latest.lock() {
                        *l = Some(crate::Frame::bgra(f.width, f.height, f.pixels.to_vec(), f.time_ns as f64 / 1e9));
                    }
                    // A prévia pinta no máximo 30 vezes por segundo.
                    let at = f.time_ns / 33_000_000;
                    if last_repaint.swap(at, Ordering::Relaxed) != at {
                        repaint.post(move |ui| ui.damage(id));
                    }
                }
            });
            let ended = Box::new(move |e: Option<String>| {
                ended_poster.post(move |ui| {
                    if ui.get::<ScreenCapture>(id).is_some_and(|c| c.generation.get() == generation) {
                        if let Some(c) = ui.get_mut::<ScreenCapture>(id) {
                            c.session.borrow_mut().take();
                            c.active = false;
                        }
                        let _ = match e {
                            Some(e) => ui.fire(id, "on_error", &EventArgs::Text(e)),
                            None => ui.fire(id, "on_stop", &EventArgs::None),
                        };
                        ui.damage(id);
                    }
                });
            });
            let result = capture_screen(&options, CaptureHandlers { frame, ended });
            poster.post(move |ui| {
                let current = ui.get::<ScreenCapture>(id).is_some_and(|c| c.generation.get() == generation);
                match result {
                    Ok(session) if current => {
                        let token = session.restore_token().to_string();
                        if let Some(c) = ui.get_mut::<ScreenCapture>(id) {
                            if !token.is_empty() {
                                c.restore_token = token.clone();
                            }
                            *c.session.borrow_mut() = Some(session);
                        }
                        ui.fire(id, "on_start", &EventArgs::Text(token));
                    }
                    // Desligado (ou religado) enquanto o usuário escolhia: esta não vale.
                    Ok(session) => {
                        std::thread::spawn(move || session.stop());
                    }
                    Err(e) if current => {
                        if let Some(c) = ui.get_mut::<ScreenCapture>(id) {
                            *c.error.borrow_mut() = Some(e.clone());
                            c.active = false;
                        }
                        ui.fire(id, "on_error", &EventArgs::Text(e));
                    }
                    Err(_) => {}
                }
                ui.damage(id);
            });
        });
        ctx.repaint();
    }
}

impl Component for ScreenCapture {
    fn class_name(&self) -> &'static str {
        "ScreenCapture"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        source: ScreenSource => "Behavior",
        area_x: i32 => "Behavior",
        area_y: i32 => "Behavior",
        area_width: u32 => "Behavior",
        area_height: u32 => "Behavior",
        window: i64 => "Behavior",
        cursor: CaptureCursor => "Behavior",
        fps: u32 => "Behavior",
        changes: bool => "Behavior",
        restore_token: String => "Behavior",
        active: bool => "Behavior",
        preview: bool => "Appearance";
        events: on_start: String, on_stop: (), on_error: String
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "active" => self.sync(ctx),
            "preview" => {
                if !self.preview {
                    *self.latest.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                ctx.repaint();
            }
            _ => {}
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        canvas.fill_rect(r, 4.0, &aylis_core::Brush::Solid(ctx.theme.color("surface")));
        let frame = if self.preview { self.latest.lock().ok().and_then(|f| f.clone()) } else { None };
        if let Some(f) = frame.as_ref().and_then(|f| f.size().map(|s| (f, s))) {
            let (f, size) = f;
            // Inteiro, sem cortar, no meio.
            let scale = (r.width / size.width).min(r.height / size.height);
            let (w, h) = (size.width * scale, size.height * scale);
            let dest = RectF::new(r.x + (r.width - w) / 2.0, r.y + (r.height - h) / 2.0, w, h);
            f.draw(canvas, RectF::new(0.0, 0.0, size.width, size.height), dest, 1.0);
            return;
        }
        let mut t = ctx.text_style();
        t.color = ctx.theme.color("text_muted");
        let text = match self.error.borrow().as_ref() {
            Some(e) => format!("⚠ {e}"),
            None if self.active => aylis_core::messages::t("capturando a tela"),
            None => aylis_core::messages::t("captura da tela"),
        };
        canvas.draw_text(&text, r.inflate(-8.0), &t);
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        if let Some(s) = self.session.get_mut().take() {
            std::thread::spawn(move || s.stop());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pipeline_crops_limits_the_rate_and_ends_in_bgra() {
        let mut o = CaptureOptions { crop: Some((100, 50, 640, 480)), fps: 30, ..Default::default() };
        let p = pipeline("ximagesrc", &o, Some((1920, 1080)));
        assert_eq!(p, "ximagesrc ! videocrop left=100 top=50 right=1180 bottom=550 ! videorate drop-only=true max-rate=30 ! videoconvert ! video/x-raw,format=BGRA ! appsink name=sink sync=false max-buffers=2 drop=true");
        // O pedaço maior que a fonte fica dentro dela.
        o.crop = Some((1800, 1000, 640, 480));
        assert!(pipeline("x", &o, Some((1920, 1080))).contains("videocrop left=1800 top=1000 right=0 bottom=0"));
        // Sem o tamanho da fonte, sem corte.
        assert!(!pipeline("x", &o, None).contains("videocrop"));
    }
}
