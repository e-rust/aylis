//! A queda nativa no relatório de travamento: um processo filho deste teste lê um endereço que não
//! existe (ou estoura a pilha), e o relatório dele é lido depois.

#![cfg(any(windows, all(target_os = "linux", not(target_os = "android")), target_os = "macos"))]

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_core::crash;

const DIR: &str = "AYLIS_NATIVE_CRASH_DIR";
const KIND: &str = "AYLIS_NATIVE_CRASH_KIND";

/// O filho: só cai quando o pai pede.
#[test]
fn child() {
    let Some(dir) = std::env::var_os(DIR) else { return };
    crash::install(dir.into(), "1.2.3");
    aylis_platform_winit::install_native_crash_report();
    match std::env::var(KIND).as_deref() {
        Ok("stack") => {
            #[allow(unconditional_recursion)]
            fn deeper(n: u64) -> u64 {
                let big = std::hint::black_box([n; 512]);
                deeper(n + 1) + big[(n % 512) as usize]
            }
            println!("{}", deeper(0));
        }
        kind => {
            crash::set_minidump(kind == Ok("dump"));
            let nowhere = std::hint::black_box(0x10usize) as *const u32;
            // SAFETY: não vale de propósito: é a queda que o teste quer ver.
            println!("{}", unsafe { std::ptr::read_volatile(nowhere) });
        }
    }
}

fn crash_child(kind: &str) -> (crash::CrashReport, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("native-crash-{kind}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(std::env::current_exe().unwrap()).args(["--exact", "child", "--nocapture"]).env(DIR, &dir).env(KIND, kind).output().unwrap();
    assert!(!out.status.success(), "a queda segue o caminho dela");
    let mut reports = crash::pending(&dir);
    assert_eq!(reports.len(), 1, "{kind}: {}", String::from_utf8_lossy(&out.stderr));
    (reports.remove(0), dir)
}

#[test]
fn a_bad_read_leaves_the_error_the_module_and_the_position() {
    let (report, dir) = crash_child("read");
    println!("{report:#?}");
    std::fs::remove_dir_all(&dir).unwrap();
    let program = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().into_owned();
    assert_eq!(report.version, "1.2.3");
    assert!(report.message.contains(if cfg!(windows) { "C0000005" } else { "SIGSEGV" }), "{}", report.message);
    assert!(report.location.contains(&program) && report.location.contains('+'), "{}", report.location);
    assert_eq!(report.minidump, "", "só quando o app pede");
}

#[cfg(windows)]
#[test]
fn the_minidump_comes_only_when_asked() {
    let (report, dir) = crash_child("dump");
    let dump = std::fs::read(&report.minidump);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(dump.unwrap().starts_with(b"MDMP"));
}

#[test]
fn a_stack_overflow_is_reported_too() {
    let (report, dir) = crash_child("stack");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!report.message.is_empty() && report.version == "1.2.3", "{report:?}");
}
