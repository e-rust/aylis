//! O cursor à parte na captura do X11 (`CaptureCursor::Separate`): a posição e a imagem pelo
//! XFixes (`XFixesGetCursorImage`), lidas a cada quadro numa conexão própria da thread da
//! captura. A imagem só é convertida de novo quando o cursor muda (o `cursor_serial`).

use std::sync::Arc;

use x11_dl::xfixes::Xlib as Fixes;
use x11_dl::xlib::{Display, Xlib};

use crate::screen_capture::CapturedCursor;

/// De onde o quadro começa na tela: um canto da área ou a janela (que pode andar).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Origin {
    Area(i32, i32),
    Window(u64),
}

pub(crate) struct CursorReader {
    lib: Xlib,
    fixes: Fixes,
    display: *mut Display,
    origin: Origin,
    last: Option<CapturedCursor>,
}

impl CursorReader {
    /// Abre a conexão do X e confere o XFixes; sem eles, `None` (o quadro vem sem cursor).
    pub(crate) fn open(origin: Origin) -> Option<Self> {
        let lib = Xlib::open().ok()?;
        let fixes = Fixes::open().ok()?;
        // SAFETY: o `XOpenDisplay` com o nome nulo abre o `DISPLAY`; nulo é tratado.
        let display = unsafe { (lib.XOpenDisplay)(std::ptr::null()) };
        if display.is_null() {
            return None;
        }
        let (mut event, mut error) = (0, 0);
        // SAFETY: a conexão acabou de abrir.
        if unsafe { (fixes.XFixesQueryExtension)(display, &mut event, &mut error) } == 0 {
            // SAFETY: a conexão é desta função e não é usada depois.
            unsafe { (lib.XCloseDisplay)(display) };
            return None;
        }
        Some(Self { lib, fixes, display, origin, last: None })
    }

    /// O cursor agora, na posição relativa ao quadro.
    pub(crate) fn read(&mut self) -> Option<CapturedCursor> {
        // SAFETY: a conexão é desta estrutura; a imagem do XFixes é lida pelos campos e liberada
        // com o `XFree`.
        unsafe {
            let image = (self.fixes.XFixesGetCursorImage)(self.display);
            if image.is_null() {
                return None;
            }
            let im = &*image;
            let (ox, oy) = self.origin();
            let serial = im.cursor_serial as u64;
            let mut cursor = match self.last.take() {
                Some(last) if last.serial == serial => last,
                _ => {
                    let (w, h) = (u32::from(im.width), u32::from(im.height));
                    let pixels = std::slice::from_raw_parts(im.pixels, w as usize * h as usize);
                    CapturedCursor {
                        width: w,
                        height: h,
                        hot_x: u32::from(im.xhot),
                        hot_y: u32::from(im.yhot),
                        image: Arc::new(unpremultiplied_rgba(pixels)),
                        serial,
                        ..Default::default()
                    }
                }
            };
            cursor.x = i32::from(im.x) - ox;
            cursor.y = i32::from(im.y) - oy;
            cursor.visible = true;
            (self.lib.XFree)(image.cast());
            self.last = Some(cursor.clone());
            Some(cursor)
        }
    }

    /// O canto do quadro na tela: o da área, ou o da janela agora.
    fn origin(&self) -> (i32, i32) {
        match self.origin {
            Origin::Area(x, y) => (x, y),
            Origin::Window(id) => {
                let (mut x, mut y, mut child) = (0, 0, 0);
                // SAFETY: a conexão é desta estrutura; uma janela que sumiu dá erro, que o
                // tratador do X anota (a posição fica 0).
                unsafe {
                    let root = (self.lib.XDefaultRootWindow)(self.display);
                    (self.lib.XTranslateCoordinates)(self.display, id as _, root, 0, 0, &mut x, &mut y, &mut child);
                }
                (x, y)
            }
        }
    }
}

impl Drop for CursorReader {
    fn drop(&mut self) {
        // SAFETY: a conexão é desta estrutura e não é usada depois.
        unsafe { (self.lib.XCloseDisplay)(self.display) };
    }
}

/// Os pixels do XFixes (um `long` por pixel com o ARGB pré-multiplicado nos 32 bits de baixo)
/// em RGBA comum.
pub(crate) fn unpremultiplied_rgba(pixels: &[std::os::raw::c_ulong]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() * 4);
    for &p in pixels {
        let p = p as u32;
        let a = (p >> 24) as u8;
        let un = |c: u32| if a == 0 { 0 } else { ((c & 0xff) * 255 / u32::from(a)).min(255) as u8 };
        out.extend_from_slice(&[un(p >> 16), un(p >> 8), un(p), a]);
    }
    out
}

#[cfg(test)]
mod tests {
    /// O branco meio transparente pré-multiplicado volta a branco com o alfa; o transparente,
    /// zero.
    #[test]
    fn the_xfixes_pixels_become_plain_rgba() {
        let rgba = super::unpremultiplied_rgba(&[0x8080_8080, 0xff10_2030, 0]);
        assert_eq!(rgba, [255, 255, 255, 128, 0x10, 0x20, 0x30, 255, 0, 0, 0, 0]);
    }

    /// Num servidor X de verdade (`--ignored`, com o `DISPLAY`): o cursor vem com a imagem, e a
    /// segunda leitura reaproveita a imagem pelo `serial`.
    #[test]
    #[ignore = "pede um servidor X"]
    fn the_cursor_is_read_from_the_x_server() {
        let mut reader = super::CursorReader::open(super::Origin::Area(100, 50)).expect("o X e o XFixes");
        let first = reader.read().expect("o cursor");
        let second = reader.read().expect("o cursor de novo");
        eprintln!("{}x{} hot=({},{}) em ({},{}) serial={}", first.width, first.height, first.hot_x, first.hot_y, first.x, first.y, first.serial);
        assert!(first.width > 0 && first.image.len() == (first.width * first.height * 4) as usize);
        assert!(std::sync::Arc::ptr_eq(&first.image, &second.image), "a mesma imagem");
    }
}
