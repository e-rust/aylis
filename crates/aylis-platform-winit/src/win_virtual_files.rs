//! Os arquivos virtuais no Windows: um `IDataObject` com o `CFSTR_FILEDESCRIPTORW` (a lista) e um
//! `IStream` por arquivo no `CFSTR_FILECONTENTS`, que lê da origem à medida que o destino grava. O
//! Explorer copia numa thread dele, com a janela de progresso do Windows.

use std::io::Read;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aylis_core::virtual_files::{VirtualFile, VirtualFileSource, checked_files};
use windows::Win32::Foundation::{DATA_S_SAMEFORMATETC, DV_E_FORMATETC, E_FAIL, E_NOTIMPL, HGLOBAL, OLE_E_ADVISENOTSUPPORTED, S_FALSE, S_OK, STG_E_ACCESSDENIED};
use windows::Win32::System::Com::{
    DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IBindCtx, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, ISequentialStream_Impl, IStream, IStream_Impl, LOCKTYPE, STATFLAG,
    STATSTG, STGC, STGMEDIUM, STGMEDIUM_0, STGTY_STREAM, STREAM_SEEK, STREAM_SEEK_CUR, STREAM_SEEK_END, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{OleSetClipboard, ReleaseStgMedium};
use windows::Win32::UI::Shell::{CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, IDataObjectAsyncCapability, IDataObjectAsyncCapability_Impl, SHCreateStdEnumFmtEtc};
use windows::core::{BOOL, HRESULT, PCWSTR, Ref};

/// O que vem preenchido no `FILEDESCRIPTORW.dwFlags`.
const FD_ATTRIBUTES: u32 = 0x04;
const FD_WRITESTIME: u32 = 0x20;
const FD_FILESIZE: u32 = 0x40;
const FD_PROGRESSUI: u32 = 0x4000;
const FD_UNICODE: u32 = 0x8000_0000;

/// O `FILEDESCRIPTORW`: `dwFlags`, `CLSID`, `SIZEL`, `POINTL`, os atributos (36), três `FILETIME`
/// (a gravação em 56), o tamanho (64) e o nome de 260 letras (72).
const DESCRIPTOR: usize = 592;
const NAME: usize = 72;
const NAME_CHARS: usize = 260;

/// A data como o `FILETIME`: centenas de nanossegundos desde 1601.
fn filetime(time: std::time::SystemTime) -> Option<u64> {
    let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(since.as_secs().checked_add(11_644_473_600)?.checked_mul(10_000_000)? + u64::from(since.subsec_nanos()) / 100)
}

/// Os bytes do `FILEGROUPDESCRIPTORW`: a quantidade e um `FILEDESCRIPTORW` por item. O erro, com um
/// caminho que não cabe.
fn group_descriptor(files: &[(Option<usize>, VirtualFile)]) -> Result<Vec<u8>, String> {
    let mut out = (files.len() as u32).to_le_bytes().to_vec();
    for (_, file) in files {
        let name: Vec<u16> = file.path.replace('/', "\\").encode_utf16().collect();
        if name.len() >= NAME_CHARS {
            return Err(format!("o caminho passa de {} letras: {}", NAME_CHARS - 1, file.path));
        }
        let start = out.len();
        out.resize(start + DESCRIPTOR, 0);
        let record = &mut out[start..];
        let mut flags = FD_UNICODE | FD_ATTRIBUTES | FD_PROGRESSUI;
        // `FILE_ATTRIBUTE_DIRECTORY` e `FILE_ATTRIBUTE_NORMAL`.
        let attributes: u32 = if file.is_dir { 0x10 } else { 0x80 };
        if !file.is_dir {
            flags |= FD_FILESIZE;
        }
        if let Some(time) = file.modified.and_then(filetime) {
            flags |= FD_WRITESTIME;
            record[56..64].copy_from_slice(&time.to_le_bytes());
        }
        record[0..4].copy_from_slice(&flags.to_le_bytes());
        record[36..40].copy_from_slice(&attributes.to_le_bytes());
        record[64..68].copy_from_slice(&((file.size >> 32) as u32).to_le_bytes());
        record[68..72].copy_from_slice(&(file.size as u32).to_le_bytes());
        for (at, unit) in record[NAME..].chunks_exact_mut(2).zip(name) {
            at.copy_from_slice(&unit.to_le_bytes());
        }
    }
    Ok(out)
}

fn failed(what: &str, error: impl std::fmt::Display) -> windows::core::Error {
    aylis_core::stderr_line!("aylis: arquivos virtuais: {what}: {error}");
    E_FAIL.into()
}

/// Os bytes numa memória global, que quem pediu solta.
fn global(bytes: &[u8]) -> windows::core::Result<STGMEDIUM> {
    // SAFETY: a memória é alocada com o tamanho dos bytes, travada só para a cópia e conferida.
    let memory: HGLOBAL = unsafe {
        let h = GlobalAlloc(GHND, bytes.len().max(1))?;
        let at = GlobalLock(h).cast::<u8>();
        if at.is_null() {
            return Err(E_FAIL.into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
        let _ = GlobalUnlock(h);
        h
    };
    Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: memory }, pUnkForRelease: ManuallyDrop::new(None) })
}

