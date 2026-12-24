//! Os arquivos que saem do app no macOS: o arrasto para fora da janela (`Ui::begin_drag_files`) e os
//! arquivos virtuais, no arrasto e na área de transferência.
//!
//! No arrasto, um arquivo do disco vai como o endereço dele, e o virtual, como uma promessa (o
//! `NSFilePromiseProvider`): o destino diz a pasta, e o conteúdo é gravado nela numa fila do
//! sistema. Ao colar, o Finder não aceita promessas: a área de transferência pede o endereço na
//! hora de colar, e o arquivo é gravado numa pasta temporária do app antes de responder.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use aylis_core::virtual_files::DraggedFiles;
#[cfg(feature = "virtual-files")]
use aylis_core::virtual_files::{VirtualFile, VirtualFileSource, checked_files};
use objc2::declare::ClassBuilder;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

/// `NSDragOperationCopy`.
const COPY: usize = 1;

type Ended = Box<dyn FnOnce(bool) + Send>;

/// O arrasto em curso: quem quer saber do fim.
static ENDED: Mutex<Option<Ended>> = Mutex::new(None);

fn ns(text: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(text)
}

// SAFETY: quem chama entrega um NSString vivo ou nulo.
unsafe fn text(value: Object) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: quem chama passa um `NSString`; o texto vale até o fim desta função.
    unsafe {
        let utf8: *const std::ffi::c_char = msg_send![value, UTF8String];
        if utf8.is_null() { String::new() } else { std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

fn file_url(path: &Path) -> Object {
    // SAFETY: o caminho é texto; a URL volta com a posse do sistema (autorelease).
    unsafe { msg_send![class!(NSURL), fileURLWithPath: &*ns(&path.to_string_lossy())] }
}

extern "C" fn operation_mask(_: *mut AnyObject, _: Sel, _session: Object, _context: isize) -> usize {
    COPY
}

extern "C" fn drag_ended(_: *mut AnyObject, _: Sel, _session: Object, _at: NSPoint, operation: usize) {
    if let Some(ended) = ENDED.lock().ok().and_then(|mut e| e.take()) {
        ended(operation != 0);
    }
}

/// O objeto que responde ao sistema (a origem do arrasto, a promessa e a área de transferência).
/// Um só, que vive até o fim do programa.
fn helper() -> Object {
    static HELPER: OnceLock<usize> = OnceLock::new();
    *HELPER.get_or_init(|| {
        let mut class = ClassBuilder::new("AylisFilesOut", class!(NSObject)).expect("a classe é registrada uma vez");
        // SAFETY: as assinaturas são as dos protocolos do AppKit; a instância nunca é solta.
        unsafe {
            class.add_method(sel!(draggingSession:sourceOperationMaskForDraggingContext:), operation_mask as extern "C" fn(_, _, _, _) -> _);
            class.add_method(sel!(draggingSession:endedAtPoint:operation:), drag_ended as extern "C" fn(_, _, _, _, _));
            #[cfg(feature = "virtual-files")]
            virtual_files::add_methods(&mut class);
            let class: &'static AnyClass = class.register();
            let object: Object = msg_send![class, new];
            object as usize
        }
    }) as Object
}

/// Começa o arrasto de `files` com o evento de mouse de agora. Volta logo; `ended` vem no fim.
pub(crate) fn drag(files: &DraggedFiles, ended: Ended) -> Result<(), String> {
    let window_missing = || aylis_core::messages::t("A janela do form ainda não existe.");
    // SAFETY: tudo na thread principal, com objetos do sistema conferidos; o que é criado com
    // `alloc` é solto depois de entregue.
    unsafe {
        let app: Object = msg_send![class!(NSApplication), sharedApplication];
        let event: Object = msg_send![app, currentEvent];
        if event.is_null() {
            return Err(window_missing());
        }
        let window: Object = msg_send![event, window];
        let view: Object = if window.is_null() { NIL } else { msg_send![window, contentView] };
        if view.is_null() {
            return Err(window_missing());
        }
        let at: NSPoint = msg_send![event, locationInWindow];
        let at: NSPoint = msg_send![view, convertPoint: at, fromView: NIL];
        let items: Object = msg_send![class!(NSMutableArray), array];
        for (writer, icon) in writers(files)? {
            let item: Object = msg_send![class!(NSDraggingItem), alloc];
            let item: Object = msg_send![item, initWithPasteboardWriter: writer];
            let frame = NSRect::new(NSPoint::new(at.x - 16.0, at.y - 16.0), NSSize::new(32.0, 32.0));
            let _: () = msg_send![item, setDraggingFrame: frame, contents: icon];
            let _: () = msg_send![items, addObject: item];
            let _: () = msg_send![item, release];
        }
        if let Ok(mut slot) = ENDED.lock() {
            *slot = Some(ended);
        }
        let session: Object = msg_send![view, beginDraggingSessionWithItems: items, event: event, source: helper()];
        if session.is_null() {
            drag_ended(NIL, sel!(draggingSession:endedAtPoint:operation:), NIL, at, 0);
        }
    }
    Ok(())
}

/// O que vai na área do arrasto, por arquivo, e o ícone dele.
unsafe fn writers(files: &DraggedFiles) -> Result<Vec<(Object, Object)>, String> {
    // SAFETY: como no `drag`.
    unsafe {
        let workspace: Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        match files {
            DraggedFiles::Paths(paths) => paths
                .iter()
                .map(|path| {
                    if !Path::new(path).exists() {
                        return Err(aylis_core::messages::t("Um dos arquivos a arrastar não existe."));
                    }
                    let icon: Object = msg_send![workspace, iconForFile: &*ns(path)];
                    Ok((file_url(Path::new(path)), icon))
                })
                .collect(),
            #[cfg(feature = "virtual-files")]
            DraggedFiles::Virtual(source) => virtual_files::promises(source.clone(), workspace),
            #[cfg(not(feature = "virtual-files"))]
            DraggedFiles::Virtual(_) => Err(aylis_core::virtual_files::unsupported()),
        }
    }
}

#[cfg(feature = "virtual-files")]
pub(crate) use virtual_files::copy;

#[cfg(feature = "virtual-files")]
mod virtual_files {
    use super::*;
    use block2::Block;

    /// Uma oferta: a origem e a lista já conferida. A do arrasto fica guardada depois do fim dele: a
    /// promessa é cumprida em seguida.
    struct Offer {
        source: Arc<dyn VirtualFileSource>,
        files: Vec<(Option<usize>, VirtualFile)>,
        /// Onde os arquivos colados são gravados.
        folder: Option<PathBuf>,
    }

    static DRAGGED: Mutex<Option<Arc<Offer>>> = Mutex::new(None);
    static COPIED: Mutex<Option<Arc<Offer>>> = Mutex::new(None);

    impl Offer {
        fn new(source: Arc<dyn VirtualFileSource>, folder: Option<PathBuf>) -> Result<Arc<Self>, String> {
            let files = checked_files(&*source).map_err(|e| e.to_string())?;
            Ok(Arc::new(Self { source, files, folder }))
        }

        /// Os nomes do primeiro nível: um item para cada.
        fn top(&self) -> impl Iterator<Item = &VirtualFile> {
            self.files.iter().map(|(_, f)| f).filter(|f| !f.path.contains('/'))
        }

        /// Grava o item `name` (com o que há dentro, se é uma pasta) em `target`.
        fn write(&self, name: &str, target: &Path) -> std::io::Result<()> {
            for (index, file) in &self.files {
                let rest = match file.path.strip_prefix(name) {
                    Some("") => "",
                    Some(rest) if rest.starts_with('/') => &rest[1..],
                    _ => continue,
                };
                let to = if rest.is_empty() { target.to_path_buf() } else { target.join(rest) };
                match index {
                    Some(index) if !file.is_dir => {
                        let mut out = std::fs::File::create(&to)?;
                        std::io::copy(&mut self.source.open(*index, 0)?, &mut out)?;
                        if let Some(time) = file.modified {
                            let _ = out.set_modified(time);
                        }
                    }
                    _ => std::fs::create_dir_all(&to)?,
                }
            }
            Ok(())
        }
    }

    fn current(slot: &Mutex<Option<Arc<Offer>>>) -> Option<Arc<Offer>> {
        slot.lock().ok()?.clone()
    }

    pub(super) unsafe fn add_methods(class: &mut ClassBuilder) {
        // SAFETY: as assinaturas são as do `NSFilePromiseProviderDelegate` e do
        // `NSPasteboardItemDataProvider`.
        unsafe {
            class.add_method(sel!(filePromiseProvider:fileNameForType:), promise_name as extern "C" fn(_, _, _, _) -> _);
            class.add_method(sel!(filePromiseProvider:writePromiseToURL:completionHandler:), write_promise as extern "C" fn(_, _, _, _, _));
            class.add_method(sel!(operationQueueForFilePromiseProvider:), promise_queue as extern "C" fn(_, _, _) -> _);
            class.add_method(sel!(pasteboard:item:provideDataForType:), provide_data as extern "C" fn(_, _, _, _, _));
        }
    }

    /// O nome de cada promessa vai no `userInfo` dela.
    extern "C" fn promise_name(_: *mut AnyObject, _: Sel, provider: Object, _kind: Object) -> Object {
        // SAFETY: o `userInfo` é o `NSString` posto no `promises`.
        unsafe { msg_send![provider, userInfo] }
    }

    extern "C" fn write_promise(_: *mut AnyObject, _: Sel, provider: Object, url: Object, done: *mut Block<dyn Fn(Object)>) {
        // SAFETY: o sistema dá a promessa, o destino e o bloco, válidos durante a chamada.
        unsafe {
            let name = text(msg_send![provider, userInfo]);
            let path = text(msg_send![url, path]);
            let result = current(&DRAGGED).ok_or(std::io::ErrorKind::NotFound.into()).and_then(|o| o.write(&name, Path::new(&path)));
            let error: Object = match result {
                Ok(()) => NIL,
                Err(e) => {
                    aylis_core::stderr_line!("aylis: arquivos virtuais: {name}: {e}");
                    msg_send![class!(NSError), errorWithDomain: &*ns("aylis"), code: 1isize, userInfo: NIL]
                }
            };
            if let Some(done) = done.as_ref() {
                done.call((error,));
            }
        }
    }

    /// A gravação fora da thread da tela.
    extern "C" fn promise_queue(_: *mut AnyObject, _: Sel, _provider: Object) -> Object {
        static QUEUE: OnceLock<usize> = OnceLock::new();
        // SAFETY: a fila é criada uma vez e nunca solta.
        *QUEUE.get_or_init(|| unsafe {
            let queue: Object = msg_send![class!(NSOperationQueue), new];
            queue as usize
        }) as Object
    }

    /// O Finder pediu o endereço (colou): grava o item e responde.
    extern "C" fn provide_data(_: *mut AnyObject, _: Sel, _pasteboard: Object, item: Object, kind: Object) {
        // SAFETY: o item e o tipo vêm do sistema; o nome é o texto que o `copy` pôs no item.
        unsafe {
            let name = text(msg_send![item, stringForType: &*ns(NAME_TYPE)]);
            let Some(offer) = current(&COPIED) else { return };
            let Some(target) = offer.folder.as_ref().map(|f| f.join(&name)).filter(|_| !name.is_empty()) else { return };
            // Colar de novo usa o que já foi gravado.
            if !target.exists() {
                let written = std::fs::create_dir_all(target.parent().unwrap_or(&target)).and_then(|()| offer.write(&name, &target));
                if let Err(e) = written {
                    aylis_core::stderr_line!("aylis: arquivos virtuais: {name}: {e}");
                    let _ = if target.is_dir() { std::fs::remove_dir_all(&target) } else { std::fs::remove_file(&target) };
                    return;
                }
            }
            let url: Object = msg_send![file_url(&target), absoluteString];
            let _: bool = msg_send![item, setString: url, forType: kind];
        }
    }

    /// O tipo do item que leva o nome dele, para o `provide_data` saber qual é.
    const NAME_TYPE: &str = "dev.aylis.virtual-file-name";

    // SAFETY: quem chama está na thread principal, com o `workspace` vivo.
    pub(super) unsafe fn promises(source: Arc<dyn VirtualFileSource>, workspace: Object) -> Result<Vec<(Object, Object)>, String> {
        let offer = Offer::new(source, None)?;
        let mut out = Vec::new();
        for file in offer.top() {
            // SAFETY: objetos do sistema; a promessa é entregue ao item do arrasto, que a guarda.
            unsafe {
                let kind = if file.is_dir { "public.folder" } else { "public.data" };
                let provider: Object = msg_send![class!(NSFilePromiseProvider), alloc];
                let provider: Object = msg_send![provider, initWithFileType: &*ns(kind), delegate: helper()];
                let _: () = msg_send![provider, setUserInfo: &*ns(&file.path)];
                let provider: Object = msg_send![provider, autorelease];
                let extension = Path::new(&file.path).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
                let icon: Object = msg_send![workspace, iconForFileType: &*ns(if file.is_dir { "public.folder" } else { &extension })];
                out.push((provider, icon));
            }
        }
        if let Ok(mut slot) = DRAGGED.lock() {
            *slot = Some(offer);
        }
        Ok(out)
    }

    /// Põe os arquivos na área de transferência, com o conteúdo só na hora de colar.
    pub(crate) fn copy(source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let base = std::env::temp_dir().join(format!("aylis-files-{}", std::process::id()));
        let offer = Offer::new(source, Some(base.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string())))?;
        // SAFETY: objetos do sistema na thread principal; os itens são soltos depois de entregues.
        unsafe {
            let items: Object = msg_send![class!(NSMutableArray), array];
            for file in offer.top() {
                let item: Object = msg_send![class!(NSPasteboardItem), new];
                let _: bool = msg_send![item, setString: &*ns(&file.path), forType: &*ns(NAME_TYPE)];
                let kinds: Object = msg_send![class!(NSArray), arrayWithObject: &*ns("public.file-url")];
                let _: bool = msg_send![item, setDataProvider: helper(), forTypes: kinds];
                let _: () = msg_send![items, addObject: item];
                let _: () = msg_send![item, release];
            }
            // A oferta nova antes de escrever: o `clearContents` pode pedir o que faltava da antiga.
            let old = COPIED.lock().ok().and_then(|mut c| c.replace(offer));
            let board: Object = msg_send![class!(NSPasteboard), generalPasteboard];
            let _: isize = msg_send![board, clearContents];
            let written: bool = msg_send![board, writeObjects: items];
            // A pasta da cópia anterior é nossa, e ninguém mais cola dela.
            if let Some(folder) = old.and_then(|o| o.folder.clone()) {
                let _ = std::fs::remove_dir_all(folder);
            }
            if written { Ok(()) } else { Err(aylis_core::virtual_files::unsupported()) }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use aylis_core::virtual_files::DiskFiles;

        #[test]
        fn a_folder_is_written_with_what_is_inside() {
            let base = std::env::temp_dir().join(format!("aylis-virtual-mac-{}", std::process::id()));
            std::fs::create_dir_all(&base).unwrap();
            std::fs::write(base.join("de.txt"), b"oi!").unwrap();
            let mut disk = DiskFiles::new();
            disk.push("pasta/sub/a.txt", base.join("de.txt")).unwrap();
            disk.push("pasta2/b.txt", base.join("de.txt")).unwrap();
            let offer = Offer::new(Arc::new(disk), None).unwrap();
            assert_eq!(offer.top().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["pasta", "pasta2"]);
            offer.write("pasta", &base.join("destino")).unwrap();
            let read = std::fs::read(base.join("destino/sub/a.txt"));
            let other = base.join("destino/b.txt").exists();
            std::fs::remove_dir_all(&base).unwrap();
            assert_eq!(read.unwrap(), b"oi!");
            assert!(!other, "a pasta2 é outro item");
        }
    }
}

