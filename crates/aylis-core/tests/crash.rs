//! O relatório de travamento: gravado no disco quando o pânico sai do laço e entregue ao
//! `on_crash_report` no início seguinte (pedido de um app).

use aylis_core::crash::{self, CrashReport};

#[test]
fn the_report_goes_to_disk_and_keeps_the_newest() {
    let dir = std::env::temp_dir().join(format!("aylis-crash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for i in 0..12 {
        let report = CrashReport { time: format!("2026-12-20T10:00:{i:02}"), message: format!("quebrou {i}"), ..Default::default() };
        crash::write_in(&dir, &report).unwrap();
    }
    let pending = crash::pending(&dir);
    assert_eq!(pending.len(), 10, "só os 10 mais novos");
    assert_eq!(pending[0].message, "quebrou 2");
    assert_eq!(pending[9].message, "quebrou 11");
    assert!(pending[9].file.ends_with(".json"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_report_round_trips_in_json() {
    let report = CrashReport {
        file: String::new(),
        time: "2026-12-20T10:00:00".into(),
        version: "1.2.3".into(),
        system: "linux x86_64".into(),
        thread: "main".into(),
        message: "índice \"fora\"".into(),
        location: "src/main.rs:1:2".into(),
        backtrace: "0: main\n1: start".into(),
        minidump: "queda.dmp".into(),
    };
    assert_eq!(CrashReport::from_json(&report.to_json()), Some(report));
}

/// O pânico que sai do `guard` grava o relatório, com a mensagem, o lugar e a pilha.
#[test]
fn the_panic_out_of_the_loop_is_written() {
    let dir = std::env::temp_dir().join(format!("aylis-crash-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crash::install(dir.clone(), "9.9.9");
    let result = std::thread::Builder::new()
        .name("laço".into())
        .spawn(|| crash::guard(|| panic!("o laço quebrou")))
        .unwrap()
        .join();
    assert!(result.is_err(), "o pânico segue");
    let pending = crash::pending(&dir);
    assert_eq!(pending.len(), 1);
    let report = &pending[0];
    assert_eq!(report.message, "o laço quebrou");
    assert_eq!(report.version, "9.9.9");
    assert_eq!(report.thread, "laço");
    assert!(report.location.contains("crash.rs"), "{}", report.location);
    assert!(!report.backtrace.is_empty());
    // O pânico pego (o de um handler) não grava.
    let _ = std::panic::catch_unwind(|| panic!("pego"));
    assert_eq!(crash::pending(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
