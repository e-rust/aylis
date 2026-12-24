//! O que a fachada acrescenta ao `Ui` (`UiExt`): o trabalho com progresso, o que só entrega o
//! último pedido e o form de dentro de um contêiner; e a grade que se ajusta no `DataRepeater`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aylis::prelude::*;

/// Roda o que chega na thread da tela até `ready`, com prazo.
fn pump(ui: &mut Ui, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        ui.process_posted();
        assert!(start.elapsed() < Duration::from_secs(20), "não terminou no prazo");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn form() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis::controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    (ui, form)
}

type Log = Arc<Mutex<Vec<String>>>;

fn add(log: &Log, text: impl Into<String>) {
    log.lock().unwrap().push(text.into());
}

#[test]
fn every_report_arrives_in_order_on_the_ui_thread_before_the_end() {
    let (mut ui, form) = form();
    let log = Log::default();
    let (l, d) = (log.clone(), log.clone());
    let ui_thread = std::thread::current().id();
    ui.background_progress(
        form,
        move |p| {
            assert_ne!(std::thread::current().id(), ui_thread);
            for i in 0..500 {
                assert!(p.report(i));
            }
            "fim"
        },
        move |_, i: i32| {
            assert_eq!(std::thread::current().id(), ui_thread);
            add(&l, i.to_string());
        },
        move |_, v| add(&d, v),
    );
    pump(&mut ui, || log.lock().unwrap().last().is_some_and(|t| t == "fim"));
    let expected: Vec<String> = (0..500).map(|i| i.to_string()).chain(["fim".into()]).collect();
    assert_eq!(*log.lock().unwrap(), expected);
}

#[test]
fn the_latest_report_replaces_what_the_screen_has_not_seen() {
    let (mut ui, form) = form();
    let log = Log::default();
    let (l, d) = (log.clone(), log.clone());
    let (ready, wait) = channel();
    ui.background_progress(
        form,
        move |p| {
            for i in 0..10_000 {
                p.report_latest(format!("{i}"));
            }
            // Um que não se perde no meio dos que se trocam.
            p.report("etapa 2".to_string());
            for i in 0..10_000 {
                p.report_latest(format!("b{i}"));
            }
            ready.send(()).unwrap();
        },
        move |_, v| add(&l, v),
        move |_, _| add(&d, "fim"),
    );
    // A tela ocupada o tempo todo do trabalho.
    wait.recv_timeout(Duration::from_secs(20)).unwrap();
    pump(&mut ui, || log.lock().unwrap().last().is_some_and(|t| t == "fim"));
    assert_eq!(*log.lock().unwrap(), ["9999", "etapa 2", "b9999", "fim"]);
}

#[test]
fn the_work_learns_that_its_owner_is_gone() {
    let (mut ui, form) = form();
    let owner = ui.add(Panel::new(10.0, 10.0), form);
    let calls = Arc::new(AtomicUsize::new(0));
    let (c, d) = (calls.clone(), calls.clone());
    let (stopped, wait) = channel();
    ui.background_progress(
        owner,
        move |p| {
            let start = Instant::now();
            while p.report_latest(1) && start.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(1));
            }
            stopped.send(start.elapsed()).unwrap();
        },
        move |_, _: i32| {
            c.fetch_add(1, Ordering::SeqCst);
        },
        move |_, _| {
            d.fetch_add(1000, Ordering::SeqCst);
        },
    );
    pump(&mut ui, || calls.load(Ordering::SeqCst) > 0);
    ui.free(owner);
    let seen = calls.load(Ordering::SeqCst);
    let mut took = None;
    pump(&mut ui, || {
        took = took.or(wait.try_recv().ok());
        took.is_some()
    });
    assert!(took.unwrap() < Duration::from_secs(15), "o trabalho parou sozinho");
    ui.process_posted();
    assert_eq!(calls.load(Ordering::SeqCst), seen, "nada chega depois de o dono sair");
}

