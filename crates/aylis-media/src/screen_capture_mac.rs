//! A captura da tela no macOS pelo ScreenCaptureKit (macOS 12.3 ou mais novo, carregado na hora:
//! num sistema mais velho o app abre e a captura avisa). O `SCStream` entrega cada quadro numa
//! fila própria, em BGRA, com o instante no relógio da máquina (o mesmo do
//! [`monotonic_ns`](crate::monotonic_ns) e, por ele, do som gravado junto).
//!
//! - **Escolher** (`Choose`): o monitor principal (a tela de escolha do sistema só existe no
//!   macOS 14, e pede a janela do app).
//! - **Área**: o monitor onde fica o meio dela, cortado na área (em pixels, como as janelas do
//!   `SystemWindow`: os pontos do macOS vezes a escala do monitor).
//! - **Janela**: a janela de outro programa pelo número dela (o `kCGWindowNumber`), mesmo coberta.
//! - **Cursor**: desenhado pelo sistema (`embedded`), fora (`hidden`) ou à parte (`separate`: só
//!   a posição, pelo `CGEvent`; a imagem do cursor não vem).
//!
//! A primeira captura pede a permissão de gravação da tela (Ajustes do Sistema → Privacidade e
//! Segurança); sem ela, o erro diz onde dar.

use std::ffi::{CString, c_char, c_void};

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send, msg_send_id, mutability};
use objc2_foundation::{CGPoint, CGRect, CGSize};

