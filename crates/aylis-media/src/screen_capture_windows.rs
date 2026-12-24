//! A captura da tela no Windows pelo Windows.Graphics.Capture (Windows 10 1903 ou mais novo): o
//! sistema entrega cada quadro numa textura do Direct3D 11, que vem para a memória (BGRA) e vai
//! ao app. O instante de cada quadro é o do sistema (`SystemRelativeTime`, o
//! `QueryPerformanceCounter`), o mesmo relógio do [`monotonic_ns`](crate::monotonic_ns) e, por
//! ele, do som gravado junto.
//!
//! - **Escolher** (`Choose`): a tela do sistema que lista os monitores e as janelas (o
//!   `GraphicsCapturePicker`, preso a uma janela deste app; o sistema não separa monitor de
//!   janela). Sem janela do app, o monitor principal.
//! - **Área**: o monitor em que fica a maior parte dela, cortado na área (uma área entre dois
//!   monitores fica com o pedaço de um).
//! - **Janela**: a janela de outro programa pelo número dela (o `HWND`), mesmo coberta.
//! - **Cursor**: desenhado pelo sistema (`embedded`), fora (`hidden`) ou à parte (`separate`: o
//!   `GetCursorInfo` e a imagem do cursor, guardada até ele mudar).
//!
//! Sem a moldura amarela do sistema onde ele deixa (Windows 11).

use super::*;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCapturePicker, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, GetObjectW, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromRect, ReleaseDC,
};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, EnumWindows, GetCursorInfo, GetIconInfo, GetWindowThreadProcessId, ICONINFO, IsWindowVisible};
use windows::core::{BOOL, IInspectable, Interface, Ref, factory};

pub(super) fn start(options: &CaptureOptions, handlers: CaptureHandlers) -> Result<CaptureSession, String> {
    let err = |e: windows::core::Error| e.message().to_string();
    if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
        return Err(aylis_core::messages::t("A captura da tela pede o Windows 10 de 2019 (1903) ou mais novo."));
    }
    let (item, origin, crop) = item_for(&options.target)?;
    let gpu = Gpu::new()?;
    let size = item.Size().map_err(err)?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&gpu.device_rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).map_err(err)?;
    let session = pool.CreateCaptureSession(&item).map_err(err)?;
    let _ = session.SetIsCursorCaptureEnabled(options.cursor == CaptureCursor::Embedded);
    let _ = session.SetIsBorderRequired(false);
    // Cada quadro novo acorda a thread (sem ficar perguntando).
    let (arrived, wait) = std::sync::mpsc::sync_channel::<()>(1);
    pool.FrameArrived(&TypedEventHandler::new(move |_: Ref<Direct3D11CaptureFramePool>, _: Ref<IInspectable>| {
        let _ = arrived.try_send(());
        Ok(())
    }))
    .map_err(err)?;
    session.StartCapture().map_err(err)?;
    let stop = Arc::new(AtomicBool::new(false));
    let frames = Arc::new(AtomicU64::new(0));
    let (stop_t, frames_t) = (stop.clone(), frames.clone());
    let CaptureHandlers { mut frame, ended } = handlers;
    let separate = options.cursor == CaptureCursor::Separate;
    let min_gap_ns = if options.fps > 0 { 1_000_000_000 / options.fps as u64 } else { 0 };
    // Os objetos do WinRT vão para a thread da captura dentro de um envelope (o pool é
    // "free threaded" e a sessão, ágil).
    let moved = SendBox((pool, session, item, gpu, origin));
    let thread = std::thread::Builder::new()
        .name("aylis-screen-capture".into())
        .spawn(move || {
            let (pool, session, item, gpu, origin) = moved.into_inner();
            let mut size = size;
            let mut staging: Option<(ID3D11Texture2D, u32, u32)> = None;
            let mut pixels = Vec::new();
            let mut cursors = CursorCache::default();
            let mut last_ns = 0u64;
            while !stop_t.load(Ordering::SeqCst) {
                if wait.recv_timeout(std::time::Duration::from_millis(100)).is_err() {
                    // A janela fechou: o item avisa pelo `Closed`, mas o pool para de mandar.
                    if matches!(item.Size(), Err(_)) {
                        break;
                    }
                    continue;
                }
                while let Ok(captured) = pool.TryGetNextFrame() {
                    let time_ns = captured.SystemRelativeTime().map(|t| t.Duration as u64 * 100).unwrap_or_else(|_| crate::monotonic_ns());
                    // A janela mudou de tamanho: o pool passa a ter o novo (o quadro deste vem
                    // com o tamanho antigo, e serve igual).
                    if let Ok(content) = captured.ContentSize() {
                        if content.Width != size.Width || content.Height != size.Height {
                            size = content;
                            let _ = pool.Recreate(&gpu.device_rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size);
                        }
                    }
                    if min_gap_ns > 0 && last_ns != 0 && time_ns < last_ns + min_gap_ns * 9 / 10 {
                        continue;
                    }
                    let Some((width, height)) = gpu.read(&captured, &mut staging, &mut pixels, crop) else { continue };
                    last_ns = time_ns;
                    let index = frames_t.fetch_add(1, Ordering::Relaxed);
                    let cursor = if separate { cursors.read(origin_now(&origin)) } else { None };
                    frame(&CapturedFrame { width, height, pixels: &pixels, time_ns, index, cursor: cursor.as_ref(), changed: None });
                }
            }
            // Parado pelo app: sem erro; senão, o item acabou (a janela fechou).
            let result = (!stop_t.load(Ordering::SeqCst)).then(|| aylis_core::messages::t("A janela capturada fechou."));
            let _ = session.Close();
            let _ = pool.Close();
            ended(result);
        })
        .map_err(|e| e.to_string())?;
    Ok(CaptureSession { stop, thread: Some(thread), restore_token: String::new(), backend: "wgc", frames })
}

