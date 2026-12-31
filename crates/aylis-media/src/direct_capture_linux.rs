//! A captura direta no Linux: um fluxo do PipeWire, com o cursor (`SPA_META_Cursor`) e as áreas
//! alteradas (`SPA_META_VideoDamage`) que o compositor manda junto de cada quadro. A `libpipewire`
//! é carregada na hora: compilar não pede nada, e sem ela o erro diz.

use super::*;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::{IntoRawFd, RawFd};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Instant;

type Ptr = *mut c_void;

/// Quantas áreas alteradas por quadro cabem no aviso.
const DAMAGE: usize = 16;
/// O maior cursor aceito, em pixels de lado: fora da faixa pedida, o compositor não manda o cursor.
const CURSOR: usize = 1024;

struct Api {
    init: unsafe extern "C" fn(*mut c_int, *mut c_void),
    loop_new: unsafe extern "C" fn(*const c_char, Ptr) -> Ptr,
    loop_destroy: unsafe extern "C" fn(Ptr),
    loop_get: unsafe extern "C" fn(Ptr) -> Ptr,
    loop_start: unsafe extern "C" fn(Ptr) -> c_int,
    loop_stop: unsafe extern "C" fn(Ptr),
    context_new: unsafe extern "C" fn(Ptr, Ptr, usize) -> Ptr,
    context_destroy: unsafe extern "C" fn(Ptr),
    context_connect: unsafe extern "C" fn(Ptr, Ptr, usize) -> Ptr,
    context_connect_fd: unsafe extern "C" fn(Ptr, c_int, Ptr, usize) -> Ptr,
    properties: unsafe extern "C" fn(*const c_char) -> Ptr,
    stream_new: unsafe extern "C" fn(Ptr, *const c_char, Ptr) -> Ptr,
    stream_destroy: unsafe extern "C" fn(Ptr),
    stream_listen: unsafe extern "C" fn(Ptr, *mut Hook, *const Events, Ptr),
    stream_connect: unsafe extern "C" fn(Ptr, c_int, u32, c_int, *mut *const c_void, u32) -> c_int,
    stream_params: unsafe extern "C" fn(Ptr, *mut *const c_void, u32) -> c_int,
    dequeue: unsafe extern "C" fn(Ptr) -> *mut PwBuffer,
    queue: unsafe extern "C" fn(Ptr, *mut PwBuffer) -> c_int,
}

