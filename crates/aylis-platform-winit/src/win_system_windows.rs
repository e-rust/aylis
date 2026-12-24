//! Windows: o sistema e os outros programas vistos pelo app (o `desktop.rs` chama): as teclas
//! modificadoras agora (`GetAsyncKeyState`), o programa em primeiro plano em tela cheia
//! (`SHQueryUserNotificationState` e o retângulo da janela contra o do monitor), as janelas de
//! topo dos outros programas (`EnumWindows`) e a imagem de uma (`PrintWindow`), a imagem de um
//! cursor do sistema (`LoadImageW` e `DrawIconEx`) e a escala do sistema (o DPI do login).

use aylis_core::system_windows::{SystemCursorImage, SystemWindow};
use aylis_core::{CursorShape, Image, Modifiers};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::core::BOOL;

/// Um bitmap de 32 bits (BGRA, de cima para baixo) num DC de memória, com os pixels à mão.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl Dib {
    fn new(width: u32, height: u32) -> Option<Dib> {
        if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Negativa: as linhas de cima para baixo.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: o DC e o bitmap criados aqui são soltos no `Drop`; o ponteiro dos pixels vale
        // enquanto o bitmap existe (`width × height × 4` bytes).
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) if !bits.is_null() => {
                    let old = SelectObject(dc, bitmap.into());
                    Some(Dib { dc, bitmap, old, bits: bits.cast(), width, height })
                }
                _ => {
                    let _ = DeleteDC(dc);
                    None
                }
            }
        }
    }

    /// Os pixels BGRA (o GDI termina o que tinha na fila antes).
    fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: o `GdiFlush` só esvazia a fila do GDI desta thread; os pixels são os do bitmap
        // vivo, do tamanho dele.
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.width as usize * self.height as usize * 4)
        }
    }

    /// Em RGBA opaco.
    fn to_rgba_opaque(&mut self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        for px in self.pixels().chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
        out
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        // SAFETY: o DC e o bitmap são deste `Dib`; o bitmap sai do DC antes de ser apagado.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// O Ctrl, o Shift, o Alt e a tecla Windows apertados agora, em qualquer programa (o bit de
/// cima do `GetAsyncKeyState`).
pub(crate) fn modifier_keys() -> Modifiers {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
    // SAFETY: só lê o estado das teclas.
    let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } as u16 & 0x8000 != 0;
    Modifiers { ctrl: down(VK_CONTROL.0), shift: down(VK_SHIFT.0), alt: down(VK_MENU.0), meta: down(VK_LWIN.0) || down(VK_RWIN.0), ..Default::default() }
}

/// O processo da janela.
fn process_id(hwnd: HWND) -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0u32;
    // SAFETY: só lê o processo da janela para `pid`.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// O nome da classe da janela.
fn class_name(hwnd: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut buffer = [0u16; 128];
    // SAFETY: o sistema escreve no buffer local, no máximo o tamanho dele.
    let n = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..n.max(0) as usize])
}

/// A janela é a área de trabalho, a barra de tarefas ou a prévia dela no Windows 11 (que recebe o
/// foco do tamanho do monitor): o shell, não um programa.
fn is_shell(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetDesktopWindow, GetShellWindow};
    // SAFETY: só pega os identificadores das janelas do shell.
    let (desktop, shell) = unsafe { (GetDesktopWindow(), GetShellWindow()) };
    hwnd == desktop || hwnd == shell || matches!(class_name(hwnd).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow")
}