use super::*;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: o mesmo leiaute do `CMTime` do CoreMedia (struct anônima: "?").
unsafe impl Encode for CMTime {
    const ENCODING: Encoding = Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetImageBuffer(buffer: *mut c_void) -> *mut c_void;
    fn CMSampleBufferGetPresentationTimeStamp(buffer: *mut c_void) -> CMTime;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferLockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: *mut c_void) -> *mut u8;
    fn CVPixelBufferGetBytesPerRow(buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetDataSize(buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetWidth(buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetHeight(buffer: *mut c_void) -> usize;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayCopyDisplayMode(display: u32) -> *mut c_void;
    fn CGDisplayModeGetPixelWidth(mode: *mut c_void) -> usize;
    fn CGDisplayModeRelease(mode: *mut c_void);
    fn CGEventCreate(source: *mut c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(obj: *const c_void);
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dispatch_queue_create(label: *const c_char, attr: *mut c_void) -> *mut c_void;
    fn dispatch_release(object: *mut c_void);
}

/// O `kCVPixelFormatType_32BGRA` ("BGRA").
const PIXEL_BGRA: u32 = u32::from_be_bytes(*b"BGRA");

/// O que a fila do ScreenCaptureKit usa a cada quadro.
struct Shared {
    frame: std::sync::Mutex<Box<dyn FnMut(&CapturedFrame) + Send>>,
    frames: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    /// O cursor à parte: a origem da captura em pontos e a escala (pixels por ponto).
    cursor: Option<(f64, f64, f64)>,
    min_gap_ns: u64,
    last_ns: AtomicU64,
    pixels: std::sync::Mutex<Vec<u8>>,
}

declare_class!(
    /// Quem recebe os quadros do `SCStream` (o protocolo `SCStreamOutput`).
    struct StreamOutput;

    // SAFETY: subclasse do `NSObject`, sem `Drop` próprio; o estado vai nos ivars.
    unsafe impl ClassType for StreamOutput {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "AylisScreenStreamOutput";
    }

    impl DeclaredClass for StreamOutput {
        type Ivars = Arc<Shared>;
    }

    // SAFETY: a assinatura do `stream:didOutputSampleBuffer:ofType:` do `SCStreamOutput` (o
    // `CMSampleBufferRef` como ponteiro e o `SCStreamOutputType` como `NSInteger`).
    unsafe impl StreamOutput {
        #[method(stream:didOutputSampleBuffer:ofType:)]
        fn did_output(&self, _stream: *mut AnyObject, sample: *mut c_void, kind: isize) {
            // 0: a tela (1 e 2 são o som).
            if kind == 0 {
                deliver(self.ivars(), sample);
            }
        }
    }

    // SAFETY: o `NSObject` já cumpre o protocolo.
    unsafe impl NSObjectProtocol for StreamOutput {}
);

impl StreamOutput {
    fn new(shared: Arc<Shared>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(shared);
        // SAFETY: o `init` do `NSObject`, com as variáveis já postas.
        let output: Retained<Self> = unsafe { msg_send_id![super(this), init] };
        // O ScreenCaptureKit confere o protocolo: a classe passa a dizer que o segue.
        let protocol_name = CString::new("SCStreamOutput").unwrap_or_default();
        // SAFETY: a classe é a declarada acima; o protocolo, o do ScreenCaptureKit carregado
        // (nulo sem ele, e então nada muda).
        unsafe {
            let protocol = objc2::ffi::objc_getProtocol(protocol_name.as_ptr());
            if !protocol.is_null() {
                objc2::ffi::class_addProtocol(Self::class() as *const AnyClass as *mut objc2::ffi::objc_class, protocol);
            }
        }
        output
    }
}

/// Um quadro do ScreenCaptureKit para o app: os pixels (sem o espaço do fim das linhas), o
/// instante e o cursor.
fn deliver(shared: &Shared, sample: *mut c_void) {
    if shared.stop.load(Ordering::SeqCst) || sample.is_null() {
        return;
    }
    // SAFETY: a amostra é a que o ScreenCaptureKit entregou, válida durante a chamada; a imagem
    // é lida com o endereço travado e dentro do tamanho que o CoreVideo informa.
    unsafe {
        let image = CMSampleBufferGetImageBuffer(sample);
        // Sem imagem: um quadro de aviso (a tela parada), sem pixels novos.
        if image.is_null() {
            return;
        }
        let time = CMSampleBufferGetPresentationTimeStamp(sample);
        let time_ns = if time.flags & 1 != 0 && time.timescale > 0 { (time.value as i128 * 1_000_000_000 / time.timescale as i128) as u64 } else { crate::monotonic_ns() };
        let last = shared.last_ns.load(Ordering::Relaxed);
        if shared.min_gap_ns > 0 && last != 0 && time_ns < last + shared.min_gap_ns * 9 / 10 {
            return;
        }
        if CVPixelBufferLockBaseAddress(image, 1) != 0 {
            return;
        }
        let (w, h) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image));
        let row = CVPixelBufferGetBytesPerRow(image);
        let base = CVPixelBufferGetBaseAddress(image);
        let line = w * 4;
        let fits = !base.is_null() && row >= line && row.checked_mul(h.saturating_sub(1)).and_then(|r| r.checked_add(line)).is_some_and(|need| need <= CVPixelBufferGetDataSize(image));
        let mut pixels = shared.pixels.lock().unwrap_or_else(|e| e.into_inner());
        if fits {
            pixels.resize(line * h, 0);
            for y in 0..h {
                std::ptr::copy_nonoverlapping(base.add(y * row), pixels.as_mut_ptr().add(y * line), line);
            }
        }
        CVPixelBufferUnlockBaseAddress(image, 1);
        if !fits || w == 0 || h == 0 {
            return;
        }
        shared.last_ns.store(time_ns, Ordering::Relaxed);
        let cursor = shared.cursor.map(|(ox, oy, scale)| {
            let event = CGEventCreate(std::ptr::null_mut());
            let at = if event.is_null() { CGPoint::new(0.0, 0.0) } else { CGEventGetLocation(event) };
            if !event.is_null() {
                CFRelease(event);
            }
            CapturedCursor { x: ((at.x - ox) * scale).round() as i32, y: ((at.y - oy) * scale).round() as i32, visible: true, ..Default::default() }
        });
        let index = shared.frames.fetch_add(1, Ordering::Relaxed);
        let mut frame = shared.frame.lock().unwrap_or_else(|e| e.into_inner());
        frame(&CapturedFrame { width: w as u32, height: h as u32, pixels: &pixels, time_ns, index, cursor: cursor.as_ref(), changed: None });
    }
}

/// Leva os objetos do Objective-C para a thread que segura a captura.
struct SendBox<T>(T);
// SAFETY: os objetos do ScreenCaptureKit (o `SCStream`, o filtro) podem ser usados de qualquer
// thread; o da saída só guarda um `Arc` de coisas `Send` e `Sync`.
unsafe impl<T> Send for SendBox<T> {}

impl<T> SendBox<T> {
    /// Tira o conteúdo (pelo método, a closure leva o envelope inteiro, e não os campos).
    fn into_inner(self) -> T {
        self.0
    }
}

/// Carrega o ScreenCaptureKit (macOS 12.3+). `false` num macOS mais velho.
fn load_framework() -> bool {
    static LOADED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LOADED.get_or_init(|| {
        let path = CString::new("/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit").unwrap_or_default();
        // SAFETY: o caminho do framework do sistema; o `RTLD_NOW` (2) liga tudo na hora.
        let handle = unsafe { dlopen(path.as_ptr(), 2) };
        !handle.is_null() && AnyClass::get("SCStream").is_some()
    })
}

/// Espera um bloco de conclusão do ScreenCaptureKit (com um prazo).
fn wait<T>(rx: std::sync::mpsc::Receiver<T>) -> Result<T, String> {
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_| aylis_core::messages::t("O macOS não respondeu à captura da tela."))
}

