//! As bibliotecas do FFmpeg carregadas em execução, e o decodificador sobre elas.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aylis_core::messages::t;

use crate::h26x::PacketVideoCodec;
use crate::packet_decoder::{PacketDecoder, PacketDecoderOptions};
use crate::video::Frame;
use crate::yuv::{Matrix, Plane, Yuv};

/// O começo do `AVPacket`, igual da versão 4 à 8.
#[repr(C)]
struct AvPacket {
    buf: *mut c_void,
    pts: i64,
    dts: i64,
    data: *mut u8,
    size: c_int,
}

/// O começo do `AVFrame`. Entre o `format` e o `pts`, o FFmpeg 8 tirou um campo, e o alinhamento
/// deixou o `pts` no mesmo lugar.
#[repr(C)]
struct AvFrame {
    data: [*mut u8; 8],
    linesize: [c_int; 8],
    extended_data: *mut c_void,
    width: c_int,
    height: c_int,
    nb_samples: c_int,
    format: c_int,
    between: [c_int; 4],
    pts: i64,
}

const _: () = assert!(std::mem::offset_of!(AvFrame, format) == 116 && std::mem::offset_of!(AvFrame, pts) == 136);

const EOF: c_int = -541_478_725;
/// O "tente depois": o `EAGAIN` de cada sistema.
const AGAIN: c_int = if cfg!(target_vendor = "apple") { -35 } else { -11 };

/// Os pares de `avcodec` e `avutil`, do mais novo ao mais velho.
const VERSIONS: [(u32, u32); 5] = [(62, 60), (61, 59), (60, 58), (59, 57), (58, 56)];

type Codec = *const c_void;
type Context = *mut c_void;

struct Api {
    packet_alloc: unsafe extern "C" fn() -> *mut AvPacket,
    packet_free: unsafe extern "C" fn(*mut *mut AvPacket),
    packet_unref: unsafe extern "C" fn(*mut AvPacket),
    new_packet: unsafe extern "C" fn(*mut AvPacket, c_int) -> c_int,
    find_decoder: unsafe extern "C" fn(*const c_char) -> Codec,
    alloc_context: unsafe extern "C" fn(Codec) -> Context,
    free_context: unsafe extern "C" fn(*mut Context),
    open: unsafe extern "C" fn(Context, Codec, *mut c_void) -> c_int,
    send_packet: unsafe extern "C" fn(Context, *const AvPacket) -> c_int,
    receive_frame: unsafe extern "C" fn(Context, *mut AvFrame) -> c_int,
    frame_alloc: unsafe extern "C" fn() -> *mut AvFrame,
    frame_free: unsafe extern "C" fn(*mut *mut AvFrame),
    opt_set: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int) -> c_int,
    opt_get_int: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut i64) -> c_int,
    format_name: unsafe extern "C" fn(c_int) -> *const c_char,
    strerror: unsafe extern "C" fn(c_int, *mut c_char, usize) -> c_int,
    version: u32,
    dir: PathBuf,
    /// As funções valem enquanto as bibliotecas estiverem carregadas.
    _libraries: [libloading::Library; 2],
}

fn file_name(library: &str, version: u32) -> String {
    if cfg!(windows) {
        format!("{library}-{version}.dll")
    } else if cfg!(target_vendor = "apple") {
        format!("lib{library}.{version}.dylib")
    } else {
        format!("lib{library}.so.{version}")
    }
}

fn library(path: &Path) -> Result<libloading::Library, String> {
    // SAFETY: carrega a biblioteca que o app (ou quem instalou o FFmpeg) escolheu; os iniciadores
    // dela são os do FFmpeg.
    unsafe {
        // As dependências (`avutil`, `x264`) na pasta da própria biblioteca.
        #[cfg(windows)]
        return libloading::os::windows::Library::load_with_flags(path, libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH).map(Into::into).map_err(|e| format!("{}: {e}", path.display()));
        #[cfg(not(windows))]
        return libloading::Library::new(path).map_err(|e| format!("{}: {e}", path.display()));
    }
}