/// O programa em primeiro plano (outro, não este) está em tela cheia: o Direct3D em tela cheia, o
/// modo de apresentação, ou a janela dele cobre o monitor inteiro (o vídeo no navegador, o jogo em
/// janela sem borda). O estado "ocupado" do sistema não conta: ele vale para qualquer janela por
/// cima do tamanho do monitor, mesmo sem foco (um app de marca d'água o ligava para sempre). A
/// maximizada com barra de título também não: com a barra de tarefas oculta, ela cobre o monitor.
pub(crate) fn foreground_fullscreen() -> bool {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, WS_CAPTION};
    // SAFETY: só lê o estado das janelas e do monitor para variáveis locais.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() || is_shell(foreground) || process_id(foreground) == GetCurrentProcessId() || IsIconic(foreground).as_bool() {
            return false;
        }
        if matches!(SHQueryUserNotificationState(), Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)) {
            return true;
        }
        let captioned = GetWindowLongW(foreground, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        if !IsWindowVisible(foreground).as_bool() || (captioned && IsZoomed(foreground).as_bool()) {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(foreground, &mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let m = info.rcMonitor;
        rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom
    }
}

/// A janela está escondida pelo DWM (a de outra área de trabalho virtual, o app da loja
/// suspenso): visível para o `IsWindowVisible`, mas fora da tela.
fn cloaked(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut value = 0u32;
    // SAFETY: o atributo é um DWORD escrito em `value`, do tamanho informado.
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut value).cast(), size_of::<u32>() as u32) }.is_ok() && value != 0
}

/// A área à vista da janela (sem a sombra: o `DWMWA_EXTENDED_FRAME_BOUNDS`) e o retângulo
/// inteiro dela.
fn visible_rect(hwnd: HWND) -> Option<(RECT, RECT)> {
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut full = RECT::default();
    let mut frame = RECT::default();
    // SAFETY: só lê os retângulos para variáveis locais, do tamanho informado.
    unsafe {
        GetWindowRect(hwnd, &mut full).ok()?;
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size_of::<RECT>() as u32).is_err() {
            frame = full;
        }
    }
    Some((frame, full))
}

/// O executável do processo (só o nome do arquivo); vazio se o sistema não deixa abrir.
fn process_name(pid: u32) -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: o processo é aberto só para consulta e fechado em seguida; o sistema escreve no
    // buffer local até `len`.
    let path = unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buffer.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&buffer[..len as usize])
    };
    path.rsplit(['\\', '/']).next().unwrap_or_default().to_string()
}

/// O processo de quem fez a janela: num app da loja, a de topo é do `ApplicationFrameHost`, e o app
/// é o dono da filha de outro processo.
fn owner_process(hwnd: HWND) -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let frame = process_id(hwnd);
    if class_name(hwnd) != "ApplicationFrameWindow" {
        return frame;
    }
    let mut child = None;
    // SAFETY: só percorre as janelas filhas; uma que deixou de existir encerra a volta.
    while let Ok(next) = unsafe { FindWindowExW(Some(hwnd), child, None, None) } {
        let pid = process_id(next);
        if pid != 0 && pid != frame {
            return pid;
        }
        child = Some(next);
    }
    frame
}

/// A área do conteúdo na tela (`x`, `y`, largura, altura).
fn client_rect(hwnd: HWND) -> Option<(i32, i32, u32, u32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let (mut r, mut origin) = (RECT::default(), POINT::default());
    // SAFETY: só lê a área e converte o ponto, em variáveis locais.
    unsafe {
        GetClientRect(hwnd, &mut r).ok()?;
        ClientToScreen(hwnd, &mut origin).as_bool().then_some((origin.x, origin.y, r.right.max(0) as u32, r.bottom.max(0) as u32))
    }
}