/// A mensagem de um `NSError` (vazia sem ele).
///
/// # Safety
/// `error` é nulo ou um `NSError`.
unsafe fn error_text(error: *mut AnyObject) -> String {
    if error.is_null() {
        return String::new();
    }
    // SAFETY: o `localizedDescription` de um `NSError` é um `NSString`.
    unsafe {
        let text: *mut AnyObject = msg_send![error, localizedDescription];
        if text.is_null() {
            return String::new();
        }
        let utf8: *const c_char = msg_send![text, UTF8String];
        if utf8.is_null() { String::new() } else { std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

/// O que o ScreenCaptureKit vê agora: os monitores e as janelas (o `SCShareableContent`, retido:
/// solte com `release`).
fn shareable_content() -> Result<*mut AnyObject, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<SendBox<*mut AnyObject>, String>>();
    let tx = std::sync::Mutex::new(Some(tx));
    let block = block2::RcBlock::new(move |content: *mut AnyObject, error: *mut AnyObject| {
        // SAFETY: o conteúdo é retido para viver além do bloco; o erro só é lido.
        let result = unsafe {
            if content.is_null() {
                let text = error_text(error);
                Err(aylis_core::messages::tf(
                    "Sem a permissão de gravação da tela: dê em Ajustes do Sistema → Privacidade e Segurança → Gravação da Tela ({0}).",
                    &[&text],
                ))
            } else {
                let _: *mut AnyObject = msg_send![content, retain];
                Ok(SendBox(content))
            }
        };
        if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
            let _ = tx.send(result);
        }
    });
    // SAFETY: o método de classe do `SCShareableContent`, com o bloco de conclusão.
    unsafe {
        let _: () = msg_send![
            AnyClass::get("SCShareableContent").ok_or("ScreenCaptureKit")?,
            getShareableContentExcludingDesktopWindows: false,
            onScreenWindowsOnly: false,
            completionHandler: &*block
        ];
    }
    wait(rx)?.map(SendBox::into_inner)
}

/// Os itens de um `NSArray`.
///
/// # Safety
/// `array` é um `NSArray`.
unsafe fn items(array: *mut AnyObject) -> Vec<*mut AnyObject> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: `count` e `objectAtIndex:` de um `NSArray`, dentro do tamanho.
    unsafe {
        let count: usize = msg_send![array, count];
        (0..count).map(|i| msg_send![array, objectAtIndex: i]).collect()
    }
}

/// A escala (pixels por ponto) de um monitor.
fn display_scale(display_id: u32, points_wide: f64) -> f64 {
    // SAFETY: o modo do monitor, solto em seguida.
    let pixels = unsafe {
        let mode = CGDisplayCopyDisplayMode(display_id);
        if mode.is_null() {
            return 1.0;
        }
        let pixels = CGDisplayModeGetPixelWidth(mode);
        CGDisplayModeRelease(mode);
        pixels
    };
    if points_wide > 0.0 && pixels > 0 { pixels as f64 / points_wide } else { 1.0 }
}