/// Leva os objetos do WinRT para a thread da captura.
struct SendBox<T>(T);
// SAFETY: o pool foi criado com `CreateFreeThreaded`, a sessão e o item são ágeis (podem ser
// usados de qualquer thread), e o Direct3D 11 é seguro entre threads com o contexto usado por
// uma thread só (a da captura, daqui em diante).
unsafe impl<T> Send for SendBox<T> {}

impl<T> SendBox<T> {
    /// Tira o conteúdo (pelo método, a closure leva o envelope inteiro, e não os campos).
    fn into_inner(self) -> T {
        self.0
    }
}

/// De onde a captura começa na área de trabalho (para pôr o cursor no quadro).
enum Origin {
    /// O canto do monitor, mais o corte.
    Fixed(i32, i32),
    /// O canto da janela agora (ela pode se mover).
    Window(HWND),
}

fn origin_now(origin: &Origin) -> (i32, i32) {
    match origin {
        Origin::Fixed(x, y) => (*x, *y),
        Origin::Window(hwnd) => window_bounds(*hwnd).map_or((0, 0), |r| (r.left, r.top)),
    }
}

/// O retângulo que a captura de uma janela mostra (sem a sombra: o `DWMWA_EXTENDED_FRAME_BOUNDS`).
fn window_bounds(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    // SAFETY: escreve no `RECT` dado, do tamanho informado.
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut rect as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32) }.ok()?;
    Some(rect)
}