#[test]
fn a_panic_in_a_progress_handler_does_not_stop_the_next_ones() {
    let (mut ui, form) = form();
    let log = Log::default();
    let (l, d) = (log.clone(), log.clone());
    ui.background_progress(
        form,
        |p| {
            for i in 0..4 {
                p.report(i);
            }
        },
        move |_, i: i32| {
            add(&l, i.to_string());
            assert!(i != 1, "de propósito");
        },
        move |_, _| add(&d, "fim"),
    );
    pump(&mut ui, || log.lock().unwrap().last().is_some_and(|t| t == "fim"));
    assert_eq!(*log.lock().unwrap(), ["0", "1", "2", "3", "fim"]);
}

#[test]
fn only_the_last_request_is_delivered_and_one_runs_at_a_time() {
    let (mut ui, form) = form();
    let log = Log::default();
    let (runs, now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    // Como um TrackBar arrastado: 200 pedidos, cada um mais caro que o intervalo entre eles.
    for i in 0..200 {
        let (runs, now, most, log) = (runs.clone(), now.clone(), most.clone(), log.clone());
        ui.background_latest(
            form,
            "efeito",
            move || {
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                runs.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(15));
                now.fetch_sub(1, Ordering::SeqCst);
                i
            },
            move |_, i| add(&log, i.to_string()),
        );
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(1));
    }
    pump(&mut ui, || !log.lock().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(60));
    ui.process_posted();
    assert_eq!(*log.lock().unwrap(), ["199"]);
    assert_eq!(most.load(Ordering::SeqCst), 1);
    assert!(runs.load(Ordering::SeqCst) < 100, "{} dos 200 rodaram", runs.load(Ordering::SeqCst));
    // Chaves diferentes não se atrapalham, e uma chave terminada aceita outro pedido.
    for (key, value) in [("efeito", "a"), ("busca", "b")] {
        let log = log.clone();
        ui.background_latest(form, key, move || value, move |_, v| add(&log, v));
    }
    pump(&mut ui, || log.lock().unwrap().len() == 3);
    let mut rest = log.lock().unwrap()[1..].to_vec();
    rest.sort();
    assert_eq!(rest, ["a", "b"]);
}

