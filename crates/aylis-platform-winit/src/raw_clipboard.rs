//! A área de transferência do Windows inteira e sem `Ui`: para quem a leva a outra máquina (o acesso
//! remoto) ou guarda o histórico dela. [`ClipboardSnapshot::read`] lê todos os formatos que fazem
//! sentido fora do programa que copiou; [`ClipboardSession`] é uma thread própria, que avisa cada cópia
//! de outro programa e grava sem ouvir o próprio eco. Num app com tela, a cópia comum é a do
//! `Ui::clipboard`.
//!
//! Só no Windows; nos outros, o erro.

use std::path::PathBuf;

/// Um formato: o número de um padrão do Windows (o `CF_*`) ou o nome de um registrado, cujo número
/// muda de uma máquina para outra.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClipboardFormat {
    Standard(u32),
    Named(String),
}

/// Um formato e os bytes dele, como o Windows os guarda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardItem {
    pub format: ClipboardFormat,
    pub data: Vec<u8>,
}

/// O que estava copiado num momento.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardSnapshot {
    pub items: Vec<ClipboardItem>,
    /// Os arquivos copiados no Explorer (o `CF_HDROP`), pelos caminhos desta máquina.
    pub files: Vec<PathBuf>,
    /// Os formatos que não couberam no limite pedido.
    pub skipped: Vec<ClipboardFormat>,
    /// O número da cópia ([`clipboard_sequence`]).
    pub sequence: u32,
}

impl ClipboardSnapshot {
    /// Lê o que está copiado, até `limit` bytes ao todo. Ficam de fora o que só vale nesta máquina (os
    /// objetos OLE, as referências do Explorer, os desenhos por identificador do GDI) e o que o
    /// Windows recria a partir de outro (o texto ANSI do Unicode, o DIB do DIBV5). O metafile do Office
    /// (`CF_ENHMETAFILE`) vem em bytes. O erro: outro programa está com a área de transferência aberta.
    pub fn read(limit: usize) -> Result<Self, String> {
        imp::read(limit)
    }
}

/// O número da cópia de agora: muda a cada gravação, de qualquer programa. `None` fora do Windows.
pub fn clipboard_sequence() -> Option<u32> {
    imp::sequence()
}

/// Uma thread própria ligada à área de transferência. Soltar o valor a encerra e tira os arquivos
/// virtuais dela que ainda estiverem copiados.
pub struct ClipboardSession(imp::Session);

impl ClipboardSession {
    /// Abre a sessão. `on_change` recebe o número de cada cópia de **outro** programa, na thread da
    /// sessão, um instante depois da última gravação (há programas que gravam em etapas); o que
    /// esta sessão gravou não é avisado. O que já estava copiado também não: leia com
    /// [`ClipboardSnapshot::read`].
    pub fn open(on_change: impl FnMut(u32) + Send + 'static) -> Result<Self, String> {
        imp::Session::open(Box::new(on_change)).map(Self)
    }