pub(super) fn start(options: &CaptureOptions, handlers: CaptureHandlers) -> Result<CaptureSession, String> {
    if !load_framework() {
        return Err(aylis_core::messages::t("A captura da tela pede o macOS 12.3 ou mais novo."));
    }
    let content = shareable_content()?;
    // SAFETY: tudo abaixo são mensagens documentadas do ScreenCaptureKit sobre os objetos que ele
    // devolveu (retidos enquanto usados); o conteúdo é solto no fim.
    let built = unsafe { build(options, content) };
    // SAFETY: o conteúdo retido em `shareable_content`.
    unsafe {
        let _: () = msg_send![content, release];
    }
    let (filter, config, cursor_origin) = built?;
    let stop = Arc::new(AtomicBool::new(false));
    let frames = Arc::new(AtomicU64::new(0));
    let CaptureHandlers { frame, ended } = handlers;
    let shared = Arc::new(Shared {
        frame: std::sync::Mutex::new(frame),
        frames: frames.clone(),
        stop: stop.clone(),
        cursor: cursor_origin.filter(|_| options.cursor == CaptureCursor::Separate),
        min_gap_ns: if options.fps > 0 { 1_000_000_000 / options.fps as u64 } else { 0 },
        last_ns: AtomicU64::new(0),
        pixels: std::sync::Mutex::new(Vec::new()),
    });
    let output = StreamOutput::new(shared);
    // SAFETY: o `SCStream` com o filtro e a configuração montados; a fila serial é criada aqui e
    // solta quando a captura acaba; o objeto da saída vive até o fim (guardado na thread).
    let (stream, queue) = unsafe {
        let stream: *mut AnyObject = msg_send![AnyClass::get("SCStream").ok_or("SCStream")?, alloc];
        let stream: *mut AnyObject = msg_send![stream, initWithFilter: filter, configuration: config, delegate: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![filter, release];
        let _: () = msg_send![config, release];
        if stream.is_null() {
            return Err(aylis_core::messages::t("O macOS recusou a captura da tela."));
        }
        let label = CString::new("aylis.screen-capture").unwrap_or_default();
        let queue = dispatch_queue_create(label.as_ptr(), std::ptr::null_mut());
        let mut error: *mut AnyObject = std::ptr::null_mut();
        // O seletor pelo nome (o `type:` é palavra do Rust; o `r#type` iria escrito no seletor).
        // A fila é um objeto do Objective-C (o `dispatch_queue_t`).
        let selector = objc2::runtime::Sel::register("addStreamOutput:type:sampleHandlerQueue:error:");
        let added: objc2::runtime::Bool = objc2::runtime::MessageReceiver::send_message(
            stream,
            selector,
            (&*output, 0isize, queue as *mut AnyObject, &mut error as *mut *mut AnyObject),
        );
        if !added.as_bool() {
            let text = error_text(error);
            let _: () = msg_send![stream, release];
            dispatch_release(queue);
            return Err(text);
        }
        (stream, queue)
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let tx = std::sync::Mutex::new(Some(tx));
    let started = block2::RcBlock::new(move |error: *mut AnyObject| {
        // SAFETY: o erro só é lido.
        let text = unsafe { error_text(error) };
        if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
            let _ = tx.send(text);
        }
    });
    // SAFETY: o `startCaptureWithCompletionHandler:` do `SCStream` criado acima.
    unsafe {
        let _: () = msg_send![stream, startCaptureWithCompletionHandler: &*started];
    }
    let error = wait(rx).unwrap_or_else(|e| e);
    if !error.is_empty() {
        // SAFETY: os objetos criados acima, soltos uma vez.
        unsafe {
            let _: () = msg_send![stream, release];
            dispatch_release(queue);
        }
        return Err(error);
    }
    let moved = SendBox((stream, queue, output));
    let stop_t = stop.clone();
    let thread = std::thread::Builder::new()
        .name("aylis-screen-capture".into())
        .spawn(move || {
            let (stream, queue, output) = moved.into_inner();
            while !stop_t.load(Ordering::SeqCst) {
                std::thread::park_timeout(std::time::Duration::from_millis(100));
            }
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let tx = std::sync::Mutex::new(Some(tx));
            let stopped = block2::RcBlock::new(move |_error: *mut AnyObject| {
                if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
                    let _ = tx.send(());
                }
            });
            // SAFETY: o `SCStream` desta captura, parado e solto uma vez; a fila e a saída
            // depois dele (nenhum quadro chega depois do `stopCapture` concluído).
            unsafe {
                let _: () = msg_send![stream, stopCaptureWithCompletionHandler: &*stopped];
                let _ = wait(rx);
                let _: () = msg_send![stream, release];
                dispatch_release(queue);
            }
            drop(output);
            ended(None);
        })
        .map_err(|e| e.to_string())?;
    Ok(CaptureSession { stop, thread: Some(thread), restore_token: String::new(), backend: "screencapturekit", frames })
}