/// O item do que capturar, a origem dele na área de trabalho e o corte (para a área).
fn item_for(target: &CaptureTarget) -> Result<(GraphicsCaptureItem, Origin, Option<(u32, u32, u32, u32)>), String> {
    let err = |e: windows::core::Error| e.message().to_string();
    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(err)?;
    let monitor_item = |monitor: HMONITOR| -> Result<(GraphicsCaptureItem, RECT), String> {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: o `MONITORINFO` com o tamanho preenchido; o monitor veio do próprio sistema.
        let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
        // SAFETY: o monitor veio do `MonitorFrom*`.
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(monitor) }.map_err(err)?;
        Ok((item, info.rcMonitor))
    };
    match target {
        CaptureTarget::Choose { .. } => {
            if let Some(item) = pick() {
                // O escolhido não diz se é monitor ou janela: o cursor à parte vem na posição da
                // área de trabalho (certa no monitor principal).
                return Ok((item, Origin::Fixed(0, 0), None));
            }
            // SAFETY: só lê a posição dada.
            let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
            let (item, rect) = monitor_item(primary)?;
            Ok((item, Origin::Fixed(rect.left, rect.top), None))
        }
        CaptureTarget::Area { x, y, width, height } => {
            let area = RECT { left: *x, top: *y, right: x + (*width).max(1) as i32, bottom: y + (*height).max(1) as i32 };
            // SAFETY: só lê o retângulo dado.
            let monitor = unsafe { MonitorFromRect(&area, MONITOR_DEFAULTTONEAREST) };
            let (item, rect) = monitor_item(monitor)?;
            let left = (area.left - rect.left).clamp(0, rect.right - rect.left);
            let top = (area.top - rect.top).clamp(0, rect.bottom - rect.top);
            let right = (area.right - rect.left).clamp(left, rect.right - rect.left);
            let bottom = (area.bottom - rect.top).clamp(top, rect.bottom - rect.top);
            if right <= left || bottom <= top {
                return Err(aylis_core::messages::t("A área está fora dos monitores."));
            }
            Ok((item, Origin::Fixed(rect.left + left, rect.top + top), Some((left as u32, top as u32, (right - left) as u32, (bottom - top) as u32))))
        }
        CaptureTarget::Window(id) => {
            let hwnd = HWND(*id as usize as *mut _);
            // SAFETY: o `HWND` é só um número para o sistema; um que não existe dá erro.
            let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd) }.map_err(|e| aylis_core::messages::t("A janela {id} não pode ser capturada: {error}").replace("{id}", &id.to_string()).replace("{error}", e.message().as_ref()))?;
            Ok((item, Origin::Window(hwnd), None))
        }
        CaptureTarget::PipeWireNode(_) => Err(aylis_core::messages::t("O PipeWire só existe no Linux.")),
    }
}

/// A tela do sistema para escolher o monitor ou a janela, presa a uma janela visível deste app.
/// `None` sem janela do app ou se o usuário cancelou.
fn pick() -> Option<GraphicsCaptureItem> {
    let owner = own_window()?;
    let picker = GraphicsCapturePicker::new().ok()?;
    let init: IInitializeWithWindow = picker.cast().ok()?;
    // SAFETY: a janela é deste processo e está aberta.
    unsafe { init.Initialize(owner) }.ok()?;
    picker.PickSingleItemAsync().ok()?.join().ok()
}

/// A primeira janela visível deste processo.
fn own_window() -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut pid = 0u32;
        // SAFETY: escreve no `pid` local; `found` aponta para o `Option<HWND>` do chamador.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() && IsWindowVisible(hwnd).as_bool() {
                *(found.0 as *mut Option<HWND>) = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut found: Option<HWND> = None;
    // SAFETY: o ponteiro para `found` vale durante a chamada, que é síncrona.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut Option<HWND> as isize)) };
    found
}

/// O Direct3D 11 da captura: o aparelho (e a versão dele para o WinRT) e o contexto.
struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    device_rt: IDirect3DDevice,
}

