//! O `AHardwareBuffer` do Android como textura do OpenGL: o quadro do decodificador de vídeo vai
//! para a tela sem passar pela memória do app. A placa converte o YUV ao ler (a textura externa).
//!
//! Cada quadro da tela cria as texturas do que desenha e as solta depois de enviado: guardá-las
//! seguraria os buffers de um vídeo já fechado, e ligar de novo é o que garante ler o quadro novo.

use std::cell::RefCell;
use std::ffi::{c_char, c_void};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::OnceLock;

/// `GL_TEXTURE_EXTERNAL_OES`.
pub(crate) const TEXTURE_EXTERNAL: u32 = 0x8D65;

const EGL_NATIVE_BUFFER_ANDROID: u32 = 0x3140;
const EGL_SYNC_NATIVE_FENCE_ANDROID: u32 = 0x3144;
const EGL_IMAGE_PRESERVED: i32 = 0x30D2;
const EGL_TRUE: i32 = 1;
const EGL_NONE: i32 = 0x3038;

type Handle = *mut c_void;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetCurrentDisplay() -> Handle;
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

#[link(name = "GLESv2")]
unsafe extern "C" {
    fn glGenTextures(count: i32, textures: *mut u32);
    fn glDeleteTextures(count: i32, textures: *const u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexParameteri(target: u32, name: u32, value: i32);
    fn glGetError() -> u32;
    fn glFlush();
}

/// As funções das extensões (todas do Android 8, o mínimo do Aylis; a da cerca pode faltar).
struct Extensions {
    client_buffer: unsafe extern "C" fn(*const c_void) -> Handle,
    create_image: unsafe extern "C" fn(Handle, Handle, u32, Handle, *const i32) -> Handle,
    destroy_image: unsafe extern "C" fn(Handle, Handle) -> u32,
    image_to_texture: unsafe extern "C" fn(u32, Handle),
    fence: Option<Fence>,
}

struct Fence {
    create: unsafe extern "C" fn(Handle, u32, *const i32) -> Handle,
    destroy: unsafe extern "C" fn(Handle, Handle) -> u32,
    to_fd: unsafe extern "C" fn(Handle, Handle) -> i32,
}

fn extensions() -> Option<&'static Extensions> {
    static FOUND: OnceLock<Option<Extensions>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // SAFETY: o nome termina em zero; o endereço devolvido é o da função com esse nome, e
            // cada tipo abaixo é a assinatura dela na extensão.
            unsafe {
                let find = |name: &std::ffi::CStr| Some(eglGetProcAddress(name.as_ptr())).filter(|p| !p.is_null());
                let fence = match (find(c"eglCreateSyncKHR"), find(c"eglDestroySyncKHR"), find(c"eglDupNativeFenceFDANDROID")) {
                    (Some(create), Some(destroy), Some(to_fd)) => Some(Fence {
                        create: std::mem::transmute::<*const c_void, unsafe extern "C" fn(Handle, u32, *const i32) -> Handle>(create),
                        destroy: std::mem::transmute::<*const c_void, unsafe extern "C" fn(Handle, Handle) -> u32>(destroy),
                        to_fd: std::mem::transmute::<*const c_void, unsafe extern "C" fn(Handle, Handle) -> i32>(to_fd),
                    }),
                    _ => None,
                };
                Some(Extensions {
                    client_buffer: std::mem::transmute::<*const c_void, unsafe extern "C" fn(*const c_void) -> Handle>(find(c"eglGetNativeClientBufferANDROID")?),
                    create_image: std::mem::transmute::<*const c_void, unsafe extern "C" fn(Handle, Handle, u32, Handle, *const i32) -> Handle>(find(c"eglCreateImageKHR")?),
                    destroy_image: std::mem::transmute::<*const c_void, unsafe extern "C" fn(Handle, Handle) -> u32>(find(c"eglDestroyImageKHR")?),
                    image_to_texture: std::mem::transmute::<*const c_void, unsafe extern "C" fn(u32, Handle)>(find(c"glEGLImageTargetTexture2DOES")?),
                    fence,
                })
            }
        })
        .as_ref()
}

struct Texture {
    buffer: usize,
    texture: u32,
    display: Handle,
    image: Handle,
}

impl Texture {
    fn new(buffer: usize) -> Option<Self> {
        let e = extensions()?;
        // SAFETY: o contexto da janela é o atual (a pintura está em andamento) e quem entregou o
        // `AHardwareBuffer` o segura até o quadro ser enviado.
        unsafe {
            let display = eglGetCurrentDisplay();
            let client = (e.client_buffer)(buffer as *const c_void);
            if display.is_null() || client.is_null() {
                return None;
            }
            let attributes = [EGL_IMAGE_PRESERVED, EGL_TRUE, EGL_NONE];
            let image = (e.create_image)(display, std::ptr::null_mut(), EGL_NATIVE_BUFFER_ANDROID, client, attributes.as_ptr());
            if image.is_null() {
                return None;
            }
            // O erro que já estava lá não é daqui.
            while glGetError() != 0 {}
            let mut texture = 0;
            glGenTextures(1, &mut texture);
            glBindTexture(TEXTURE_EXTERNAL, texture);
            // Linear, sem repetir na borda (a textura externa só aceita isto).
            for (name, value) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                glTexParameteri(TEXTURE_EXTERNAL, name, value);
            }
            (e.image_to_texture)(TEXTURE_EXTERNAL, image);
            let me = Self { buffer, texture, display, image };
            (glGetError() == 0).then_some(me)
        }
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: criadas em `new`, soltas uma vez, com o mesmo contexto ainda ativo; o OpenGL
        // espera o que já foi enviado antes de apagar.
        unsafe {
            glDeleteTextures(1, &self.texture);
            if let Some(e) = extensions() {
                (e.destroy_image)(self.display, self.image);
            }
        }
    }
}

thread_local! {
    /// As texturas do quadro em pintura.
    static FRAME: RefCell<Vec<Texture>> = const { RefCell::new(Vec::new()) };
}

/// A textura do `AHardwareBuffer` neste quadro. Mexe no estado do OpenGL.
pub(crate) fn texture(buffer: usize) -> Option<u32> {
    FRAME.with(|list| {
        let mut list = list.borrow_mut();
        if let Some(t) = list.iter().find(|t| t.buffer == buffer) {
            return Some(t.texture);
        }
        let made = Texture::new(buffer)?;
        let texture = made.texture;
        list.push(made);
        Some(texture)
    })
}

/// O quadro foi enviado: as texturas dele saem.
pub(crate) fn frame_sent() {
    FRAME.with(|list| list.borrow_mut().clear());
}

/// Uma cerca que avisa quando a placa terminar tudo o que foi enviado até agora.
pub(crate) fn fence() -> Option<OwnedFd> {
    let f = extensions()?.fence.as_ref()?;
    // SAFETY: o contexto da janela é o atual; o descritor devolvido é nosso.
    unsafe {
        let display = eglGetCurrentDisplay();
        let sync = (f.create)(display, EGL_SYNC_NATIVE_FENCE_ANDROID, std::ptr::null());
        if sync.is_null() {
            return None;
        }
        // O descritor só existe depois que a cerca vai para a placa.
        glFlush();
        let fd = (f.to_fd)(display, sync);
        (f.destroy)(display, sync);
        (fd >= 0).then(|| OwnedFd::from_raw_fd(fd))
    }
}
