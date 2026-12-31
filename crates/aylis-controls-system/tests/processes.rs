//! A lista de processos e o `ProcessWatcher` (pedido de um app de gravação: gravar quando um
//! programa abre). O vigia vê o programa que o teste abre e fecha, e só ele (o filtro de nomes).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls_system::{ProcessInfo, ProcessWatcher, processes};
use aylis_core::{EventValue, Ui};

/// O próprio processo está na lista, com o pai, o nome e o caminho.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_list_has_this_process() {
    let me = std::process::id();
    let list = processes();
    let mine = list.iter().find(|p| p.pid == me).expect("este processo na lista");
    assert!(mine.parent != 0, "{mine:?}");
    let exe = std::env::current_exe().unwrap();
    assert_eq!(mine.name, exe.file_name().unwrap().to_string_lossy(), "{mine:?}");
    assert!(!mine.path.is_empty(), "{mine:?}");
    assert!(list.len() > 5, "{} processos", list.len());
}

/// Um programa curto, que o teste espera abrir e fechar.
fn short_program() -> (std::process::Command, &'static str) {
    if cfg!(windows) {
        let mut c = std::process::Command::new("ping");
        c.args(["-n", "2", "127.0.0.1"]);
        (c, "PING.EXE")
    } else {
        let mut c = std::process::Command::new("sleep");
        c.arg("1");
        (c, "sleep")
    }
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_watcher_sees_a_program_open_and_close() {
    let mut ui = Ui::new();
    let id = ui.add_root(ProcessWatcher::default());
    let got: Rc<RefCell<Vec<(String, ProcessInfo)>>> = Rc::default();
    for event in ["on_start", "on_exit"] {
        let log = got.clone();
        ui.on(id, event, move |_, _, args| log.borrow_mut().push((event.to_string(), ProcessInfo::from_args(args).unwrap())));
    }
    let (mut command, name) = short_program();
    ui.set_prop(id, "interval", 100i64).unwrap();
    ui.set_prop(id, "names", vec![name.to_lowercase()]).unwrap();
    assert!(ui.get::<ProcessWatcher>(id).unwrap().active());
    // A primeira volta da thread guarda os que já rodavam.
    std::thread::sleep(Duration::from_millis(300));
    let mut child = command.stdout(std::process::Stdio::null()).spawn().expect("o programa curto");
    let pid = child.id();
    let start = Instant::now();
    let mut exited = false;
    while start.elapsed() < Duration::from_secs(15) {
        ui.process_posted();
        if !exited && child.try_wait().unwrap().is_some() {
            exited = true;
        }
        if got.borrow().iter().any(|(e, p)| e == "on_exit" && p.pid == pid) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.wait();
    let log = got.borrow();
    let mine: Vec<_> = log.iter().filter(|(_, p)| p.pid == pid).collect();
    assert_eq!(mine.iter().map(|(e, _)| e.as_str()).collect::<Vec<_>>(), ["on_start", "on_exit"], "{log:?}");
    assert!(mine[0].1.name.eq_ignore_ascii_case(name), "{:?}", mine[0]);
    assert_eq!(mine[0].1.parent, std::process::id(), "{:?}", mine[0]);
    assert!(!mine[0].1.path.is_empty(), "{:?}", mine[0]);
    // Só os do filtro.
    assert!(log.iter().all(|(_, p)| p.name.eq_ignore_ascii_case(name)), "{log:?}");
    // O list() do componente, pelo nome do método.
    let listed = ui.invoke(id, "list", &[]).unwrap();
    let listed: Vec<ProcessInfo> = serde_json::from_str(listed.to_str().unwrap()).unwrap();
    assert!(listed.iter().all(|p| p.name.eq_ignore_ascii_case(name)));

    // Desligado, a thread para.
    drop(log);
    ui.set_prop(id, "enabled", false).unwrap();
    assert!(!ui.get::<ProcessWatcher>(id).unwrap().active());
}

/// A memória do computador e o consumo do processo (pedido de um app de gravação: avisar antes
/// de faltar memória). A CPU sobe depois de um trabalho de verdade.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
#[test]
fn the_resource_usage_sees_memory_and_cpu() {
    let first = aylis_controls_system::resource_usage();
    assert!(first.memory_total > 256 * 1024 * 1024, "{first:?}");
    assert!(first.process_memory > 0 && first.process_memory < first.memory_total, "{first:?}");
    assert!(first.cpu_count >= 1);
    if cfg!(not(target_os = "macos")) {
        assert!(first.memory_available > 0 && first.memory_available <= first.memory_total, "{first:?}");
    }
    // Meio segundo de conta numa thread: a CPU do processo aparece.
    let end = Instant::now() + Duration::from_millis(500);
    let mut x = 0u64;
    while Instant::now() < end {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
    }
    std::hint::black_box(x);
    let second = aylis_controls_system::resource_usage();
    assert!(second.process_cpu > 1.0, "{second:?}");
    let mut ui = Ui::new();
    let id = ui.add_root(aylis_controls_system::ApplicationEvents::default());
    let json = ui.invoke(id, "resource_usage", &[]).unwrap();
    let v: serde_json::Value = serde_json::from_str(json.to_str().unwrap()).unwrap();
    assert!(v["memory_total"].as_f64().unwrap() > 0.0, "{v}");
}

/// As placas de vídeo (pedido de um app de gravação: escolher o codificador por hardware e o nó
/// do DMA-BUF). No Linux, uma árvore do `/sys/class/drm` de mentira: uma AMD com o nó de render
/// e um conector, que não conta.
#[cfg(target_os = "linux")]
#[test]
fn the_drm_cards_become_gpus_with_their_nodes() {
    let root = std::env::temp_dir().join(format!("aylis-gpus-{}", std::process::id()));
    let device = root.join("card1/device");
    std::fs::create_dir_all(device.join("drm/renderD129")).unwrap();
    std::fs::create_dir_all(root.join("card1-HDMI-A-1")).unwrap();
    std::fs::write(device.join("vendor"), "0x1002\n").unwrap();
    std::fs::write(device.join("device"), "0x73df\n").unwrap();
    std::os::unix::fs::symlink("/sys/bus/pci/drivers/amdgpu", device.join("driver")).unwrap();
    let list = aylis_controls_system::gpus_in(&root, std::path::Path::new("/dev/dri"));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(list.len(), 1, "{list:?}");
    let gpu = &list[0];
    assert_eq!((gpu.vendor.as_str(), gpu.vendor_id, gpu.device_id, gpu.driver.as_str()), ("amd", 0x1002, 0x73df, "amdgpu"));
    assert_eq!((gpu.node.as_str(), gpu.render_node.as_str()), ("/dev/dri/card1", "/dev/dri/renderD129"));
}

/// No Windows, as placas do DXGI sem a de software; a lista sai também pelo `invoke`.
#[cfg(windows)]
#[test]
fn the_gpus_of_this_machine_are_listed() {
    let list = aylis_controls_system::gpus();
    eprintln!("{list:?}");
    assert!(list.iter().all(|g| !g.name.is_empty() && g.vendor_id != 0), "{list:?}");
    let mut ui = Ui::new();
    let id = ui.add_root(aylis_controls_system::ApplicationEvents::default());
    let json = ui.invoke(id, "gpus", &[]).unwrap();
    let back: Vec<aylis_controls_system::GpuInfo> = serde_json::from_str(json.to_str().unwrap()).unwrap();
    assert_eq!(back, list);
}