/// O filtro e a configuração (retidos) da captura pedida, e a origem dela em pontos com a
/// escala (para o cursor à parte).
///
/// # Safety
/// `content` é o `SCShareableContent` retido.
unsafe fn build(options: &CaptureOptions, content: *mut AnyObject) -> Result<(*mut AnyObject, *mut AnyObject, Option<(f64, f64, f64)>), String> {
    // SAFETY: mensagens documentadas do ScreenCaptureKit sobre os objetos dele.
    unsafe {
        let displays = items(msg_send![content, displays]);
        let config: *mut AnyObject = msg_send![AnyClass::get("SCStreamConfiguration").ok_or("SCStreamConfiguration")?, new];
        let _: () = msg_send![config, setPixelFormat: PIXEL_BGRA];
        let _: () = msg_send![config, setShowsCursor: options.cursor == CaptureCursor::Embedded];
        let _: () = msg_send![config, setQueueDepth: 5isize];
        if options.fps > 0 {
            let _: () = msg_send![config, setMinimumFrameInterval: CMTime { value: 1, timescale: options.fps as i32, flags: 1, epoch: 0 }];
        }
        let display_info = |display: *mut AnyObject| -> (u32, CGRect, f64) {
            let id: u32 = msg_send![display, displayID];
            let frame: CGRect = msg_send![display, frame];
            (id, frame, display_scale(id, frame.size.width))
        };
        let filter_class = AnyClass::get("SCContentFilter").ok_or("SCContentFilter")?;
        let empty: *mut AnyObject = msg_send![objc2::class!(NSArray), array];
        let size = |config: *mut AnyObject, width: f64, height: f64| {
            let _: () = msg_send![config, setWidth: width.round().max(1.0) as usize];
            let _: () = msg_send![config, setHeight: height.round().max(1.0) as usize];
        };
        match &options.target {
            CaptureTarget::Choose { .. } => {
                let main = CGMainDisplayID();
                let display = displays.iter().copied().find(|&d| display_info(d).0 == main).or(displays.first().copied()).ok_or_else(|| aylis_core::messages::t("Nenhum monitor para capturar."))?;
                let (_, frame, scale) = display_info(display);
                size(config, frame.size.width * scale, frame.size.height * scale);
                let filter: *mut AnyObject = msg_send![filter_class, alloc];
                let filter: *mut AnyObject = msg_send![filter, initWithDisplay: display, excludingWindows: empty];
                Ok((filter, config, Some((frame.origin.x, frame.origin.y, scale))))
            }
            CaptureTarget::Area { x, y, width, height } => {
                // O monitor onde fica o meio da área (em pixels: os pontos vezes a escala dele).
                let (cx, cy) = (*x as f64 + *width as f64 / 2.0, *y as f64 + *height as f64 / 2.0);
                let found = displays.iter().copied().map(|d| (d, display_info(d))).find(|(_, (_, f, s))| {
                    let (px, py) = (f.origin.x * s, f.origin.y * s);
                    cx >= px && cx < px + f.size.width * s && cy >= py && cy < py + f.size.height * s
                });
                let (display, (_, frame, scale)) = found.ok_or_else(|| aylis_core::messages::t("A área está fora dos monitores."))?;
                let source = CGRect::new(
                    CGPoint::new(*x as f64 / scale - frame.origin.x, *y as f64 / scale - frame.origin.y),
                    CGSize::new(*width as f64 / scale, *height as f64 / scale),
                );
                let _: () = msg_send![config, setSourceRect: source];
                size(config, *width as f64, *height as f64);
                let filter: *mut AnyObject = msg_send![filter_class, alloc];
                let filter: *mut AnyObject = msg_send![filter, initWithDisplay: display, excludingWindows: empty];
                Ok((filter, config, Some((frame.origin.x + source.origin.x, frame.origin.y + source.origin.y, scale))))
            }
            CaptureTarget::Window(id) => {
                let windows = items(msg_send![content, windows]);
                let window = windows
                    .into_iter()
                    .find(|&w| {
                        let wid: u32 = msg_send![w, windowID];
                        wid as u64 == *id
                    })
                    .ok_or_else(|| aylis_core::messages::t("A janela {id} não pode ser capturada: {error}").replace("{id}", &id.to_string()).replace("{error}", ""))?;
                let frame: CGRect = msg_send![window, frame];
                let scale = displays.first().map_or(1.0, |&d| display_info(d).2);
                size(config, frame.size.width * scale, frame.size.height * scale);
                let filter: *mut AnyObject = msg_send![filter_class, alloc];
                let filter: *mut AnyObject = msg_send![filter, initWithDesktopIndependentWindow: window];
                Ok((filter, config, Some((frame.origin.x, frame.origin.y, scale))))
            }
            CaptureTarget::PipeWireNode(_) => {
                let _: () = msg_send![config, release];
                Err(aylis_core::messages::t("O PipeWire só existe no Linux."))
            }
        }
    }
}
