//! O programa auxiliar: as linhas e o código chegam à tela, e parar leva os filhos dele junto.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls_system::{ApplicationEvents, HelperProcess, KeepAwake, processes, spawn_helper};
use aylis_core::{EventArgs, PropValue, Ui};

/// Roda a tela até `done` dizer que chegou, com prazo.
fn until(ui: &mut Ui, mut done: impl FnMut(&mut Ui) -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !done(ui) {
        assert!(Instant::now() < limit, "não chegou no prazo");
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Um programa que escreve `linha` e acaba com o código 3.
fn talker() -> (&'static str, Vec<&'static str>) {
    if cfg!(windows) { ("powershell", vec!["-NoProfile", "-Command", "Write-Output 'uma linha'; [Console]::Error.WriteLine('um erro'); exit 3"]) } else { ("sh", vec!["-c", "echo 'uma linha'; echo 'um erro' >&2; exit 3"]) }
}

#[test]
fn the_lines_and_the_exit_code_arrive() {
    let mut ui = Ui::new();
    let helper = ui.add_root(HelperProcess::default());
    let (program, arguments) = talker();
    ui.set_prop(helper, "program", program).unwrap();
    ui.set_prop(helper, "arguments", aylis_core::texts(arguments)).unwrap();
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    for event in ["on_output", "on_error_output", "on_exit"] {
        let seen = seen.clone();
        ui.on(helper, event, move |_, _, args| {
            let text = match args {
                EventArgs::Text(t) => t.clone(),
                EventArgs::Value(PropValue::Int(code)) => code.to_string(),
                other => format!("{other:?}"),
            };
            seen.borrow_mut().push(format!("{event}={text}"));
        });
    }
    ui.invoke(helper, "start", &[]).unwrap();
    assert!(ui.invoke(helper, "start", &[]).is_err(), "já está rodando");
    assert!(ui.get::<HelperProcess>(helper).unwrap().pid() > 0);
    until(&mut ui, |_| seen.borrow().iter().any(|s| s.starts_with("on_exit")));
    let mut all = seen.borrow().clone();
    assert_eq!(all.pop().as_deref(), Some("on_exit=3"), "o fim é o último");
    all.sort();
    assert_eq!(all, ["on_error_output=um erro", "on_output=uma linha"]);
    assert!(!ui.get::<HelperProcess>(helper).unwrap().running());
    assert!(ui.invoke(helper, "start", &[]).is_ok(), "abre de novo");
}

/// Parar encerra também o que o programa abriu (o filho do filho).
#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn dropping_it_ends_the_grandchildren() {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("powershell");
        c.args(["-NoProfile", "-Command", "Start-Process -NoNewWindow ping -ArgumentList '-n','60','127.0.0.1'; Start-Sleep 60"]);
        c
    } else {
        let mut c = std::process::Command::new("sh");
        c.args(["-c", "sleep 60 & sleep 60"]);
        c
    };
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let helper = spawn_helper(command).unwrap();
    let root = helper.pid();
    let limit = Instant::now() + Duration::from_secs(20);
    let family = loop {
        let all = processes();
        let mut family = vec![root];
        // Os pais vêm antes ou depois na lista: repete até não crescer.
        while let Some(p) = all.iter().find(|p| family.contains(&p.parent) && !family.contains(&p.pid)) {
            family.push(p.pid);
        }
        if family.len() > 1 && all.iter().any(|p| family.contains(&p.pid) && p.pid != root && (p.name.to_lowercase().starts_with("ping") || p.name.starts_with("sleep"))) {
            break family;
        }
        assert!(Instant::now() < limit, "o filho não abriu");
        std::thread::sleep(Duration::from_millis(50));
    };
    drop(helper);
    let limit = Instant::now() + Duration::from_secs(5);
    while processes().iter().any(|p| family.contains(&p.pid)) {
        assert!(Instant::now() < limit, "sobrou processo");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// O pedido entra e sai; a propriedade não prende a tela.
#[test]
#[cfg(windows)]
fn the_computer_stays_awake_without_a_window() {
    let guard = aylis_controls_system::keep_awake(KeepAwake::Display, "teste").unwrap();
    assert!(guard.is_some());
    assert!(aylis_controls_system::keep_awake(KeepAwake::Off, "").unwrap().is_none());
    let mut ui = Ui::new();
    let app = ui.add_root(ApplicationEvents::default());
    ui.set_prop(app, "keep_awake", "system").unwrap();
    ui.set_prop(app, "keep_awake", "off").unwrap();
}

/// A CPU da máquina aparece quando uma thread trabalha, e a da placa responde sem prender.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn the_machine_usage_is_read() {
    let _ = aylis_controls_system::resource_usage();
    let limit = Instant::now() + Duration::from_millis(300);
    let mut n = 0u64;
    while Instant::now() < limit {
        n = std::hint::black_box(n.wrapping_mul(31).wrapping_add(1));
    }
    let usage = aylis_controls_system::resource_usage();
    assert!(usage.system_cpu > 0.0 && usage.system_cpu <= 100.0, "{usage:?}");
    assert!(usage.system_cpu + 2.0 >= usage.process_cpu, "a máquina inclui o processo: {usage:?}");
    let start = Instant::now();
    let gpu = aylis_controls_system::gpu_usage();
    assert!(start.elapsed() < Duration::from_millis(200) && (-1.0..=100.0).contains(&gpu), "{gpu}");
}