#[windows_core::implement(IDataObject, IDataObjectAsyncCapability)]
struct DataObject {
    source: Arc<dyn VirtualFileSource>,
    /// A lista, buscada quando o destino pede.
    files: Mutex<Option<Vec<(Option<usize>, VirtualFile)>>>,
    descriptor: u16,
    contents: u16,
    /// Os outros formatos da mesma cópia (o texto, o HTML).
    items: Vec<(u16, Vec<u8>)>,
    /// O que o destino grava de volta (o `Performed DropEffect`...).
    extra: Mutex<Vec<(u16, Vec<u8>)>>,
    asynchronous: AtomicBool,
    running: AtomicBool,
}

fn format(name: PCWSTR) -> u16 {
    // SAFETY: o nome é uma constante do sistema.
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

/// O objeto pronto. `asynchronous` falso: o destino copia na thread que chamou (os testes).
fn object(source: Arc<dyn VirtualFileSource>, items: Vec<(u16, Vec<u8>)>, asynchronous: bool) -> IDataObject {
    DataObject {
        source,
        files: Mutex::new(None),
        descriptor: format(CFSTR_FILEDESCRIPTORW),
        contents: format(CFSTR_FILECONTENTS),
        items,
        extra: Mutex::default(),
        asynchronous: asynchronous.into(),
        running: false.into(),
    }
    .into()
}

pub(crate) fn data_object(source: Arc<dyn VirtualFileSource>) -> IDataObject {
    object(source, Vec::new(), true)
}

/// Os arquivos com outros formatos ao lado, na mesma cópia.
pub(crate) fn data_object_with(source: Arc<dyn VirtualFileSource>, items: Vec<(u16, Vec<u8>)>) -> IDataObject {
    object(source, items, true)
}

/// Põe os arquivos na área de transferência (na thread da tela, com o OLE iniciado).
pub(crate) fn copy(source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
    set_clipboard(&data_object(source))
}

/// Põe o objeto na área de transferência, com o OLE iniciado nesta thread.
pub(crate) fn set_clipboard(object: &IDataObject) -> Result<(), String> {
    let mut last = String::new();
    // Outro programa pode estar com ela aberta por um instante.
    for _ in 0..10 {
        // SAFETY: o objeto é contado, e a área de transferência guarda a referência dela.
        match unsafe { OleSetClipboard(object) } {
            Ok(()) => return Ok(()),
            Err(e) => last = e.message(),
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Err(last)
}

impl DataObject {
    fn files(&self) -> windows::core::Result<Vec<(Option<usize>, VirtualFile)>> {
        let mut files = self.files.lock().map_err(|_| windows::core::Error::from(E_FAIL))?;
        if files.is_none() {
            *files = Some(checked_files(&*self.source).map_err(|e| failed("a lista", e))?);
        }
        Ok(files.clone().unwrap_or_default())
    }

    fn formats(&self) -> Vec<FORMATETC> {
        let one = |format, tymed: i32| FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: tymed as u32 };
        let files = [one(self.descriptor, TYMED_HGLOBAL.0), one(self.contents, TYMED_ISTREAM.0)];
        files.into_iter().chain(self.items.iter().map(|(format, _)| one(*format, TYMED_HGLOBAL.0))).collect()
    }

    fn extra(&self, format: u16) -> Option<Vec<u8>> {
        let find = |list: &[(u16, Vec<u8>)]| list.iter().find(|(f, _)| *f == format).map(|(_, bytes)| bytes.clone());
        find(&self.extra.lock().ok()?).or_else(|| find(&self.items))
    }
}

// Os ponteiros vêm do COM (o contrato da interface) e são conferidos antes do uso.
impl IDataObject_Impl for DataObject_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        // SAFETY: veja acima.
        let wanted = unsafe { wanted.as_ref() }.ok_or(DV_E_FORMATETC)?;
        let accepts = |tymed: i32| wanted.tymed & tymed as u32 != 0;
        if wanted.cfFormat == self.descriptor && accepts(TYMED_HGLOBAL.0) {
            return global(&group_descriptor(&self.files()?).map_err(|e| failed("a lista", e))?);
        }
        if wanted.cfFormat == self.contents && accepts(TYMED_ISTREAM.0) {
            let files = self.files()?;
            let (index, file) = usize::try_from(wanted.lindex).ok().and_then(|i| files.get(i)).ok_or(DV_E_FORMATETC)?;
            let index = index.filter(|_| !file.is_dir).ok_or(DV_E_FORMATETC)?;
            let stream: IStream = Stream { source: self.source.clone(), index, size: file.size, name: file.path.clone(), state: Mutex::default() }.into();
            return Ok(STGMEDIUM { tymed: TYMED_ISTREAM.0 as u32, u: STGMEDIUM_0 { pstm: ManuallyDrop::new(Some(stream)) }, pUnkForRelease: ManuallyDrop::new(None) });
        }
        match self.extra(wanted.cfFormat).filter(|_| accepts(TYMED_HGLOBAL.0)) {
            Some(bytes) => global(&bytes),
            None => Err(DV_E_FORMATETC.into()),
        }
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, wanted: *const FORMATETC) -> HRESULT {
        // SAFETY: veja acima.
        let Some(wanted) = (unsafe { wanted.as_ref() }) else { return DV_E_FORMATETC };
        let known = self.formats().iter().any(|f| f.cfFormat == wanted.cfFormat && f.tymed & wanted.tymed != 0) || self.extra(wanted.cfFormat).is_some();
        if known { S_OK } else { DV_E_FORMATETC }
    }

    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        // SAFETY: veja acima.
        if let Some(out) = unsafe { out.as_mut() } {
            out.ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }

    fn SetData(&self, format: *const FORMATETC, medium: *const STGMEDIUM, release: BOOL) -> windows::core::Result<()> {
        // SAFETY: veja acima; a memória é travada só para a cópia, com o tamanho que o sistema diz.
        unsafe {
            if let (Some(format), Some(medium)) = (format.as_ref(), medium.as_ref())
                && medium.tymed == TYMED_HGLOBAL.0 as u32
            {
                let h = medium.u.hGlobal;
                let at = GlobalLock(h) as *const u8;
                if !at.is_null() {
                    let bytes = std::slice::from_raw_parts(at, GlobalSize(h)).to_vec();
                    let _ = GlobalUnlock(h);
                    if let Ok(mut extra) = self.extra.lock() {
                        extra.retain(|(f, _)| *f != format.cfFormat);
                        extra.push((format.cfFormat, bytes));
                    }
                }
            }
            if release.as_bool() {
                ReleaseStgMedium(medium as *mut STGMEDIUM);
            }
        }
        Ok(())
    }

    fn EnumFormatEtc(&self, direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if direction as i32 != DATADIR_GET.0 {
            return Err(E_NOTIMPL.into());
        }
        // SAFETY: o enumerador do sistema copia a lista.
        unsafe { SHCreateStdEnumFmtEtc(&self.formats()) }
    }

    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// O modo assíncrono: o Explorer copia numa thread dele e não trava a janela.
impl IDataObjectAsyncCapability_Impl for DataObject_Impl {
    fn SetAsyncMode(&self, on: BOOL) -> windows::core::Result<()> {
        self.asynchronous.store(on.as_bool(), Ordering::Relaxed);
        Ok(())
    }

    fn GetAsyncMode(&self) -> windows::core::Result<BOOL> {
        Ok(self.asynchronous.load(Ordering::Relaxed).into())
    }

    fn StartOperation(&self, _: Ref<'_, IBindCtx>) -> windows::core::Result<()> {
        self.running.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn InOperation(&self) -> windows::core::Result<BOOL> {
        Ok(self.running.load(Ordering::Relaxed).into())
    }

    fn EndOperation(&self, _: HRESULT, _: Ref<'_, IBindCtx>, _: u32) -> windows::core::Result<()> {
        self.running.store(false, Ordering::Relaxed);
        Ok(())
    }
}

#[windows_core::implement(IStream)]
struct Stream {
    source: Arc<dyn VirtualFileSource>,
    index: usize,
    size: u64,
    name: String,
    state: Mutex<StreamState>,
}

#[derive(Default)]
struct StreamState {
    at: u64,
    /// Aberto em `at`; ir para outro lugar o fecha.
    reader: Option<Box<dyn Read + Send>>,
}

impl ISequentialStream_Impl for Stream_Impl {
    fn Read(&self, out: *mut core::ffi::c_void, size: u32, read: *mut u32) -> HRESULT {
        let Ok(mut state) = self.state.lock() else { return E_FAIL };
        // SAFETY: quem chama dá um destino do tamanho dito (o contrato do `IStream`).
        let out = unsafe { std::slice::from_raw_parts_mut(out.cast::<u8>(), size as usize) };
        let mut got = 0;
        while got < out.len() {
            if state.reader.is_none() {
                match self.source.open(self.index, state.at) {
                    Ok(reader) => state.reader = Some(reader),
                    Err(e) => return failed(&self.name, e).code(),
                }
            }
            match state.reader.as_mut().map(|r| r.read(&mut out[got..])) {
                Some(Ok(0)) | None => break,
                Some(Ok(n)) => {
                    got += n;
                    state.at += n as u64;
                }
                Some(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Some(Err(e)) => {
                    state.reader = None;
                    return failed(&self.name, e).code();
                }
            }
        }
        // SAFETY: o ponteiro é conferido.
        if let Some(read) = unsafe { read.as_mut() } {
            *read = got as u32;
        }
        if got == out.len() { S_OK } else { S_FALSE }
    }

    fn Write(&self, _: *const core::ffi::c_void, _: u32, _: *mut u32) -> HRESULT {
        STG_E_ACCESSDENIED
    }
}

/// Aonde um `Seek` leva, sem sair do arquivo.
fn seek_target(at: u64, size: u64, origin: STREAM_SEEK, delta: i64) -> u64 {
    let base = match origin {
        STREAM_SEEK_CUR => at,
        STREAM_SEEK_END => size,
        _ => 0,
    };
    (i128::from(base) + i128::from(delta)).clamp(0, i128::from(size)) as u64
}

impl IStream_Impl for Stream_Impl {
    fn Seek(&self, delta: i64, origin: STREAM_SEEK, now: *mut u64) -> windows::core::Result<()> {
        let mut state = self.state.lock().map_err(|_| windows::core::Error::from(E_FAIL))?;
        let target = seek_target(state.at, self.size, origin, delta);
        if target != state.at {
            state.reader = None;
            state.at = target;
        }
        // SAFETY: o ponteiro é conferido.
        if let Some(now) = unsafe { now.as_mut() } {
            *now = state.at;
        }
        Ok(())
    }

    fn SetSize(&self, _: u64) -> windows::core::Result<()> {
        Err(STG_E_ACCESSDENIED.into())
    }

    fn CopyTo(&self, _: Ref<'_, IStream>, _: u64, _: *mut u64, _: *mut u64) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Commit(&self, _: &STGC) -> windows::core::Result<()> {
        Ok(())
    }

    fn Revert(&self) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Stat(&self, out: *mut STATSTG, _: &STATFLAG) -> windows::core::Result<()> {
        // SAFETY: o ponteiro é conferido.
        let out = unsafe { out.as_mut() }.ok_or(E_FAIL)?;
        *out = STATSTG { r#type: STGTY_STREAM.0 as u32, cbSize: self.size, ..Default::default() };
        Ok(())
    }

    fn Clone(&self) -> windows::core::Result<IStream> {
        Err(E_NOTIMPL.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory(Vec<(VirtualFile, Vec<u8>)>);

    impl VirtualFileSource for Memory {
        fn files(&self) -> std::io::Result<Vec<VirtualFile>> {
            Ok(self.0.iter().map(|(f, _)| f.clone()).collect())
        }
        fn open(&self, index: usize, offset: u64) -> std::io::Result<Box<dyn Read + Send>> {
            Ok(Box::new(std::io::Cursor::new(self.0[index].1[offset as usize..].to_vec())))
        }
    }

    fn memory() -> Arc<Memory> {
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
        Arc::new(Memory(vec![(VirtualFile::file("pasta/sub/grande.bin", big.len() as u64), big), (VirtualFile::file("pasta/oi.txt", 3), b"oi!".to_vec())]))
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn the_descriptor_is_where_windows_reads_it() {
        let file = VirtualFile { modified: Some(std::time::UNIX_EPOCH), ..VirtualFile::file("f/a.txt", 0x1_0000_0002) };
        let bytes = group_descriptor(&[(None, VirtualFile::dir("f")), (Some(0), file)]).unwrap();
        assert_eq!((u32_at(&bytes, 0), bytes.len()), (2, 4 + 2 * DESCRIPTOR));
        let (dir, file) = bytes[4..].split_at(DESCRIPTOR);
        assert_eq!((u32_at(dir, 0) & FD_FILESIZE, u32_at(dir, 36)), (0, 0x10));
        assert_eq!((u32_at(file, 64), u32_at(file, 68)), (1, 2));
        assert_eq!(u64::from_le_bytes(file[56..64].try_into().unwrap()), 116_444_736_000_000_000);
        let name: Vec<u16> = file[NAME..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        assert_eq!(String::from_utf16(&name).unwrap(), "f\\a.txt");
        assert!(group_descriptor(&[(Some(0), VirtualFile::file("x".repeat(260), 1))]).is_err());
    }

    #[test]
    fn seeks_stay_inside_the_file() {
        use windows::Win32::System::Com::STREAM_SEEK_SET;
        assert_eq!(seek_target(10, 100, STREAM_SEEK_SET, 40), 40);
        assert_eq!(seek_target(10, 100, STREAM_SEEK_CUR, -50), 0);
        assert_eq!(seek_target(10, 100, STREAM_SEEK_END, -1), 99);
        assert_eq!(seek_target(10, 100, STREAM_SEEK_SET, 500), 100);
    }

    /// Cola numa pasta temporária como o Explorer: entrega o objeto ao alvo de soltura dela. Não
    /// mexe na área de transferência.
    #[test]
    fn a_folder_receives_the_files_like_in_explorer() {
        use windows::Win32::Foundation::POINTL;
        use windows::Win32::System::Ole::{DROPEFFECT_COPY, IDropTarget, OleInitialize};
        use windows::Win32::System::SystemServices::MK_LBUTTON;
        use windows::Win32::UI::Shell::{BHID_SFUIObject, IShellItem, SHCreateItemFromParsingName};
        use windows::core::HSTRING;
        let source = memory();
        let dest = std::env::temp_dir().join(format!("aylis-virtual-paste-{}", std::process::id()));
        std::fs::create_dir_all(&dest).unwrap();
        // SAFETY: as chamadas do Shell, na thread do teste com o OLE iniciado; os destinos são nossos.
        unsafe {
            let _ = OleInitialize(None);
            let object = object(source.clone(), Vec::new(), false);
            let folder: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(dest.as_os_str()), None).unwrap();
            let target: IDropTarget = folder.BindToHandler(None, &BHID_SFUIObject).unwrap();
            let mut effect = DROPEFFECT_COPY;
            target.DragEnter(&object, MK_LBUTTON, POINTL::default(), &mut effect).unwrap();
            assert_eq!(effect & DROPEFFECT_COPY, DROPEFFECT_COPY, "a pasta não aceitou");
            let mut effect = DROPEFFECT_COPY;
            target.Drop(&object, MK_LBUTTON, POINTL::default(), &mut effect).unwrap();
        }
        let read = |name: &str| std::fs::read(dest.join(name));
        let (small, big) = (read("pasta/oi.txt"), read("pasta/sub/grande.bin"));
        let _ = std::fs::remove_dir_all(&dest);
        assert_eq!(small.unwrap(), b"oi!");
        assert_eq!(big.unwrap(), source.0[0].1);
    }
}