impl Api {
    fn load(dir: &Path, (codec, util): (u32, u32)) -> Result<Self, String> {
        // O `avutil` antes: o `avcodec` depende dele.
        let util = library(&dir.join(file_name("avutil", util)))?;
        let av = library(&dir.join(file_name("avcodec", codec)))?;
        macro_rules! function {
            ($library:expr, $name:literal) => {
                // SAFETY: as assinaturas da API pública do FFmpeg, iguais nas versões aceitas.
                *unsafe { $library.get(concat!($name, "\0").as_bytes()) }.map_err(|e| format!("FFmpeg: {}: {e}", $name))?
            };
        }
        let log_level: unsafe extern "C" fn(c_int) = function!(util, "av_log_set_level");
        // SAFETY: só muda uma variável da biblioteca: no terminal, só os erros fatais (o pacote
        // perdido da rede já chega ao app).
        unsafe { log_level(8) };
        Ok(Self {
            packet_alloc: function!(av, "av_packet_alloc"),
            packet_free: function!(av, "av_packet_free"),
            packet_unref: function!(av, "av_packet_unref"),
            new_packet: function!(av, "av_new_packet"),
            find_decoder: function!(av, "avcodec_find_decoder_by_name"),
            alloc_context: function!(av, "avcodec_alloc_context3"),
            free_context: function!(av, "avcodec_free_context"),
            open: function!(av, "avcodec_open2"),
            send_packet: function!(av, "avcodec_send_packet"),
            receive_frame: function!(av, "avcodec_receive_frame"),
            frame_alloc: function!(util, "av_frame_alloc"),
            frame_free: function!(util, "av_frame_free"),
            opt_set: function!(util, "av_opt_set"),
            opt_get_int: function!(util, "av_opt_get_int"),
            format_name: function!(util, "av_get_pix_fmt_name"),
            strerror: function!(util, "av_strerror"),
            version: codec,
            dir: dir.to_path_buf(),
            _libraries: [av, util],
        })
    }

    fn error(&self, what: &str, code: c_int) -> String {
        let mut text = [0 as c_char; 256];
        // SAFETY: a função escreve um texto terminado em zero dentro do tamanho dado.
        let message = unsafe {
            (self.strerror)(code, text.as_mut_ptr(), text.len());
            CStr::from_ptr(text.as_ptr())
        };
        format!("FFmpeg: {what}: {}", message.to_string_lossy())
    }
}

/// As pastas onde procurar: a do app, a da variável, a do executável e as do sistema. Nunca a pasta
/// atual, que pode ter uma biblioteca plantada.
fn folders(chosen: &str) -> Vec<PathBuf> {
    if !chosen.trim().is_empty() {
        return vec![PathBuf::from(chosen.trim())];
    }
    let mut out: Vec<PathBuf> = std::env::var_os("AYLIS_FFMPEG_DIR").map(PathBuf::from).into_iter().collect();
    out.extend(std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)));
    if cfg!(windows) {
        out.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths));
    } else if cfg!(target_vendor = "apple") {
        out.extend(["/opt/homebrew/lib", "/usr/local/lib"].map(PathBuf::from));
    }
    out.retain(|p| p.is_absolute());
    if cfg!(target_os = "linux") {
        out.push(PathBuf::new()); // pelo nome: o carregador do sistema sabe onde
    }
    out
}