impl Gpu {
    fn new() -> Result<Gpu, String> {
        let err = |e: windows::core::Error| e.message().to_string();
        let (mut device, mut context) = (None, None);
        // SAFETY: as saídas são `Option` locais; os parâmetros são os documentados.
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))
                .map_err(err)?;
        }
        let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or("D3D11")?, context.ok_or("D3D11")?);
        let dxgi: IDXGIDevice = device.cast().map_err(err)?;
        // SAFETY: o aparelho DXGI do Direct3D criado acima.
        let device_rt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }.map_err(err)?.cast().map_err(err)?;
        Ok(Gpu { device, context, device_rt })
    }

    /// Traz o quadro para `pixels` (BGRA, sem o espaço do fim das linhas), cortado em `crop`.
    /// Devolve o tamanho.
    fn read(
        &self,
        frame: &windows::Graphics::Capture::Direct3D11CaptureFrame,
        staging: &mut Option<(ID3D11Texture2D, u32, u32)>,
        pixels: &mut Vec<u8>,
        crop: Option<(u32, u32, u32, u32)>,
    ) -> Option<(u32, u32)> {
        let surface = frame.Surface().ok()?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast().ok()?;
        // SAFETY: a superfície do quadro é uma textura do Direct3D 11.
        let texture: ID3D11Texture2D = unsafe { access.GetInterface() }.ok()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: escreve na descrição local.
        unsafe { texture.GetDesc(&mut desc) };
        let (tw, th) = (desc.Width, desc.Height);
        if !matches!(staging, Some((_, w, h)) if *w == tw && *h == th) {
            let copy = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
                MipLevels: 1,
                ArraySize: 1,
                ..desc
            };
            let mut created = None;
            // SAFETY: a descrição é a da textura do quadro, para leitura.
            unsafe { self.device.CreateTexture2D(&copy, None, Some(&mut created)) }.ok()?;
            *staging = Some((created?, tw, th));
        }
        let (copy, _, _) = staging.as_ref()?;
        let (cx, cy, cw, ch) = match crop {
            Some((x, y, w, h)) => (x.min(tw), y.min(th), w.min(tw.saturating_sub(x)), h.min(th.saturating_sub(y))),
            None => (0, 0, tw, th),
        };
        if cw == 0 || ch == 0 {
            return None;
        }
        let row = cw as usize * 4;
        pixels.resize(row * ch as usize, 0);
        // SAFETY: a cópia tem o tamanho da textura; o mapa é lido dentro do `RowPitch` informado
        // pelo Direct3D, nas linhas e colunas do corte (dentro da textura), e desfeito em seguida.
        unsafe {
            self.context.CopyResource(copy, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).ok()?;
            for y in 0..ch as usize {
                let src = (mapped.pData as *const u8).add((cy as usize + y) * mapped.RowPitch as usize + cx as usize * 4);
                std::ptr::copy_nonoverlapping(src, pixels.as_mut_ptr().add(y * row), row);
            }
            self.context.Unmap(copy, 0);
        }
        Some((cw, ch))
    }
}

/// O cursor à parte: a posição de agora e a imagem, lida de novo só quando o cursor muda.
#[derive(Default)]
struct CursorCache {
    handle: isize,
    serial: u64,
    image: Option<CapturedCursor>,
}

impl CursorCache {
    /// O cursor relativo à origem da captura (`origin`, em pixels da área de trabalho).
    fn read(&mut self, origin: (i32, i32)) -> Option<CapturedCursor> {
        let mut info = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        // SAFETY: o `CURSORINFO` com o tamanho preenchido.
        unsafe { GetCursorInfo(&mut info) }.ok()?;
        let visible = info.flags.0 & CURSOR_SHOWING.0 != 0 && !info.hCursor.is_invalid();
        let handle = info.hCursor.0 as isize;
        if visible && (handle != self.handle || self.image.is_none()) {
            self.handle = handle;
            self.serial += 1;
            self.image = cursor_image(info.hCursor).map(|(width, height, hot_x, hot_y, rgba)| CapturedCursor {
                width,
                height,
                hot_x,
                hot_y,
                image: Arc::new(rgba),
                serial: self.serial,
                ..Default::default()
            });
        }
        let mut cursor = self.image.clone().unwrap_or_default();
        cursor.x = info.ptScreenPos.x - origin.0;
        cursor.y = info.ptScreenPos.y - origin.1;
        cursor.visible = visible;
        Some(cursor)
    }
}