/// As janelas de topo dos outros programas à vista, de cima para baixo: as do Alt+Tab
/// (visíveis, sem `WS_EX_TOOLWINDOW` nem `WS_EX_NOACTIVATE`, sem dona ou com
/// `WS_EX_APPWINDOW`, não escondidas pelo DWM, com título), fora o shell e as deste processo.
pub(crate) fn system_windows() -> Vec<SystemWindow> {
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowPlacement, GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindowVisible, WINDOWPLACEMENT, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` é o ponteiro do vetor de `system_windows`, vivo durante o `EnumWindows`.
        unsafe { (*(list.0 as *mut Vec<isize>)).push(hwnd.0 as isize) };
        BOOL::from(true)
    }
    let mut handles: Vec<isize> = Vec::new();
    // SAFETY: o callback só guarda os identificadores no vetor local, que vive até o fim da chamada.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM((&raw mut handles) as isize)) };
    // SAFETY: só pega o id deste processo.
    let me = unsafe { GetCurrentProcessId() };
    let mut out = Vec::new();
    for handle in handles {
        let hwnd = HWND(handle as *mut _);
        // SAFETY: só lê o estado da janela; uma que deixou de existir dá falso, zero ou erro.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                continue;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if ex & WS_EX_TOOLWINDOW.0 != 0 || (ex & WS_EX_APPWINDOW.0 == 0 && (owned || ex & WS_EX_NOACTIVATE.0 != 0)) {
                continue;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 || cloaked(hwnd) || is_shell(hwnd) {
                continue;
            }
            let pid = owner_process(hwnd);
            if pid == me {
                continue;
            }
            let mut buffer = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(hwnd, &mut buffer);
            let title = String::from_utf16_lossy(&buffer[..n.max(0) as usize]);
            let minimized = IsIconic(hwnd).as_bool();
            let rect = if minimized {
                // A minimizada fica fora da tela: o lugar de quando ela voltar.
                let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                GetWindowPlacement(hwnd, &mut placement).ok().map(|_| placement.rcNormalPosition)
            } else {
                visible_rect(hwnd).map(|(frame, _)| frame)
            };
            let Some(r) = rect else { continue };
            let client = if minimized { None } else { client_rect(hwnd) }.unwrap_or_default();
            out.push(SystemWindow {
                id: handle as u64,
                title,
                process: process_name(pid),
                process_id: pid,
                class: class_name(hwnd),
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(0) as u32,
                height: (r.bottom - r.top).max(0) as u32,
                client_x: client.0,
                client_y: client.1,
                client_width: client.2,
                client_height: client.3,
                minimized,
            });
        }
    }
    out
}

/// A imagem da janela `id` pelo `PrintWindow` com o `PW_RENDERFULLCONTENT` (o que o DWM compõe:
/// também as janelas do Direct3D e dos navegadores, mesmo cobertas), só a área à vista (sem a
/// sombra), reduzida para no máximo `max_width` de largura pelo `StretchBlt` com `HALFTONE`.
pub(crate) fn capture_window(id: u64, max_width: u32) -> Result<Image, String> {
    use windows::Win32::Graphics::Gdi::{HALFTONE, SRCCOPY, SetBrushOrgEx, SetStretchBltMode, StretchBlt};
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, IsIconic, IsWindow};
    let failed = || aylis_core::messages::t("A captura da tela não deu certo.");
    let hwnd = HWND(id as isize as *mut _);
    // SAFETY: só consulta o identificador (um que não é janela dá falso).
    if id == 0 || !unsafe { IsWindow(Some(hwnd)) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
        return Err(failed());
    }
    // O `PrintWindow` espera a janela responder: uma travada prendia a captura.
    // SAFETY: só consulta o estado da janela.
    if unsafe { IsHungAppWindow(hwnd) }.as_bool() {
        return Err(aylis_core::messages::t("A janela não está respondendo."));
    }
    let (frame, full) = visible_rect(hwnd).ok_or_else(failed)?;
    let (fw, fh) = ((full.right - full.left).max(0) as u32, (full.bottom - full.top).max(0) as u32);
    let mut whole = Dib::new(fw, fh).ok_or_else(failed)?;
    // `PW_RENDERFULLCONTENT` (o crate não tem o nome).
    const RENDER_FULL_CONTENT: u32 = 2;
    // SAFETY: a janela existe e o DC é o do `Dib` vivo.
    if !unsafe { PrintWindow(hwnd, whole.dc, PRINT_WINDOW_FLAGS(RENDER_FULL_CONTENT)) }.as_bool() {
        return Err(failed());
    }
    // A área à vista dentro do retângulo inteiro.
    let (cx, cy) = ((frame.left - full.left).clamp(0, fw as i32), (frame.top - full.top).clamp(0, fh as i32));
    let cw = ((frame.right - frame.left).max(1) as u32).min(fw - cx as u32).max(1);
    let ch = ((frame.bottom - frame.top).max(1) as u32).min(fh - cy as u32).max(1);
    let (w, h) = crate::desktop::scaled(cw, ch, max_width);
    let mut target = Dib::new(w, h).ok_or_else(failed)?;
    // SAFETY: os dois DCs são dos `Dib` vivos; as áreas estão dentro dos bitmaps.
    let copied = unsafe {
        SetStretchBltMode(target.dc, HALFTONE);
        let _ = SetBrushOrgEx(target.dc, 0, 0, None);
        StretchBlt(target.dc, 0, 0, w as i32, h as i32, Some(whole.dc), cx, cy, cw as i32, ch as i32, SRCCOPY).as_bool()
    };
    if !copied {
        return Err(failed());
    }
    let _ = whole.pixels();
    Ok(Image::rgba(w, h, target.to_rgba_opaque()))
}

/// A imagem do cursor do sistema de `shape` com `size` pixels de lado (0: o do sistema), no
/// esquema do usuário (a cor e o tamanho das Configurações): o cursor carregado do sistema,
/// desenhado pelo `DrawIconEx` duas vezes, no preto e no branco, e o alfa sai da diferença (vale
/// para os cursores com alfa e para os monocromáticos; o ponto que inverte a tela sai preto).
/// As mãos (`grab`, `grabbing`), que o Windows não tem, são as que o app mostra.
pub(crate) fn cursor_image(shape: CursorShape, size: u32) -> Option<SystemCursorImage> {
    use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
    use windows::Win32::UI::WindowsAndMessaging::{
        DI_NORMAL, DestroyCursor, DrawIconEx, GetIconInfo, GetSystemMetrics, HCURSOR, HICON, ICONINFO, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW,
        IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IDC_WAIT, IMAGE_CURSOR, LR_DEFAULTCOLOR, LoadCursorW, LoadImageW, SM_CXCURSOR,
    };
    if matches!(shape, CursorShape::Grab | CursorShape::Grabbing) {
        return crate::hand_cursors::image(shape, size);
    }
    // A caneta (`IDC_PEN`, 32631) não está no crate `windows`: o número do recurso, como os outros.
    const IDC_PEN: windows::core::PCWSTR = windows::core::PCWSTR(32631 as *const u16);
    let name = match shape {
        CursorShape::Default => IDC_ARROW,
        CursorShape::Pointer => IDC_HAND,
        CursorShape::Text => IDC_IBEAM,
        CursorShape::Wait => IDC_WAIT,
        CursorShape::Crosshair => IDC_CROSS,
        CursorShape::Move => IDC_SIZEALL,
        CursorShape::NotAllowed => IDC_NO,
        CursorShape::ResizeHorizontal => IDC_SIZEWE,
        CursorShape::ResizeVertical => IDC_SIZENS,
        CursorShape::ResizeNeSw => IDC_SIZENESW,
        CursorShape::ResizeNwSe => IDC_SIZENWSE,
        CursorShape::Progress => IDC_APPSTARTING,
        CursorShape::Help => IDC_HELP,
        CursorShape::Pen => IDC_PEN,
        _ => return None,
    };
    // SAFETY: só lê a medida do sistema.
    let side = if size == 0 { unsafe { GetSystemMetrics(SM_CXCURSOR) }.max(1) as u32 } else { size.clamp(1, 256) };
    // SAFETY: o cursor carregado no tamanho pedido é deste código e sai com o `DestroyCursor`; o
    // compartilhado do `LoadCursorW` (o caminho de reserva) não é destruído; os bitmaps do
    // `GetIconInfo` são apagados; o desenho vai para o `Dib` vivo.
    unsafe {
        let (cursor, own) = match LoadImageW(None, name, IMAGE_CURSOR, side as i32, side as i32, LR_DEFAULTCOLOR) {
            Ok(h) if !h.is_invalid() => (HCURSOR(h.0), true),
            _ => (LoadCursorW(None, name).ok()?, false),
        };
        let icon = HICON(cursor.0);
        let mut info = ICONINFO::default();
        let natural = if GetIconInfo(icon, &mut info).is_ok() {
            // O tamanho do desenho do cursor (o monocromático tem a máscara com o dobro da altura).
            let source = if !info.hbmColor.is_invalid() { info.hbmColor } else { info.hbmMask };
            let mut bitmap = BITMAP::default();
            let got = GetObjectW(source.into(), size_of::<BITMAP>() as i32, Some((&raw mut bitmap).cast()));
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor.into());
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(info.hbmMask.into());
            }
            (got > 0 && bitmap.bmWidth > 0).then_some(bitmap.bmWidth as u32)
        } else {
            None
        };
        let natural = natural.unwrap_or(side);
        let hot = |v: u32| (u64::from(v) * u64::from(side) / u64::from(natural.max(1))).min(u64::from(side - 1)) as u32;
        let (hot_x, hot_y) = (hot(info.xHotspot), hot(info.yHotspot));
        let mut dib = Dib::new(side, side)?;
        let mut draw = |background: u8| -> Option<Vec<u8>> {
            dib.pixels().fill(background);
            DrawIconEx(dib.dc, 0, 0, icon, side as i32, side as i32, 0, None, DI_NORMAL).ok()?;
            Some(dib.pixels().to_vec())
        };
        let black = draw(0);
        let white = draw(255);
        if own {
            let _ = DestroyCursor(cursor);
        }
        let (black, white) = (black?, white?);
        Some(SystemCursorImage { width: side, height: side, hot_x, hot_y, rgba: unblend(&black, &white) })
    }
}

/// Os pixels RGBA de um desenho feito no preto (`black`) e no branco (`white`), em BGRA: o alfa
/// é o quanto o fundo deixou de aparecer, e a cor, a do preto sem a mistura. O ponto que inverte
/// a tela (no preto, claro; no branco, escuro) sai preto opaco.
fn unblend(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(black.len());
    for (b, w) in black.chunks_exact(4).zip(white.chunks_exact(4)) {
        let inverted = (0..3).any(|c| w[c] < b[c]);
        if inverted {
            out.extend_from_slice(&[0, 0, 0, 255]);
            continue;
        }
        let through = (0..3).map(|c| w[c] - b[c]).max().unwrap_or(0);
        let alpha = 255 - through;
        if alpha == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        let color = |c: usize| ((u32::from(b[c]) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8;
        out.extend_from_slice(&[color(2), color(1), color(0), alpha]);
    }
    out
}

/// A escala do sistema: o DPI do login (o que o `GetDeviceCaps` dá da tela, o mesmo do
/// `GetDpiForSystem`) / 96.
pub(crate) fn system_scale() -> Option<f64> {
    use windows::Win32::Graphics::Gdi::{GetDeviceCaps, LOGPIXELSX};
    // SAFETY: o DC da tela é pego e solto aqui; só lê a medida.
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let dpi = GetDeviceCaps(Some(screen), LOGPIXELSX);
        ReleaseDC(None, screen);
        (dpi > 0).then(|| f64::from(dpi) / 96.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O cursor da seta do sistema: o tamanho pedido, a ponta dentro da imagem e na parte
    /// pintada (o canto de cima à esquerda da seta), e pixels transparentes em volta.
    #[test]
    fn the_arrow_cursor_has_pixels_and_its_tip_inside() {
        let arrow = cursor_image(CursorShape::Default, 48).expect("a seta");
        assert_eq!((arrow.width, arrow.height), (48, 48));
        assert_eq!(arrow.rgba.len(), 48 * 48 * 4);
        assert!(arrow.hot_x < arrow.width && arrow.hot_y < arrow.height, "ponta ({}, {})", arrow.hot_x, arrow.hot_y);
        let alpha = |x: u32, y: u32| arrow.rgba[((y * arrow.width + x) * 4 + 3) as usize];
        let opaque = (0..48).flat_map(|y| (0..48).map(move |x| (x, y))).filter(|&(x, y)| alpha(x, y) > 128).count();
        assert!(opaque > 20 && opaque < 48 * 48 / 2, "a seta tem {opaque} pixels opacos");
        // Perto da ponta há pixel pintado (a seta começa nela).
        let near = (arrow.hot_y.saturating_sub(2)..(arrow.hot_y + 3).min(48)).any(|y| (arrow.hot_x.saturating_sub(2)..(arrow.hot_x + 3).min(48)).any(|x| alpha(x, y) > 0));
        assert!(near, "nada pintado perto da ponta");
        // O PNG em base64 do registro.
        let json = arrow.to_json();
        assert!(json.starts_with("{\"png\":\"iVBORw0KGgo") && json.contains("\"width\":48"), "{}", &json[..60.min(json.len())]);
        // O tamanho do sistema, as mãos do app e a forma sem cursor.
        assert!(cursor_image(CursorShape::Text, 0).is_some_and(|c| c.width > 0));
        assert!(cursor_image(CursorShape::Grab, 32).is_some_and(|c| c.width == 32 && c.hot_x == 16));
        assert!(cursor_image(CursorShape::None, 32).is_none());
    }

    /// As três formas acrescentadas em 19/12 vêm do esquema, no tamanho grande pedido, e cada uma
    /// é um desenho diferente da seta.
    #[test]
    fn the_progress_help_and_pen_cursors_come_from_the_scheme() {
        let arrow = cursor_image(CursorShape::Default, 128).expect("a seta").rgba;
        for shape in [CursorShape::Progress, CursorShape::Help, CursorShape::Pen] {
            let image = cursor_image(shape, 128).unwrap_or_else(|| panic!("{shape:?}"));
            assert_eq!((image.width, image.height), (128, 128), "{shape:?}");
            assert!(image.rgba.chunks(4).any(|p| p[3] > 128), "{shape:?} vazio");
            assert_ne!(image.rgba, arrow, "{shape:?} saiu igual à seta");
        }
    }

    /// O desenho no preto e no branco: o transparente, o opaco, o meio-termo e o que inverte.
    #[test]
    fn the_alpha_comes_from_the_two_backgrounds() {
        let black = [0, 0, 0, 0, 10, 20, 30, 0, 64, 64, 64, 0, 255, 255, 255, 0];
        let white = [255, 255, 255, 0, 10, 20, 30, 0, 191, 191, 191, 0, 0, 0, 0, 0];
        assert_eq!(unblend(&black, &white), vec![0, 0, 0, 0, 30, 20, 10, 255, 128, 128, 128, 128, 0, 0, 0, 255]);
    }

    /// A escala do sistema, a lista das janelas (pode estar vazia num ambiente sem janelas) e o
    /// estado das teclas e da tela cheia, sem janela à vista.
    #[test]
    fn the_system_answers_without_a_window() {
        let scale = system_scale().expect("a escala");
        assert!((0.5..=8.0).contains(&scale), "{scale}");
        let windows = system_windows();
        let me = std::process::id();
        assert!(windows.iter().all(|w| w.process_id != me && !w.title.is_empty() && w.id != 0), "{windows:?}");
        let _ = (modifier_keys(), foreground_fullscreen());
        // A captura de uma janela que não existe: o erro.
        assert!(capture_window(0, 100).is_err());
        assert!(windows.iter().all(|w| w.minimized || (w.client_width <= w.width && w.process != "ApplicationFrameHost.exe")), "{windows:?}");
        if let Some(first) = windows.iter().find(|w| !w.minimized && w.width > 50 && w.height > 50) {
            // Uma janela de outro programa à vista: a miniatura com a largura pedida (a janela
            // pode recusar a captura, o erro também vale).
            if let Ok(image) = capture_window(first.id, 64) {
                assert_eq!(image.known_size().map(|s| s.width as u32), Some(64.min(first.width)));
            }
        }
    }
}