/// O FFmpeg, carregado uma vez por processo (a primeira pasta que serviu).
fn api(chosen: &str) -> Result<Arc<Api>, String> {
    static LOADED: Mutex<Option<Arc<Api>>> = Mutex::new(None);
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(a) = &*loaded {
        return Ok(a.clone());
    }
    let mut failure = None;
    for dir in folders(chosen) {
        for version in VERSIONS {
            if !dir.as_os_str().is_empty() && !dir.join(file_name("avcodec", version.0)).exists() {
                continue;
            }
            match Api::load(&dir, version) {
                Ok(a) => return Ok(loaded.insert(Arc::new(a)).clone()),
                Err(e) => failure = failure.or(Some(e)),
            }
        }
    }
    let message = t("as bibliotecas do FFmpeg não foram encontradas");
    Err(failure.map_or(message.clone(), |e| format!("{message} ({e})")))
}

pub(super) fn version(library_path: &str) -> Result<String, String> {
    api(library_path).map(|a| format!("libavcodec {} ({})", a.version, a.dir.display()))
}

pub(super) fn open(library_path: &str, options: &PacketDecoderOptions) -> Result<Box<dyn PacketDecoder>, String> {
    Decoder::open(api(library_path)?, options).map(|d| Box::new(d) as Box<dyn PacketDecoder>)
}

struct Decoder {
    api: Arc<Api>,
    context: Context,
    packet: *mut AvPacket,
    frame: *mut AvFrame,
    pool: aylis_core::PixelPool,
}

impl Decoder {
    fn open(api: Arc<Api>, options: &PacketDecoderOptions) -> Result<Self, String> {
        let name = if options.codec == PacketVideoCodec::H264 { c"h264" } else { c"hevc" };
        // SAFETY: a API pública do FFmpeg, com objetos criados aqui e soltos no `Drop`.
        unsafe {
            let codec = (api.find_decoder)(name.as_ptr());
            if codec.is_null() {
                return Err(aylis_core::messages::tf("este FFmpeg não decodifica {0}", &[&name.to_string_lossy()]));
            }
            let context = (api.alloc_context)(codec);
            let (packet, frame) = ((api.packet_alloc)(), (api.frame_alloc)());
            let me = Self { api, context, packet, frame, pool: aylis_core::PixelPool::default() };
            if context.is_null() || packet.is_null() || frame.is_null() {
                return Err("FFmpeg: sem memória".into());
            }
            let set = |key: &CStr, value: &CStr| (me.api.opt_set)(context, key.as_ptr(), value.as_ptr(), 0);
            set(c"threads", c"0");
            if options.low_latency {
                // Em paralelo por quadro, o decodificador seguraria um quadro por thread.
                set(c"flags", c"+low_delay");
                set(c"thread_type", c"slice");
            }
            let code = (me.api.open)(context, codec, std::ptr::null_mut());
            if code < 0 {
                return Err(me.api.error("avcodec_open2", code));
            }
            Ok(me)
        }
    }

    /// Um número do contexto (a cor do vídeo) pelo nome da opção.
    fn option(&self, name: &CStr) -> i64 {
        let mut value = 0;
        // SAFETY: o contexto está vivo, e o nome termina em zero.
        unsafe { (self.api.opt_get_int)(self.context, name.as_ptr(), 0, &mut value) };
        value
    }