/// A imagem de um cursor em RGBA não pré-multiplicada, com o ponto da ponta. O colorido vem com
/// o alfa dele (ou, sem alfa, pela máscara); o monocromático (a máscara dupla: o E em cima e o
/// OU-exclusivo embaixo) vira preto, branco e transparente, e o "inverte a tela" vira preto.
fn cursor_image(cursor: windows::Win32::UI::WindowsAndMessaging::HCURSOR) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    let mut icon = ICONINFO::default();
    // SAFETY: o cursor veio do `GetCursorInfo`; as imagens do `ICONINFO` são apagadas no fim.
    unsafe { GetIconInfo(windows::Win32::UI::WindowsAndMessaging::HICON(cursor.0), &mut icon) }.ok()?;
    let read = |bitmap: windows::Win32::Graphics::Gdi::HBITMAP| -> Option<(u32, u32, Vec<u8>)> {
        if bitmap.is_invalid() {
            return None;
        }
        let mut header = BITMAP::default();
        // SAFETY: escreve no `BITMAP` local, do tamanho informado.
        if unsafe { GetObjectW(HGDIOBJ(bitmap.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut header as *mut BITMAP as *mut _)) } == 0 {
            return None;
        }
        let (w, h) = (header.bmWidth.max(0) as u32, header.bmHeight.max(0) as u32);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        // SAFETY: a tela inteira como contexto (só para a conversão); o vetor tem as `h` linhas
        // de 32 bits pedidas.
        let lines = unsafe {
            let dc = GetDC(None);
            let lines = GetDIBits(dc, bitmap, 0, h, Some(bgra.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            lines
        };
        (lines > 0).then_some((w, h, bgra))
    };
    let color = read(icon.hbmColor);
    let mask = read(icon.hbmMask);
    // SAFETY: as duas imagens são do `GetIconInfo` e não são usadas depois.
    unsafe {
        if !icon.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(icon.hbmColor.0));
        }
        if !icon.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(icon.hbmMask.0));
        }
    }
    let (hot_x, hot_y) = (icon.xHotspot, icon.yHotspot);
    let (w, h, rgba) = cursor_rgba(color, mask)?;
    Some((w, h, hot_x, hot_y, rgba))
}

/// Junta a imagem colorida (BGRA, se houver) e a máscara (BGRA de 1 bit expandido) num RGBA.
pub(crate) fn cursor_rgba(color: Option<(u32, u32, Vec<u8>)>, mask: Option<(u32, u32, Vec<u8>)>) -> Option<(u32, u32, Vec<u8>)> {
    match (color, mask) {
        (Some((w, h, bgra)), mask) => {
            let has_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
            let mut rgba = Vec::with_capacity(bgra.len());
            for (i, p) in bgra.chunks_exact(4).enumerate() {
                let alpha = if has_alpha {
                    p[3]
                } else {
                    // Sem alfa: o E da máscara diz o que é transparente (branco = transparente).
                    mask.as_ref().and_then(|(_, _, m)| m.get(i * 4)).map_or(255, |&v| if v == 0 { 255 } else { 0 })
                };
                rgba.extend_from_slice(&[p[2], p[1], p[0], alpha]);
            }
            Some((w, h, rgba))
        }
        (None, Some((w, h2, m))) => {
            let h = h2 / 2;
            let half = (w * h * 4) as usize;
            let (and, xor) = m.split_at(half);
            let mut rgba = Vec::with_capacity(half);
            for i in 0..(w * h) as usize {
                let (a, x) = (and[i * 4] != 0, xor[i * 4] != 0);
                rgba.extend_from_slice(&match (a, x) {
                    (false, false) => [0, 0, 0, 255],
                    (false, true) => [255, 255, 255, 255],
                    (true, false) => [0, 0, 0, 0],
                    (true, true) => [0, 0, 0, 255],
                });
            }
            Some((w, h, rgba))
        }
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    /// O cursor monocromático: as quatro combinações da máscara dupla.
    #[test]
    fn the_monochrome_cursor_becomes_rgba() {
        // 4 × 1: o E em cima (0 1 0 1), o OU-exclusivo embaixo (0 0 1 1), em BGRA de 1 bit.
        let px = |v: u8| [v, v, v, 0];
        let mask: Vec<u8> = [0, 255, 0, 255, 0, 0, 255, 255].iter().flat_map(|&v| px(v)).collect();
        let (w, h, rgba) = super::cursor_rgba(None, Some((4, 2, mask))).unwrap();
        assert_eq!((w, h), (4, 1));
        assert_eq!(rgba, [0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 255]);
    }

    /// O colorido com alfa fica com ele; os canais trocam de BGRA para RGBA.
    #[test]
    fn the_color_cursor_keeps_its_alpha() {
        let (_, _, rgba) = super::cursor_rgba(Some((1, 1, vec![0x10, 0x20, 0x30, 0x80])), None).unwrap();
        assert_eq!(rgba, [0x30, 0x20, 0x10, 0x80]);
    }
}
