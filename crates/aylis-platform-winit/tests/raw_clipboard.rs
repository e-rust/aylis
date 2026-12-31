//! A área de transferência inteira (`raw_clipboard`), numa estação de janelas só deste processo: ela
//! tem a sua própria, e a do usuário não é tocada. Um teste só: a estação vale para o processo todo.
#![cfg(all(windows, feature = "virtual-files"))]

use std::io::{Cursor, Read};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use aylis_core::virtual_files::{VirtualFile, VirtualFileSource};
use aylis_platform_winit::raw_clipboard::{ClipboardFormat, ClipboardItem, ClipboardSession, ClipboardSnapshot, clipboard_sequence};
use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, SetProcessWindowStation, SetThreadDesktop};
use windows::core::w;

const UNICODE_TEXT: ClipboardFormat = ClipboardFormat::Standard(13);

struct One;

impl VirtualFileSource for One {
    fn files(&self) -> std::io::Result<Vec<VirtualFile>> {
        Ok(vec![VirtualFile::file("a.txt", 3)])
    }
    fn open(&self, _: usize, _: u64) -> std::io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(Cursor::new(b"abc")))
    }
}

/// Uma estação e uma área de trabalho só do teste. `false`: o Windows não deixou.
fn own_station() -> bool {
    const ALL: u32 = 0x1000_0000;
    // SAFETY: a estação e a área nascem aqui e valem até o fim do processo.
    unsafe {
        let Ok(station) = CreateWindowStationW(None, 0, ALL, None) else { return false };
        SetProcessWindowStation(station).unwrap();
        let desktop = CreateDesktopW(w!("aylis-test"), None, None, DESKTOP_CONTROL_FLAGS(0), ALL, None).unwrap();
        SetThreadDesktop(desktop).unwrap();
    }
    true
}

fn item(format: ClipboardFormat, data: &[u8]) -> ClipboardItem {
    ClipboardItem { format, data: data.to_vec() }
}

fn text(text: &str) -> ClipboardItem {
    item(UNICODE_TEXT, &text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>())
}

#[test]
fn every_format_goes_and_comes_and_only_the_others_are_told() {
    if !own_station() {
        eprintln!("pulado: o Windows não deixou criar a estação de janelas do teste");
        return;
    }
    let (tx, told) = channel();
    let first = ClipboardSession::open(move |sequence| tx.send(sequence).unwrap()).unwrap();
    let second = ClipboardSession::open(|_| {}).unwrap();
    let own = ClipboardFormat::Named("Aylis Teste".into());
    let items = vec![text("olá"), item(ClipboardFormat::Named("HTML Format".into()), b"<b>oi</b>"), item(own.clone(), &[0, 1, 2, 255])];

    // O próprio eco não volta.
    let sequence = first.set(items.clone()).unwrap();
    assert_eq!(clipboard_sequence(), Some(sequence));
    assert!(told.recv_timeout(Duration::from_millis(600)).is_err());
    let read = ClipboardSnapshot::read(1 << 20).unwrap();
    for item in &items {
        // A memória do Windows arredonda o tamanho para cima.
        assert!(read.items.iter().any(|i| i.format == item.format && i.data.starts_with(&item.data)), "{:?} em {read:?}", item.format);
    }
    assert_eq!(read.sequence, sequence);
    assert!(ClipboardSnapshot::read(4).unwrap().skipped.contains(&UNICODE_TEXT));

    // A cópia de outro é avisada, uma vez por rajada.
    second.set(vec![text("a")]).unwrap();
    let last = second.set(vec![text("b")]).unwrap();
    assert_eq!(told.recv_timeout(Duration::from_secs(5)).unwrap(), last);
    assert!(told.recv_timeout(Duration::from_millis(400)).is_err());

    // Com arquivos virtuais, os outros formatos vão ao lado; e tudo sai com a sessão.
    second.set_with_files(vec![text("com arquivo")], Arc::new(One)).unwrap();
    let read = ClipboardSnapshot::read(1 << 20).unwrap();
    assert!(read.items.iter().any(|i| *i == text("com arquivo") || i.data.starts_with(&text("com arquivo").data)), "{read:?}");
    drop(second);
    assert!(ClipboardSnapshot::read(1 << 20).unwrap().items.is_empty());
}