    fn picture(&self) -> Result<Frame, String> {
        // SAFETY: o quadro acabou de ser preenchido e só muda no próximo `receive_frame`; o nome do
        // formato é um texto fixo da biblioteca.
        let (f, format) = unsafe {
            let f = &*self.frame;
            let name = (self.api.format_name)(f.format);
            (f, if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().into_owned() })
        };
        let bad = || aylis_core::messages::tf("o formato de quadro {0} não é suportado", &[&format]);
        // `yuv420p`, `yuvj422p`, `yuv444p10le`: a cor em planos.
        let (jpeg, rest) = match (format.strip_prefix("yuvj"), format.strip_prefix("yuv")) {
            (Some(r), _) => (true, r),
            (_, Some(r)) => (false, r),
            _ => return Err(bad()),
        };
        let shift = match rest.get(..4) {
            Some("420p") => (1, 1),
            Some("422p") => (1, 0),
            Some("444p") => (0, 0),
            _ => return Err(bad()),
        };
        let wide = match &rest[4..] {
            "" => None,
            "10le" => Some(2),
            "12le" => Some(4),
            _ => return Err(bad()),
        };
        let (width, height) = (f.width.max(0) as usize, f.height.max(0) as usize);
        if f.linesize[..3].iter().any(|&l| l <= 0) || f.data[..3].iter().any(|d| d.is_null()) {
            return Err(bad());
        }
        let plane = |i: usize, rows: usize| {
            let stride = f.linesize[i] as usize;
            // SAFETY: o FFmpeg aloca `linesize` bytes por linha para as linhas de cada plano, que
            // valem enquanto o quadro não é solto.
            Plane { data: unsafe { std::slice::from_raw_parts(f.data[i], stride * rows) }, stride }
        };
        let rows = height.div_ceil(1 << shift.1);
        let matrix = match self.option(c"colorspace") {
            1 => Matrix::Bt709,
            5 | 6 => Matrix::Bt601,
            9 | 10 => Matrix::Bt2020,
            _ => Matrix::guess(height),
        };
        let mut out = self.pool.take(width * height * 4);
        Yuv { width, height, y: plane(0, height), u: plane(1, rows), v: plane(2, rows), step: 1, shift, wide, matrix, full: jpeg || self.option(c"color_range") == 2 }
            .to_bgra(&mut out)
            .ok_or_else(bad)?;
        // A curva do HDR: 16 é o PQ, 18 o HLG.
        let hdr = match self.option(c"color_trc") {
            16 => Some(crate::HdrTransfer::Pq),
            18 => Some(crate::HdrTransfer::Hlg),
            _ => None,
        };
        if let Some(h) = hdr {
            crate::hdr_to_sdr(&mut out, h, false);
        }
        Ok(Frame::bgra_in(width as u32, height as u32, out, f.pts as f64 / 1e6, &self.pool))
    }
}

impl PacketDecoder for Decoder {
    fn push(&mut self, packet: &[u8], time: f64) -> Result<(), String> {
        let size = c_int::try_from(packet.len()).map_err(|e| e.to_string())?;
        // SAFETY: o pacote é nosso; o `av_new_packet` aloca `size` bytes (e a folga que o
        // decodificador pede), que são todos escritos.
        let code = unsafe {
            let code = (self.api.new_packet)(self.packet, size);
            if code < 0 {
                return Err(self.api.error("av_new_packet", code));
            }
            std::ptr::copy_nonoverlapping(packet.as_ptr(), (*self.packet).data, packet.len());
            (*self.packet).pts = (time * 1e6).round() as i64;
            let code = (self.api.send_packet)(self.context, self.packet);
            (self.api.packet_unref)(self.packet);
            code
        };
        if code < 0 { Err(self.api.error("avcodec_send_packet", code)) } else { Ok(()) }
    }

    /// O FFmpeg decodifica na própria chamada: não há o que esperar.
    fn next_frame(&mut self, _: Duration) -> Result<Option<Frame>, String> {
        // SAFETY: o contexto e o quadro estão vivos; o `receive_frame` solta o anterior.
        match unsafe { (self.api.receive_frame)(self.context, self.frame) } {
            AGAIN | EOF => Ok(None),
            code if code < 0 => Err(self.api.error("avcodec_receive_frame", code)),
            _ => self.picture().map(Some),
        }
    }

    fn finish(&mut self) -> Result<(), String> {
        // SAFETY: o pacote nulo é o fim do vídeo.
        let code = unsafe { (self.api.send_packet)(self.context, std::ptr::null()) };
        if code < 0 && code != EOF { Err(self.api.error("avcodec_send_packet", code)) } else { Ok(()) }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: soltos uma vez; as funções aceitam nulo.
        unsafe {
            (self.api.frame_free)(&mut self.frame);
            (self.api.packet_free)(&mut self.packet);
            (self.api.free_context)(&mut self.context);
        }
    }
}