fn load() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    // SAFETY: as assinaturas são as dos cabeçalhos do PipeWire 0.3, e a biblioteca fica carregada até
    // o fim do processo.
    API.get_or_init(|| unsafe {
        let library = libc::dlopen(c"libpipewire-0.3.so.0".as_ptr(), libc::RTLD_NOW);
        if library.is_null() {
            return Err(aylis_core::messages::t("O PipeWire não está instalado neste sistema."));
        }
        macro_rules! sym {
            ($name:literal) => {{
                let p = libc::dlsym(library, $name.as_ptr());
                if p.is_null() {
                    return Err(format!("PipeWire: {}", $name.to_string_lossy()));
                }
                std::mem::transmute::<*mut c_void, _>(p)
            }};
        }
        let api = Api {
            init: sym!(c"pw_init"),
            loop_new: sym!(c"pw_thread_loop_new"),
            loop_destroy: sym!(c"pw_thread_loop_destroy"),
            loop_get: sym!(c"pw_thread_loop_get_loop"),
            loop_start: sym!(c"pw_thread_loop_start"),
            loop_stop: sym!(c"pw_thread_loop_stop"),
            context_new: sym!(c"pw_context_new"),
            context_destroy: sym!(c"pw_context_destroy"),
            context_connect: sym!(c"pw_context_connect"),
            context_connect_fd: sym!(c"pw_context_connect_fd"),
            properties: sym!(c"pw_properties_new_string"),
            stream_new: sym!(c"pw_stream_new"),
            stream_destroy: sym!(c"pw_stream_destroy"),
            stream_listen: sym!(c"pw_stream_add_listener"),
            stream_connect: sym!(c"pw_stream_connect"),
            stream_params: sym!(c"pw_stream_update_params"),
            dequeue: sym!(c"pw_stream_dequeue_buffer"),
            queue: sym!(c"pw_stream_queue_buffer"),
        };
        (api.init)(std::ptr::null_mut(), std::ptr::null_mut());
        Ok(api)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// `spa_hook`: a ligação do ouvinte, que a biblioteca preenche.
#[repr(C)]
struct Hook([usize; 6]);

/// `pw_stream_events`, versão 0.
#[repr(C)]
struct Events {
    version: u32,
    destroy: Option<extern "C" fn(Ptr)>,
    state_changed: Option<extern "C" fn(Ptr, c_int, c_int, *const c_char)>,
    control_info: Option<extern "C" fn(Ptr, u32, *const c_void)>,
    io_changed: Option<extern "C" fn(Ptr, u32, Ptr, u32)>,
    param_changed: Option<extern "C" fn(Ptr, u32, *const c_void)>,
    add_buffer: Option<extern "C" fn(Ptr, *mut PwBuffer)>,
    remove_buffer: Option<extern "C" fn(Ptr, *mut PwBuffer)>,
    process: Option<extern "C" fn(Ptr)>,
    drained: Option<extern "C" fn(Ptr)>,
}

static EVENTS: Events = Events {
    version: 0,
    destroy: None,
    state_changed: Some(state_changed),
    control_info: None,
    io_changed: None,
    param_changed: Some(param_changed),
    add_buffer: None,
    remove_buffer: None,
    process: Some(process),
    drained: None,
};

/// O começo do `pw_buffer`.
#[repr(C)]
struct PwBuffer {
    buffer: *const SpaBuffer,
}

#[repr(C)]
struct SpaBuffer {
    metas_len: u32,
    datas_len: u32,
    metas: *const Meta,
    datas: *const Data,
}

#[repr(C)]
struct Meta {
    kind: u32,
    size: u32,
    data: *const u8,
}

#[repr(C)]
struct Data {
    kind: u32,
    flags: u32,
    fd: i64,
    map_offset: u32,
    max_size: u32,
    data: *const u8,
    chunk: *const Chunk,
}

#[repr(C)]
struct Chunk {
    offset: u32,
    size: u32,
    stride: i32,
    flags: i32,
}

const META_DAMAGE: u32 = 3;
const META_CURSOR: u32 = 5;
const CHUNK_CORRUPTED: i32 = 1;

/// A imagem mais nova e o que mudou desde o último `acquire`.
#[derive(Default)]
struct Latest {
    size: (u32, u32),
    swap: bool,
    image: Vec<u8>,
    new_image: bool,
    /// `None`: tudo.
    damage: Option<Vec<ChangedRegion>>,
    cursor: CursorState,
    new_cursor: bool,
    time_ns: u64,
    ended: Option<String>,
}

struct Shared {
    api: &'static Api,
    stream: std::sync::atomic::AtomicPtr<c_void>,
    latest: Mutex<Latest>,
    news: Condvar,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Latest> {
        self.latest.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn end(&self, why: String) {
        self.lock().ended.get_or_insert(why);
        self.news.notify_all();
    }
}

pub(super) struct Capture {
    thread: Ptr,
    context: Ptr,
    stream: Ptr,
    /// A biblioteca guarda o endereço: não muda de lugar.
    _hook: Box<Hook>,
    shared: Box<Shared>,
    /// A cópia que o app lê.
    front: Vec<u8>,
}

// SAFETY: os objetos do PipeWire são usados só pela thread do laço dele e, aqui, na abertura (antes de
// ela começar) e no `Drop` (depois de ela parar).
unsafe impl Send for Capture {}

/// Desfaz o que já abriu, se a abertura falhar no meio.
impl Drop for Capture {
    fn drop(&mut self) {
        let api = self.shared.api;
        // SAFETY: a thread do laço para antes; o contexto solta a conexão dele, e cada um é solto uma
        // vez.
        unsafe {
            if !self.thread.is_null() {
                (api.loop_stop)(self.thread);
            }
            if !self.stream.is_null() {
                (api.stream_destroy)(self.stream);
            }
            if !self.context.is_null() {
                (api.context_destroy)(self.context);
            }
            if !self.thread.is_null() {
                (api.loop_destroy)(self.thread);
            }
        }
    }
}

impl Capture {
    pub fn open(source: DirectSource) -> Result<Self, DirectCaptureError> {
        let DirectSource::PipeWireNode { node, remote } = source else {
            return Err(aylis_core::messages::t("no Wayland, a tela a capturar é escolhida pelo sistema (source = choose)").into());
        };
        let api = load()?;
        let failed = |what: &str| DirectCaptureError::Failed(format!("PipeWire: {what}: {}", std::io::Error::last_os_error()));
        let shared = Box::new(Shared { api, stream: Default::default(), latest: Mutex::default(), news: Condvar::new() });
        let mut me = Self { thread: std::ptr::null_mut(), context: std::ptr::null_mut(), stream: std::ptr::null_mut(), _hook: Box::new(Hook([0; 6])), shared, front: Vec::new() };
        // SAFETY: a API do PipeWire com objetos criados aqui; a thread só começa no fim, então nada
        // corre em paralelo. O `shared` e o gancho moram em caixas que vivem mais que o fluxo.
        unsafe {
            me.thread = (api.loop_new)(c"aylis-screen-capture".as_ptr(), std::ptr::null_mut());
            if me.thread.is_null() {
                return Err(failed("thread_loop"));
            }
            me.context = (api.context_new)((api.loop_get)(me.thread), std::ptr::null_mut(), 0);
            if me.context.is_null() {
                return Err(failed("context"));
            }
            let core = match remote.map(IntoRawFd::into_raw_fd) {
                // A biblioteca fica com o descritor.
                Some(fd) => (api.context_connect_fd)(me.context, fd as RawFd, std::ptr::null_mut(), 0),
                None => (api.context_connect)(me.context, std::ptr::null_mut(), 0),
            };
            if core.is_null() {
                return Err(failed("connect"));
            }
            let properties = (api.properties)(c"media.type=Video media.category=Capture media.role=Screen".as_ptr());
            me.stream = (api.stream_new)(core, c"aylis-screen-capture".as_ptr(), properties);
            if me.stream.is_null() {
                return Err(failed("stream"));
            }
            me.shared.stream.store(me.stream, std::sync::atomic::Ordering::Release);
            (api.stream_listen)(me.stream, &mut *me._hook, &EVENTS, (&raw const *me.shared).cast_mut().cast());
            let format = format_pod();
            let mut params = [format.as_ptr().cast::<c_void>()];
            // Entrada, ligada sozinha, com os quadros mapeados na memória.
            let code = (api.stream_connect)(me.stream, 0, node, 1 | 4, params.as_mut_ptr(), 1);
            if code < 0 {
                return Err(DirectCaptureError::Failed(format!("PipeWire: {}", std::io::Error::from_raw_os_error(-code))));
            }
            if (api.loop_start)(me.thread) < 0 {
                return Err(failed("start"));
            }
        }
        // O tamanho só se sabe com o formato combinado.
        let end = Instant::now() + Duration::from_secs(5);
        let mut latest = me.shared.lock();
        while latest.size == (0, 0) && latest.ended.is_none() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                latest.ended = Some(aylis_core::messages::t("O PipeWire não mandou a imagem da tela."));
                break;
            }
            latest = me.shared.news.wait_timeout(latest, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        if let Some(e) = latest.ended.take() {
            drop(latest);
            return Err(e.into());
        }
        drop(latest);
        Ok(me)
    }

    pub fn size(&self) -> (u32, u32) {
        self.shared.lock().size
    }

    pub fn acquire(&mut self, wait: Duration) -> Result<Option<DirectFrame>, DirectCaptureError> {
        let end = Instant::now() + wait;
        let mut l = self.shared.lock();
        loop {
            if l.ended.is_some() {
                return Err(DirectCaptureError::AccessLost);
            }
            if l.new_image || l.new_cursor {
                break;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            l = self.shared.news.wait_timeout(l, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        let image = std::mem::take(&mut l.new_image);
        let mut changed = None;
        if image {
            changed = l.damage.replace(Vec::new());
            // A cópia do app, só do que mudou: a thread do PipeWire segue escrevendo na outra.
            let (width, height) = l.size;
            let whole = [ChangedRegion { x: 0, y: 0, width, height }];
            let fresh = self.front.len() != l.image.len();
            if fresh {
                self.front = vec![0; l.image.len()];
            }
            let regions = changed.as_deref().filter(|_| !fresh).unwrap_or(&whole);
            copy_regions(&l.image, width as usize * 4, &mut self.front, width as usize * 4, regions, false);
        }
        let cursor = std::mem::take(&mut l.new_cursor).then(|| l.cursor.0.clone());
        Ok(Some(DirectFrame { image, changed, moved: Vec::new(), cursor, time_ns: l.time_ns }))
    }

    pub fn pixels(&mut self) -> Result<&[u8], DirectCaptureError> {
        Ok(&self.front)
    }
}

extern "C" fn state_changed(data: Ptr, _: c_int, state: c_int, error: *const c_char) {
    // SAFETY: o `data` é o `Shared`, vivo enquanto o fluxo existir; o erro é um texto ou nulo.
    let shared = unsafe { &*data.cast::<Shared>() };
    if state <= 0 {
        // SAFETY: como acima.
        let why = if error.is_null() { String::new() } else { unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned() };
        shared.end(format!("PipeWire: {why}"));
    }
}

extern "C" fn param_changed(data: Ptr, id: u32, param: *const c_void) {
    if id != PARAM_FORMAT || param.is_null() {
        return;
    }
    // SAFETY: o `data` é o `Shared`; o parâmetro é um POD, cujo cabeçalho diz o tamanho do corpo.
    let (shared, pod) = unsafe {
        let size = param.cast::<u32>().read_unaligned() as usize;
        (&*data.cast::<Shared>(), std::slice::from_raw_parts(param.cast::<u8>(), 8 + size))
    };
    let Some((size, format)) = read_format(pod) else {
        return shared.end("PipeWire: formato desconhecido".into());
    };
    {
        let mut l = shared.lock();
        if l.size != size {
            l.image = vec![0; size.0 as usize * size.1 as usize * 4];
            l.damage = None;
        }
        l.size = size;
        l.swap = matches!(format, FORMAT_RGBX | FORMAT_RGBA);
    }
    shared.news.notify_all();
    // Com o formato: pede o cursor e as áreas alteradas junto de cada quadro.
    let damage = meta_pod(META_DAMAGE, 16 * DAMAGE, 16, 16 * DAMAGE);
    let cursor_size = |side: usize| 28 + 20 + side * side * 4;
    let cursor = meta_pod(META_CURSOR, cursor_size(64), cursor_size(1), cursor_size(CURSOR));
    let mut params = [damage.as_ptr().cast::<c_void>(), cursor.as_ptr().cast()];
    // SAFETY: na thread do laço, com o fluxo vivo; a biblioteca copia os parâmetros.
    unsafe { (shared.api.stream_params)(shared.stream.load(std::sync::atomic::Ordering::Acquire), params.as_mut_ptr(), 2) };
}

/// Um quadro, ou só o cursor, chegou.
extern "C" fn process(data: Ptr) {
    // SAFETY: o `data` é o `Shared`, vivo enquanto o fluxo existir.
    let shared = unsafe { &*data.cast::<Shared>() };
    let stream = shared.stream.load(std::sync::atomic::Ordering::Acquire);
    loop {
        // SAFETY: na thread do laço, com o fluxo vivo; o quadro é nosso até o `queue`.
        let buffer = unsafe { (shared.api.dequeue)(stream) };
        if buffer.is_null() {
            return;
        }
        // SAFETY: o quadro tem as listas de metadados e de dados com as contagens que ele diz.
        unsafe {
            let spa = &*(*buffer).buffer;
            read_buffer(shared, spa);
            (shared.api.queue)(stream, buffer);
        }
        shared.news.notify_all();
    }
}

/// # Safety
/// O quadro é o que o PipeWire acabou de entregar, ainda não devolvido.
unsafe fn read_buffer(shared: &Shared, spa: &SpaBuffer) {
    // SAFETY: as listas e os tamanhos são os do próprio quadro; o tamanho dos dados é limitado ao
    // mapeado.
    let (metas, frame) = unsafe {
        let metas: Vec<(u32, &[u8])> = list(spa.metas, spa.metas_len).iter().filter(|m| !m.data.is_null()).map(|m| (m.kind, std::slice::from_raw_parts(m.data, m.size as usize))).collect();
        let frame = list(spa.datas, spa.datas_len).first().filter(|d| !d.data.is_null() && !d.chunk.is_null()).and_then(|d| {
            let c = &*d.chunk;
            let bytes = std::slice::from_raw_parts(d.data, d.max_size as usize);
            let offset = c.offset as usize % bytes.len().max(1);
            let end = bytes.len().min(offset + c.size as usize);
            (c.size > 0 && c.flags & CHUNK_CORRUPTED == 0).then(|| (&bytes[offset..end], c.stride.max(0) as usize))
        });
        (metas, frame)
    };
    let find = |kind| metas.iter().find(|m| m.0 == kind).map(|m| m.1);
    let mut l = shared.lock();
    let l = &mut *l;
    let (width, height) = l.size;
    let row = width as usize * 4;
    l.time_ns = crate::monotonic_ns();
    if let Some((bytes, stride)) = frame.filter(|(b, s)| *s >= row && b.len() >= s * (height as usize).saturating_sub(1) + row) {
        let whole = [ChangedRegion { x: 0, y: 0, width, height }];
        // Sem nenhuma área, ou no primeiro quadro, vale tudo.
        let damage = find(META_DAMAGE).map(|d| read_damage(d, l.size)).filter(|d| !d.is_empty() && l.damage.is_some());
        copy_regions(bytes, stride, &mut l.image, row, damage.as_deref().unwrap_or(&whole), l.swap);
        l.damage = if l.new_image || damage.is_none() { join(l.damage.take(), damage.as_deref()) } else { damage };
        l.new_image = true;
    }
    if let Some(c) = find(META_CURSOR) {
        l.new_cursor |= read_cursor(c, &mut l.cursor);
    }
}

/// # Safety
/// `at` aponta para `len` itens (ou é nulo).
unsafe fn list<'a, T>(at: *const T, len: u32) -> &'a [T] {
    // SAFETY: quem chama garante.
    if at.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(at, len as usize) } }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// As áreas alteradas: posição e tamanho de cada uma, até a primeira vazia.
fn read_damage(bytes: &[u8], size: (u32, u32)) -> Vec<ChangedRegion> {
    let mut out = Vec::new();
    for r in bytes.chunks_exact(16) {
        let n = |i: usize| number(r, i * 4).unwrap_or(0);
        if n(2) == 0 || n(3) == 0 {
            break;
        }
        let (x, y) = (i64::from(n(0) as i32), i64::from(n(1) as i32));
        out.extend(clipped(x, y, x + i64::from(n(2)), y + i64::from(n(3)), size));
    }
    out
}

/// O `spa_meta_cursor` e, quando a imagem muda, o `spa_meta_bitmap` dele. `false`: nada novo.
fn read_cursor(bytes: &[u8], state: &mut CursorState) -> bool {
    let n = |at: usize| number(bytes, at);
    let (Some(id), Some(x), Some(y), Some(hot_x), Some(hot_y), Some(bitmap)) = (n(0), n(8), n(12), n(16), n(20), n(24)) else { return false };
    if id == 0 {
        // O compositor manda o zero quando o cursor sai da área capturada ou some.
        return std::mem::take(&mut state.0.visible);
    }
    let before = (state.0.x, state.0.y, state.0.visible, state.0.serial);
    (state.0.x, state.0.y, state.0.visible) = (x as i32, y as i32, true);
    if bitmap != 0 {
        let at = bitmap as usize;
        let read = |i: usize| number(bytes, at.checked_add(i * 4)?);
        if let (Some(format), Some(w), Some(h), Some(stride), Some(offset)) = (read(0), read(1), read(2), read(3), read(4)) {
            let swap = matches!(format, FORMAT_BGRX | FORMAT_BGRA);
            let row = w as usize * 4;
            if offset == 0 || w == 0 || h == 0 {
                // Sem imagem: o app da tela escondeu o cursor.
                state.0.visible = false;
            } else if w as usize <= CURSOR && h as usize <= CURSOR && (swap || matches!(format, FORMAT_RGBX | FORMAT_RGBA)) {
                let rows: Option<Vec<&[u8]>> = (0..h as usize).map(|y| bytes.get(at + offset as usize + y * stride as usize..).and_then(|b| b.get(..row))).collect();
                if let Some(rows) = rows {
                    let mut rgba = rows.concat();
                    for p in rgba.chunks_exact_mut(4) {
                        if swap {
                            p.swap(0, 2);
                        }
                        // Vem multiplicada pelo alfa.
                        if (1..255).contains(&p[3]) {
                            for i in 0..3 {
                                p[i] = (u32::from(p[i]) * 255 / u32::from(p[3])).min(255) as u8;
                            }
                        }
                    }
                    state.set_image(w, h, (hot_x, hot_y), rgba);
                }
            }
        }
    }
    before != (state.0.x, state.0.y, state.0.visible, state.0.serial)
}

// Os POD (os valores com tipo do PipeWire): tamanho, tipo e corpo, alinhados em 8 bytes.
const TYPE_ID: u32 = 3;
const TYPE_INT: u32 = 4;
const TYPE_RECTANGLE: u32 = 10;
const TYPE_FRACTION: u32 = 11;
const TYPE_OBJECT: u32 = 15;
const TYPE_CHOICE: u32 = 19;
const CHOICE_RANGE: u32 = 1;
const CHOICE_ENUM: u32 = 3;
const OBJECT_FORMAT: u32 = 0x40003;
const OBJECT_META: u32 = 0x40005;
const PARAM_ENUM_FORMAT: u32 = 3;
const PARAM_FORMAT: u32 = 4;
const PARAM_META: u32 = 6;
const VIDEO_FORMAT: u32 = 0x20001;
const VIDEO_SIZE: u32 = 0x20003;
const VIDEO_RATE: u32 = 0x20004;
const FORMAT_RGBX: u32 = 7;
const FORMAT_BGRX: u32 = 8;
const FORMAT_RGBA: u32 = 11;
const FORMAT_BGRA: u32 = 12;

/// Em palavras de 32 bits; o `u64` do vetor garante o alinhamento.
fn aligned(words: &[u32]) -> Vec<u64> {
    let mut words = words.to_vec();
    if words.len() % 2 != 0 {
        words.push(0);
    }
    words.chunks_exact(2).map(|w| {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&w[0].to_ne_bytes());
        bytes[4..].copy_from_slice(&w[1].to_ne_bytes());
        u64::from_ne_bytes(bytes)
    }).collect()
}

fn property(out: &mut Vec<u32>, key: u32, kind: u32, body: &[u32]) {
    out.extend([key, 0, body.len() as u32 * 4, kind]);
    out.extend(body);
    if body.len() % 2 != 0 {
        out.push(0);
    }
}

/// Um valor com alternativas: o preferido e a faixa, ou a lista.
fn choice(out: &mut Vec<u32>, key: u32, how: u32, kind: u32, each: usize, values: &[u32]) {
    let mut body = vec![how, 0, each as u32 * 4, kind];
    body.extend(values);
    property(out, key, TYPE_CHOICE, &body);
}

fn object(kind: u32, id: u32, properties: Vec<u32>) -> Vec<u64> {
    let mut words = vec![(properties.len() as u32 + 2) * 4, TYPE_OBJECT, kind, id];
    words.extend(properties);
    aligned(&words)
}

/// Os formatos aceitos: BGRx e BGRA, ou RGBx e RGBA (a cópia troca), pela memória.
fn format_pod() -> Vec<u64> {
    let mut p = Vec::new();
    property(&mut p, 1, TYPE_ID, &[2]);
    property(&mut p, 2, TYPE_ID, &[1]);
    choice(&mut p, VIDEO_FORMAT, CHOICE_ENUM, TYPE_ID, 1, &[FORMAT_BGRX, FORMAT_BGRX, FORMAT_BGRA, FORMAT_RGBX, FORMAT_RGBA]);
    choice(&mut p, VIDEO_SIZE, CHOICE_RANGE, TYPE_RECTANGLE, 2, &[1920, 1080, 1, 1, 16_384, 16_384]);
    choice(&mut p, VIDEO_RATE, CHOICE_RANGE, TYPE_FRACTION, 2, &[60, 1, 0, 1, 1000, 1]);
    object(OBJECT_FORMAT, PARAM_ENUM_FORMAT, p)
}

fn meta_pod(kind: u32, default: usize, min: usize, max: usize) -> Vec<u64> {
    let mut p = Vec::new();
    property(&mut p, 1, TYPE_ID, &[kind]);
    choice(&mut p, 2, CHOICE_RANGE, TYPE_INT, 1, &[default as u32, min as u32, max as u32]);
    object(OBJECT_META, PARAM_META, p)
}

/// O tamanho e o formato do vídeo combinado.
fn read_format(pod: &[u8]) -> Option<((u32, u32), u32)> {
    let (mut size, mut format, mut at) = (None, None, 16);
    while let (Some(key), Some(len), Some(kind)) = (number(pod, at), number(pod, at + 8), number(pod, at + 12)) {
        let mut body = at + 16;
        // Uma alternativa só: o valor vem depois do cabeçalho dela.
        if kind == TYPE_CHOICE {
            body += 16;
        }
        match key {
            VIDEO_SIZE => size = Some((number(pod, body)?, number(pod, body + 4)?)),
            VIDEO_FORMAT => format = number(pod, body),
            _ => {}
        }
        at = at.checked_add(16 + (len as usize).next_multiple_of(8))?;
    }
    let size = size.filter(|s| (1..=16_384).contains(&s.0) && (1..=16_384).contains(&s.1))?;
    Some((size, format?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_ne_bytes()).collect()
    }

    #[test]
    fn the_agreed_format_is_read() {
        let pod: Vec<u8> = format_pod().iter().flat_map(|w| w.to_ne_bytes()).collect();
        assert_eq!(number(&pod, 0), Some(pod.len() as u32 - 8));
        assert_eq!(read_format(&pod), Some(((1920, 1080), FORMAT_BGRX)));
        assert_eq!(read_format(&pod[..40]), None);
    }

    #[test]
    fn damage_stops_at_the_first_empty_one() {
        let d = bytes(&[-5i32 as u32, 10, 20, 4, 1, 1, 0, 0, 7, 7, 7, 7]);
        assert_eq!(read_damage(&d, (100, 100)), [ChangedRegion { x: 0, y: 10, width: 15, height: 4 }]);
    }

    #[test]
    fn the_cursor_keeps_its_image_until_another() {
        let mut state = CursorState::default();
        // 1 x 2, BGRA, com 4 bytes de sobra por linha.
        let mut meta = bytes(&[1, 0, 50, 60, 0, 1, 28, FORMAT_BGRA, 1, 2, 8, 20]);
        meta.extend([1, 2, 3, 255, 0, 0, 0, 0, 10, 20, 30, 128, 0, 0, 0, 0]);
        assert!(read_cursor(&meta, &mut state));
        assert_eq!((state.0.x, state.0.y, state.0.hot_y, state.0.width, state.0.height, state.0.serial), (50, 60, 1, 1, 2, 1));
        assert_eq!(*state.0.image, [3, 2, 1, 255, 59, 39, 19, 128]);
        assert!(read_cursor(&bytes(&[1, 0, 51, 60, 0, 1, 0]), &mut state) && state.0.serial == 1);
        assert!(!read_cursor(&bytes(&[1, 0, 51, 60, 0, 1, 0]), &mut state), "nada mudou");
        assert!(read_cursor(&bytes(&[0; 7]), &mut state) && !state.0.visible);
        // Cortado no meio: sem imagem nova.
        meta.truncate(50);
        read_cursor(&meta, &mut state);
        assert_eq!(state.0.serial, 1);
    }
}