    /// Grava os formatos no lugar do que havia e devolve o número da cópia. Pode ser chamado de dentro
    /// do `on_change`.
    pub fn set(&self, items: Vec<ClipboardItem>) -> Result<u32, String> {
        self.0.write(imp::Content { items, #[cfg(feature = "virtual-files")] files: None })
    }

    /// Como o [`set`](Self::set), com arquivos que ainda não existem no disco: são lidos da origem só ao
    /// colar, com a janela de progresso do Windows. O metafile não vai junto.
    #[cfg(feature = "virtual-files")]
    pub fn set_with_files(&self, items: Vec<ClipboardItem>, files: std::sync::Arc<dyn aylis_core::virtual_files::VirtualFileSource>) -> Result<u32, String> {
        self.0.write(imp::Content { items, files: Some(files) })
    }
}

#[cfg(not(windows))]
mod imp {
    fn unavailable<T>() -> Result<T, String> {
        Err(aylis_core::messages::t("Ler todos os formatos da área de transferência só existe no Windows."))
    }

    pub(super) fn read(_: usize) -> Result<super::ClipboardSnapshot, String> {
        unavailable()
    }

    pub(super) fn sequence() -> Option<u32> {
        None
    }

    #[allow(dead_code)]
    pub(super) struct Content {
        pub items: Vec<super::ClipboardItem>,
        #[cfg(feature = "virtual-files")]
        pub files: Option<std::sync::Arc<dyn aylis_core::virtual_files::VirtualFileSource>>,
    }

    pub(super) struct Session;

    impl Session {
        pub fn open(_: Box<dyn FnMut(u32) + Send>) -> Result<Self, String> {
            unavailable()
        }

        pub fn write(&self, _: Content) -> Result<u32, String> {
            unavailable()
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW, GetClipboardSequenceNumber, OpenClipboard,
        RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::{
        CF_BITMAP, CF_DIB, CF_DIBV5, CF_DSPENHMETAFILE, CF_DSPTEXT, CF_ENHMETAFILE, CF_GDIOBJLAST, CF_HDROP, CF_METAFILEPICT, CF_OEMTEXT, CF_OWNERDISPLAY, CF_PALETTE, CF_PRIVATEFIRST, CF_TEXT,
        CF_UNICODETEXT, CLIPBOARD_FORMAT, OleInitialize, OleIsCurrentClipboard, OleSetClipboard, OleUninitialize,
    };
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WM_TIMER, WNDCLASSW,
    };
    use windows::core::{HSTRING, w};

    use super::{ClipboardFormat, ClipboardItem, ClipboardSnapshot};

    /// Os registrados que só valem nesta máquina: os objetos OLE e as referências do Explorer.
    const LOCAL_ONLY: [&str; 14] = [
        "DataObject",
        "Ole Private Data",
        "Shell IDList Array",
        "Shell Object Offsets",
        "FileName",
        "FileNameW",
        "FileGroupDescriptor",
        "FileGroupDescriptorW",
        "FileContents",
        "Preferred DropEffect",
        "DropDescription",
        "DragImageBits",
        "DragContext",
        "UsingDefaultDragImage",
    ];

    /// O formato vale fora daqui, entre os `present`.
    fn travels(format: u32, name: Option<&str>, present: &[u32]) -> bool {
        if let Some(name) = name {
            return !LOCAL_ONLY.iter().any(|l| l.eq_ignore_ascii_case(name));
        }
        let Ok(id) = u16::try_from(format).map(CLIPBOARD_FORMAT) else { return false };
        let has = |f: CLIPBOARD_FORMAT| present.contains(&u32::from(f.0));
        match id {
            // Os identificadores do GDI, o desenho pelo dono e os privados do programa.
            CF_BITMAP | CF_PALETTE | CF_METAFILEPICT | CF_OWNERDISPLAY | CF_HDROP => false,
            f if (CF_DSPTEXT.0..=CF_DSPENHMETAFILE.0).contains(&f.0) || (CF_PRIVATEFIRST.0..=CF_GDIOBJLAST.0).contains(&f.0) => false,
            CF_TEXT | CF_OEMTEXT => !has(CF_UNICODETEXT),
            CF_DIB => !has(CF_DIBV5),
            _ => true,
        }
    }

    fn format_name(format: u32) -> Option<String> {
        if format < 0xC000 {
            return None;
        }
        let mut name = [0u16; 256];
        // SAFETY: o destino é nosso.
        let n = unsafe { GetClipboardFormatNameW(format, &mut name) };
        (n > 0).then(|| String::from_utf16_lossy(&name[..n as usize]))
    }

    /// O número do formato nesta máquina.
    fn number(format: &ClipboardFormat) -> u32 {
        match format {
            ClipboardFormat::Standard(n) => *n,
            // SAFETY: o nome é uma string terminada em zero que vive durante a chamada.
            ClipboardFormat::Named(name) => unsafe { RegisterClipboardFormatW(&HSTRING::from(name.as_str())) },
        }
    }

    pub(super) fn sequence() -> Option<u32> {
        // SAFETY: só lê um contador.
        Some(unsafe { GetClipboardSequenceNumber() })
    }

    /// Aberta até sair de cena.
    struct Open;

    impl Open {
        fn new(owner: Option<HWND>) -> Result<Self, String> {
            let mut last = String::new();
            // Outro programa pode estar com ela por um instante.
            for _ in 0..10 {
                // SAFETY: a janela, se houver, é a da sessão.
                match unsafe { OpenClipboard(owner) } {
                    Ok(()) => return Ok(Self),
                    Err(e) => last = e.message(),
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(last)
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: aberta por este valor.
            let _ = unsafe { CloseClipboard() };
        }
    }

    /// Os bytes de um formato, até `limit`. `Err`: passou do limite.
    fn bytes(format: u32, limit: usize) -> Result<Option<Vec<u8>>, ()> {
        // SAFETY: a área de transferência está aberta (só o `read` chama), e o que ela devolve é dela até
        // fechar: um metafile no `CF_ENHMETAFILE`, e memória global nos outros, travada durante a cópia e
        // lida no tamanho que o sistema diz.
        unsafe {
            let Ok(handle) = GetClipboardData(format) else { return Ok(None) };
            if format == u32::from(CF_ENHMETAFILE.0) {
                let metafile = HENHMETAFILE(handle.0);
                let size = GetEnhMetaFileBits(metafile, None) as usize;
                if size > limit {
                    return Err(());
                }
                let mut out = vec![0; size];
                return Ok((size > 0 && GetEnhMetaFileBits(metafile, Some(&mut out)) as usize == size).then_some(out));
            }
            let memory = HGLOBAL(handle.0);
            let size = GlobalSize(memory);
            if size > limit {
                return Err(());
            }
            let at = GlobalLock(memory).cast::<u8>().cast_const();
            if at.is_null() {
                return Ok(None);
            }
            let out = std::slice::from_raw_parts(at, size).to_vec();
            let _ = GlobalUnlock(memory);
            Ok(Some(out))
        }
    }

    /// Os caminhos do `CF_HDROP`, com a área de transferência aberta.
    fn files() -> Vec<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        // SAFETY: aberta (só o `read` chama); a lista é dela até fechar.
        unsafe {
            let Ok(handle) = GetClipboardData(u32::from(CF_HDROP.0)) else { return Vec::new() };
            let list = HDROP(handle.0);
            (0..DragQueryFileW(list, u32::MAX, None))
                .map(|i| {
                    let mut path = vec![0u16; DragQueryFileW(list, i, None) as usize + 1];
                    let n = DragQueryFileW(list, i, Some(&mut path)) as usize;
                    std::ffi::OsString::from_wide(&path[..n]).into()
                })
                .collect()
        }
    }

    pub(super) fn read(limit: usize) -> Result<ClipboardSnapshot, String> {
        let _open = Open::new(None)?;
        let mut present = Vec::new();
        let mut format = 0;
        loop {
            // SAFETY: aberta acima.
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            present.push(format);
        }
        let mut out = ClipboardSnapshot { sequence: sequence().unwrap_or_default(), ..Default::default() };
        let mut left = limit;
        for &format in &present {
            let name = format_name(format);
            if !travels(format, name.as_deref(), &present) {
                continue;
            }
            let id = name.map_or(ClipboardFormat::Standard(format), ClipboardFormat::Named);
            match bytes(format, left) {
                Ok(Some(data)) => {
                    left -= data.len();
                    out.items.push(ClipboardItem { format: id, data });
                }
                Ok(None) => {}
                Err(()) => out.skipped.push(id),
            }
        }
        if present.contains(&u32::from(CF_HDROP.0)) {
            out.files = files();
        }
        Ok(out)
    }

    /// Põe os bytes, com a área de transferência aberta e esvaziada: ela passa a ser a dona.
    fn put(format: u32, data: &[u8]) -> Result<(), String> {
        // SAFETY: a memória é alocada com o tamanho dos bytes e travada durante a cópia; o que a área de
        // transferência não aceitou continua nosso e é solto aqui.
        unsafe {
            if format == u32::from(CF_ENHMETAFILE.0) {
                let metafile = SetEnhMetaFileBits(data);
                if metafile.is_invalid() {
                    return Err("CF_ENHMETAFILE".into());
                }
                return SetClipboardData(format, Some(HANDLE(metafile.0))).map(drop).map_err(|e| {
                    let _ = DeleteEnhMetaFile(Some(metafile));
                    e.message()
                });
            }
            let memory = GlobalAlloc(GHND, data.len().max(1)).map_err(|e| e.message())?;
            let at = GlobalLock(memory).cast::<u8>();
            if at.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(windows::core::Error::from_thread().message());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), at, data.len());
            let _ = GlobalUnlock(memory);
            SetClipboardData(format, Some(HANDLE(memory.0))).map(drop).map_err(|e| {
                let _ = GlobalFree(Some(memory));
                e.message()
            })
        }
    }

    pub(super) struct Content {
        pub items: Vec<ClipboardItem>,
        #[cfg(feature = "virtual-files")]
        pub files: Option<std::sync::Arc<dyn aylis_core::virtual_files::VirtualFileSource>>,
    }

    /// O que a thread da sessão guarda.
    struct State {
        window: HWND,
        on_change: Option<Box<dyn FnMut(u32) + Send>>,
        requests: Receiver<(Content, Sender<Result<u32, String>>)>,
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
        /// O número da última gravação desta sessão.
        static WRITTEN: Cell<Option<u32>> = const { Cell::new(None) };
        /// Os arquivos virtuais que esta sessão pôs na área de transferência.
        static OBJECT: RefCell<Option<IDataObject>> = const { RefCell::new(None) };
    }

    /// Chegou algo para gravar.
    const WM_WRITE: u32 = WM_APP + 1;
    const READ_TIMER: usize = 1;
    /// Quanto esperar depois da última gravação antes de avisar: o Office e o .NET gravam em etapas e
    /// falham se alguém abrir a área de transferência no meio.
    const SETTLE_MS: u32 = 150;

    /// Grava na thread da sessão.
    fn write(window: HWND, content: &Content) -> Result<u32, String> {
        #[cfg(feature = "virtual-files")]
        if let Some(files) = &content.files {
            let items = content.items.iter().filter(|i| i.format != ClipboardFormat::Standard(u32::from(CF_ENHMETAFILE.0)));
            let items = items.filter_map(|i| Some((u16::try_from(number(&i.format)).ok().filter(|n| *n != 0)?, i.data.clone()))).collect();
            let object = crate::win_virtual_files::data_object_with(files.clone(), items);
            crate::win_virtual_files::set_clipboard(&object)?;
            OBJECT.set(Some(object));
            return Ok(note_written());
        }
        let open = Open::new(Some(window))?;
        // SAFETY: aberta acima, com a janela da sessão como dona.
        unsafe { EmptyClipboard() }.map_err(|e| e.message())?;
        OBJECT.set(None);
        let mut result = Ok(());
        for item in &content.items {
            // Um formato recusado não impede os outros.
            if let Err(e) = put(number(&item.format), &item.data) {
                result = Err(format!("{:?}: {e}", item.format));
            }
        }
        // O número só muda ao fechar.
        drop(open);
        let sequence = note_written();
        result.map(|()| sequence)
    }

    fn note_written() -> u32 {
        let now = sequence().unwrap_or_default();
        WRITTEN.set(Some(now));
        now
    }

    pub(super) struct Session {
        window: isize,
        requests: Sender<(Content, Sender<Result<u32, String>>)>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Session {
        pub fn open(on_change: Box<dyn FnMut(u32) + Send>) -> Result<Self, String> {
            let (tx, requests) = channel();
            let (ready, opened) = channel();
            let thread = std::thread::Builder::new().name("aylis-clipboard".into()).spawn(move || run(on_change, requests, &ready)).map_err(|e| e.to_string())?;
            let window = opened.recv().map_err(|e| e.to_string())??;
            Ok(Self { window, requests: tx, thread: Some(thread) })
        }

        pub fn write(&self, content: Content) -> Result<u32, String> {
            // De dentro do `on_change`, a thread já é a da sessão.
            if self.on_its_thread() {
                return write(HWND(self.window as *mut _), &content);
            }
            let (reply, answer) = channel();
            self.requests.send((content, reply)).map_err(|e| e.to_string())?;
            self.post(WM_WRITE)?;
            answer.recv().map_err(|e| e.to_string())?
        }

        fn on_its_thread(&self) -> bool {
            self.thread.as_ref().is_some_and(|t| t.thread().id() == std::thread::current().id())
        }

        fn post(&self, message: u32) -> Result<(), String> {
            // SAFETY: só põe uma mensagem na fila da janela da sessão.
            unsafe { PostMessageW(Some(HWND(self.window as *mut _)), message, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            let _ = self.post(WM_CLOSE);
            // Solta de dentro do `on_change`, a thread acaba sozinha.
            if !self.on_its_thread()
                && let Some(thread) = self.thread.take()
            {
                let _ = thread.join();
            }
        }
    }

    type Requests = Receiver<(Content, Sender<Result<u32, String>>)>;

    fn run(on_change: Box<dyn FnMut(u32) + Send>, requests: Requests, ready: &Sender<Result<isize, String>>) {
        // SAFETY: a janela é só de mensagens, desta thread, e a classe tem um nome só nosso (registrada
        // de novo por outra sessão, a primeira vale); o OLE é ligado e desligado aqui, com o apartamento
        // que o Explorer chama para ler os arquivos virtuais.
        unsafe {
            let ole = OleInitialize(None);
            let module = GetModuleHandleW(None).unwrap_or_default();
            let class = w!("AylisClipboardSession");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: class, ..Default::default() });
            let window = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None)
                .and_then(|window| AddClipboardFormatListener(window).map(|()| window));
            match window {
                Ok(window) => {
                    STATE.set(Some(State { window, on_change: Some(on_change), requests }));
                    let _ = ready.send(Ok(window.0 as isize));
                    let mut message = MSG::default();
                    while GetMessageW(&mut message, None, 0, 0).as_bool() {
                        DispatchMessageW(&message);
                    }
                }
                Err(e) => drop(ready.send(Err(e.message()))),
            }
            // Colar depois do fim da sessão falharia: os arquivos dela saem.
            if let Some(object) = OBJECT.take()
                && OleIsCurrentClipboard(&object).is_ok()
            {
                let _ = OleSetClipboard(None);
            }
            STATE.set(None);
            if ole.is_ok() {
                OleUninitialize();
            }
        }
    }

    unsafe extern "system" fn proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_CLIPBOARDUPDATE => {
                // SAFETY: o timer é desta janela.
                unsafe { SetTimer(Some(window), READ_TIMER, SETTLE_MS, None) };
            }
            WM_TIMER if wparam.0 == READ_TIMER => {
                // SAFETY: o timer posto acima.
                let _ = unsafe { KillTimer(Some(window), READ_TIMER) };
                let now = sequence();
                if now != WRITTEN.get() {
                    // Fora do estado enquanto roda: ele pode gravar por esta mesma sessão.
                    let on_change = STATE.with_borrow_mut(|s| s.as_mut().and_then(|s| s.on_change.take()));
                    if let (Some(mut on_change), Some(now)) = (on_change, now) {
                        // Um pânico daqui não pode atravessar o Windows; o relatório dele já saiu.
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| on_change(now)));
                        STATE.with_borrow_mut(|s| s.as_mut().map(|s| s.on_change = Some(on_change)));
                    }
                }
            }
            WM_WRITE => {
                while let Some((window, (content, reply))) = STATE.with_borrow(|s| s.as_ref().and_then(|s| Some((s.window, s.requests.try_recv().ok()?)))) {
                    let _ = reply.send(write(window, &content));
                }
            }
            WM_CLOSE => {
                // SAFETY: a janela é desta thread.
                let _ = unsafe { DestroyWindow(window) };
            }
            WM_DESTROY => {
                // SAFETY: a janela que ouvia, e o fim do laço desta thread.
                unsafe {
                    let _ = RemoveClipboardFormatListener(window);
                    PostQuitMessage(0);
                }
            }
            // SAFETY: segue com os mesmos argumentos.
            _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
        LRESULT(0)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_what_makes_sense_elsewhere_travels() {
            let n = |f: CLIPBOARD_FORMAT| u32::from(f.0);
            let all = [n(CF_TEXT), n(CF_UNICODETEXT), n(CF_DIB)];
            assert!(!travels(n(CF_TEXT), None, &all) && travels(n(CF_UNICODETEXT), None, &all));
            assert!(travels(n(CF_TEXT), None, &[n(CF_TEXT)]), "sozinho, vai");
            assert!(travels(n(CF_DIB), None, &all) && !travels(n(CF_DIB), None, &[n(CF_DIBV5)]));
            for local in [CF_BITMAP, CF_HDROP, CF_DSPTEXT, CF_PRIVATEFIRST] {
                assert!(!travels(n(local), None, &all));
            }
            assert!(travels(0xC123, Some("HTML Format"), &all) && !travels(0xC124, Some("dataobject"), &all));
        }
    }
}
