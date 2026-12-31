//! O FFmpeg decodificando na placa (D3D11VA), no mesmo dispositivo dos outros vídeos do Aylis.
//!
//! O FFmpeg não tem função para dizer a placa ao contexto, só o campo `hw_device_ctx`, que muda de
//! lugar a cada versão. Ele vem sempre logo antes do `hwaccel_flags`, que é uma opção, e a própria
//! biblioteca diz onde cada opção fica (conferido nos cabeçalhos da 4.4 à 8.0). O que não confere
//! deixa o vídeo no processador.

use std::ffi::{CStr, c_char, c_int, c_void};

use super::{AvFrame, Codec, Context};
use crate::mf::textures::{CardColor, CardFrames, CardPicture};
use crate::packet_decoder::PacketDecoderTarget;
use crate::video::Frame;

/// O começo do `AVOption`, igual da versão 4 à 8.
#[repr(C)]
struct AvOption {
    name: *const c_char,
    help: *const c_char,
    offset: c_int,
}

#[repr(C)]
struct AvCodecHwConfig {
    pix_fmt: c_int,
    methods: c_int,
    device_type: c_int,
}

/// O começo do `AVBufferRef`.
#[repr(C)]
struct AvBufferRef {
    buffer: *mut c_void,
    data: *mut u8,
}

/// A placa vai pelo `hw_device_ctx` (`AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX`).
const BY_DEVICE: c_int = 1;

pub(super) struct CardApi {
    hw_config: unsafe extern "C" fn(Codec, c_int) -> *const AvCodecHwConfig,
    opt_find: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int, c_int) -> *const AvOption,
    find_type: unsafe extern "C" fn(*const c_char) -> c_int,
    alloc: unsafe extern "C" fn(c_int) -> *mut AvBufferRef,
    init: unsafe extern "C" fn(*mut AvBufferRef) -> c_int,
    unref: unsafe extern "C" fn(*mut *mut AvBufferRef),
}

impl CardApi {
    /// `None`: um FFmpeg compilado sem a placa.
    pub(super) fn load(av: &libloading::Library, util: &libloading::Library) -> Option<Self> {
        // SAFETY: as assinaturas da API pública do FFmpeg, iguais nas versões aceitas.
        unsafe {
            Some(Self {
                hw_config: *av.get(b"avcodec_get_hw_config\0").ok()?,
                opt_find: *util.get(b"av_opt_find\0").ok()?,
                find_type: *util.get(b"av_hwdevice_find_type_by_name\0").ok()?,
                alloc: *util.get(b"av_hwdevice_ctx_alloc\0").ok()?,
                init: *util.get(b"av_hwdevice_ctx_init\0").ok()?,
                unref: *util.get(b"av_buffer_unref\0").ok()?,
            })
        }
    }

    /// Onde fica o `hw_device_ctx` de um contexto que ainda não abriu.
    ///
    /// # Safety
    /// O `context` é um `AVCodecContext` vivo desta biblioteca.
    unsafe fn device_field(&self, context: Context) -> Option<*mut *mut AvBufferRef> {
        // SAFETY: a biblioteca devolve uma opção fixa dela; o campo é o ponteiro logo antes do
        // `int` da opção, dentro do contexto.
        unsafe {
            let option = (self.opt_find)(context, c"hwaccel_flags".as_ptr(), std::ptr::null(), 0, 0).as_ref()?;
            let at = usize::try_from(option.offset).ok()?.checked_sub(8).filter(|a| *a >= 8 && a % 8 == 0)?;
            let field = context.cast::<u8>().add(at).cast::<*mut AvBufferRef>();
            // Antes de abrir, ninguém o preencheu.
            (*field).is_null().then_some(field)
        }
    }

    /// O dispositivo do Aylis como o FFmpeg o quer.
    fn device(&self, kind: c_int, frames: &CardFrames) -> Option<*mut AvBufferRef> {
        // SAFETY: o `AVHWDeviceContext` criado aqui; o `hwctx` vem depois do tipo, e o tipo, depois
        // de um ponteiro (da 7 em diante) ou dois. O primeiro campo do `hwctx` do Direct3D 11 é o
        // dispositivo, que passa a ser do FFmpeg (ele o solta).
        unsafe {
            let mut buffer = (self.alloc)(kind);
            let data = buffer.as_ref()?.data;
            let at = [8, 16].into_iter().find(|&at| *data.add(at).cast::<c_int>() == kind);
            let hwctx = at.map_or(std::ptr::null_mut(), |at| *data.add(at + 8).cast::<*mut *mut c_void>());
            if !hwctx.is_null() {
                *hwctx = frames.device();
                if (self.init)(buffer) >= 0 {
                    return Some(buffer);
                }
            }
            (self.unref)(&mut buffer);
            None
        }
    }
}

/// A placa de um decodificador.
pub(super) struct Card {
    frames: CardFrames,
    /// O formato dos quadros que ficam na placa.
    format: c_int,
}

impl Card {
    /// Liga a placa ao `context`, antes de ele abrir. `None`: ela não decodifica o formato.
    ///
    /// # Safety
    /// O `context` é um `AVCodecContext` do `codec`, vivo e ainda não aberto.
    pub(super) unsafe fn attach(api: &CardApi, codec: Codec, context: Context) -> Option<Self> {
        // SAFETY: a lista do decodificador acaba num nulo; o campo é o que o `device_field` conferiu.
        unsafe {
            let kind = (api.find_type)(c"d3d11va".as_ptr());
            let config = (0..).map_while(|i| (api.hw_config)(codec, i).as_ref()).find(|c| kind > 0 && c.device_type == kind && c.methods & BY_DEVICE != 0)?;
            let field = api.device_field(context)?;
            let frames = CardFrames::new()?;
            *field = api.device(kind, &frames)?;
            Some(Self { frames, format: config.pix_fmt })
        }
    }

    pub(super) fn has(&self, frame: &AvFrame) -> bool {
        frame.format == self.format
    }

    pub(super) fn set_target(&mut self, target: &PacketDecoderTarget) {
        self.frames.target = *target;
    }

    /// `option`: um número do contexto (a matriz, a faixa e a curva da cor) pelo nome.
    pub(super) fn frame(&mut self, f: &AvFrame, option: impl Fn(&CStr) -> i64) -> Result<Frame, String> {
        let size = (f.width.max(0) as u32, f.height.max(0) as u32);
        self.frames.frame(&CardPicture {
            texture: f.data[0].cast(),
            index: f.data[1] as usize as u32,
            size,
            color: CardColor { matrix: super::matrix(option(c"colorspace"), size.1 as usize), full: option(c"color_range") == 2, hdr: super::hdr(option(c"color_trc")) },
            time: f.pts as f64 / 1e6,
        })
    }
}