#[test]
fn a_panic_or_a_freed_owner_does_not_lock_the_key() {
    let (mut ui, form) = form();
    let log = Log::default();
    ui.background_latest(form, "k", || -> i32 { panic!("de propósito") }, |_, _| panic!("não chega aqui"));
    std::thread::sleep(Duration::from_millis(100));
    ui.process_posted();
    let l = log.clone();
    ui.background_latest(form, "k", || 7, move |_, v| add(&l, v.to_string()));
    pump(&mut ui, || !log.lock().unwrap().is_empty());
    assert_eq!(*log.lock().unwrap(), ["7"]);

    let owner = ui.add(Panel::new(10.0, 10.0), form);
    let ran = Arc::new(AtomicUsize::new(0));
    for _ in 0..2 {
        let ran = ran.clone();
        ui.background_latest(owner, "k", move || std::thread::sleep(Duration::from_millis(30)), move |_, _| {
            ran.fetch_add(1, Ordering::SeqCst);
        });
    }
    ui.free(owner);
    std::thread::sleep(Duration::from_millis(100));
    ui.process_posted();
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

struct FraCliente {
    code: i32,
}

struct FrmMain {
    opened: i32,
}

/// Um form principal com um painel (o que mostra o form, como o Frame) e o `fraCliente` nele.
fn forms() -> (Ui, ComponentId, ComponentId, ComponentId) {
    let (mut ui, main) = form();
    ui.set_name(main, "frmMain").unwrap();
    ui.register_form_class("frmMain", |_, _| Ok(Box::new(FrmMain { opened: 0 })));
    ui.register_form_class("fraCliente", |_, _| Ok(Box::new(FraCliente { code: 0 })));
    let host = ui.add(Panel::new(200.0, 200.0), main);
    let middle = ui.add(Panel::new(200.0, 200.0), host);
    let inner = ui.add(Form::new("Cliente", 100.0, 100.0), middle);
    // O que o carregador de forms faz com cada form.
    ui.set_name_scope(inner, true);
    ui.set_name(inner, "fraCliente").unwrap();
    ui.bind_form(inner).unwrap();
    (ui, main, host, inner)
}

#[test]
fn the_form_inside_a_container_is_reached_from_the_container() {
    let (mut ui, main, host, inner) = forms();
    assert!(!ui.with_form(host, |_: &mut FraCliente, _| panic!()), "o with_form só olha para fora");
    assert!(ui.with_form_in(host, |f: &mut FraCliente, _| f.code = 42));
    assert_eq!(ui.form_instance::<FraCliente>(inner).unwrap().code, 42);
    // Sem um desse tipo dentro, vale o de fora, como no with_form.
    assert!(ui.with_form_in(host, |f: &mut FrmMain, _| f.opened += 1));
    assert_eq!(ui.form_instance::<FrmMain>(main).unwrap().opened, 1);
    assert!(!ui.with_form_in(host, |_: &mut String, _| panic!()));
    ui.free(host);
    assert!(!ui.with_form_in(host, |_: &mut FraCliente, _| panic!()));
}

/// Chamado de dentro de um handler do próprio form, espera ele terminar.
#[test]
fn a_busy_form_runs_it_after_its_handler() {
    let (mut ui, _, host, inner) = forms();
    let order = Rc::new(Cell::new(0));
    let o = order.clone();
    ui.with_form(inner, move |form: &mut FraCliente, ui| {
        let o2 = o.clone();
        assert!(ui.with_form_in(host, move |form: &mut FraCliente, _| {
            assert_eq!(o2.get(), 1);
            form.code += 1;
            o2.set(2);
        }));
        form.code = 10;
        o.set(1);
    });
    assert_eq!((order.get(), ui.form_instance::<FraCliente>(inner).unwrap().code), (2, 11));
}

/// O DataRepeater herda a grade que se ajusta da VirtualList.
#[test]
fn the_data_repeater_fits_its_columns() {
    let (mut ui, form) = form();
    let list = ui.add(DataRepeater::default(), form);
    ui.control_mut(list).unwrap().set_rect(0.0, 0.0, 400.0, 300.0);
    let template = ui.add(Panel::new(50.0, 50.0), list);
    let label = ui.add(Label::new("modelo"), template);
    for (name, value) in [("scroll_bar", PropValue::from("none")), ("item_count", 100.into()), ("min_column_width", 90.0.into()), ("item_aspect_ratio", 2.0.into()), ("item_extra_height", 10.0.into())] {
        ui.set_prop(list, name, value).unwrap();
    }
    ui.layout();
    assert_eq!(ui.invoke(list, "column_count", &[]).unwrap(), PropValue::Int(4));
    let row = VirtualList::item(&ui, list, 5).expect("a linha do item 5");
    let r = ui.bounds(row).unwrap();
    assert_eq!((r.x, r.y, r.width, r.height), (100.0, 60.0, 100.0, 60.0));
    assert!(VirtualList::set_part_prop(&mut ui, list, 5, label, "text", "x").unwrap());
}

#[test]
fn the_facade_has_the_gpus_and_the_compressed_png() {
    let gpus: Vec<aylis::GpuInfo> = aylis::gpus();
    assert_eq!(gpus, aylis::controls::gpus());
    let rgba = vec![200u8; 64 * 64 * 4];
    let png = aylis::image::encode_png(64, 64, &rgba).unwrap();
    assert!(png.starts_with(b"\x89PNG") && png.len() < 1000, "{}", png.len());
    assert_eq!(aylis::image::to_png(&Image::rgba(64, 64, rgba)).unwrap(), png);
}
