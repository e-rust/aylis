//! Os recursos de janela e de sistema nos componentes: o `place` do form, o
//! `border_color: none` do `WindowSettings`, o `on_second_instance` do `ApplicationEvents`, os
//! métodos e eventos novos do `Screen` e o `on_context`/`open_menu` do `TrayIcon`.

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::*;
use aylis_core::system_windows::SystemWindow;

fn ui() -> Ui {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    ui
}

#[test]
fn place_asks_the_window_for_a_physical_rectangle() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    ui.show(form).unwrap();
    ui.take_window_commands();
    ui.invoke(form, "place", &[1.into(), 10.into(), 20.into(), 800.into(), 300.into(), false.into()]).unwrap();
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Place { monitor: 1, x: 10, y: 20, width: 800, height: 300, activate: false })]);
    assert!(ui.invoke(form, "place", &[0.into(), 0.into(), 0.into(), 0.into(), 300.into()]).is_err(), "largura zero");
    // O evento existe no form (só o Windows dispara).
    assert!(ui.component(form).unwrap().props().iter().any(|p| p.name == "on_topmost_lost" && p.kind == PropKind::Event));
}

#[test]
fn the_window_border_can_be_none() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let settings = ui.create("WindowSettings", Some(form)).unwrap();
    assert_eq!(ui.window_options(form).border_color, BorderColor::System);
    ui.set_prop(settings, "border_color", "none").unwrap();
    assert_eq!(ui.window_options(form).border_color, BorderColor::None);
    assert_eq!(ui.get_prop(settings, "border_color").unwrap(), PropValue::String("none".into()));
    ui.set_prop(settings, "border_color", Color::rgb(1, 2, 3)).unwrap();
    assert_eq!(ui.window_options(form).border_color, BorderColor::Color(Color::rgb(1, 2, 3)));
    ui.set_prop(settings, "border_color", PropValue::Null).unwrap();
    assert_eq!(ui.window_options(form).border_color, BorderColor::System);
}

#[test]
fn a_second_instance_brings_the_window_forward_and_gives_the_arguments() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let events = ui.create("ApplicationEvents", Some(form)).unwrap();
    ui.show(form).unwrap();
    ui.set_main_form(form);
    let got: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = got.clone();
    // A lista inteira (o `;` dentro de um argumento fica); `--quieto` recusa a janela.
    ui.on(events, "on_second_instance", move |ui, _, args| {
        let list = args.list().unwrap_or_default().to_vec();
        if list.iter().any(|a| a == "--quieto") {
            ui.refuse("");
        }
        sink.borrow_mut().push(list.join("|"));
    });
    ui.take_window_commands();
    ui.fire_second_instance(vec!["--abrir".into(), "a;b.txt".into()]);
    assert_eq!(*got.borrow(), vec!["--abrir|a;b.txt".to_string()]);
    assert_eq!(ui.second_instance_args(), ["--abrir".to_string(), "a;b.txt".to_string()]);
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Show)]);
    // O handler vem antes do Show e pode recusá-lo.
    ui.fire_second_instance(vec!["--quieto".into()]);
    assert_eq!(got.borrow().last().map(String::as_str), Some("--quieto"));
    assert!(ui.take_window_commands().is_empty(), "recusado: a janela não vem para a frente");
}

/// A segunda abertura com o token de ativação (Wayland): a janela aparece e vem para a frente
/// com ele (o `BringToFront` pega o token guardado); recusada, o token não fica guardado.
#[test]
fn a_second_instance_with_an_activation_token_brings_the_window_forward_with_it() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let events = ui.create("ApplicationEvents", Some(form)).unwrap();
    ui.show(form).unwrap();
    ui.set_main_form(form);
    ui.on(events, "on_second_instance", move |ui, _, args| {
        if args.list().unwrap_or_default().iter().any(|a| a == "--quieto") {
            ui.refuse("");
        }
    });
    ui.take_window_commands();
    ui.fire_second_instance_with_token(vec!["--abrir".into()], Some("token-da-segunda".into()));
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Show), (form, WindowCommand::BringToFront)]);
    assert_eq!(ui.take_activation_token().as_deref(), Some("token-da-segunda"));
    ui.fire_second_instance_with_token(vec!["--quieto".into()], Some("outro".into()));
    assert!(ui.take_window_commands().is_empty());
    assert_eq!(ui.take_activation_token(), None, "recusada: o token não fica");
    // Token vazio: como sem token.
    ui.fire_second_instance_with_token(vec!["--abrir".into()], Some(" ".into()));
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Show)]);
}

/// O handler que adia a resposta (`Ui::defer_question`): a janela espera a resposta, e
/// a recusa adiada também segura o `Show`.
#[test]
fn a_deferred_answer_to_the_second_instance_can_refuse_the_window() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let events = ui.create("ApplicationEvents", Some(form)).unwrap();
    ui.show(form).unwrap();
    ui.set_main_form(form);
    let token: Rc<RefCell<u64>> = Rc::default();
    let t = token.clone();
    ui.on(events, "on_second_instance", move |ui, _, _| *t.borrow_mut() = ui.defer_question());
    assert!(aylis_core::question::question_fields("on_second_instance").is_some(), "é pergunta no catálogo");
    ui.take_window_commands();
    ui.fire_second_instance(vec!["--minimizado".into()]);
    assert!(ui.take_window_commands().is_empty(), "espera a resposta");
    let refused = *token.borrow();
    ui.answer(refused, aylis_core::question::Answer::Refused(String::new()));
    assert!(ui.take_window_commands().is_empty(), "recusado depois: a janela fica");
    ui.fire_second_instance(vec!["--abrir".into()]);
    let accepted = *token.borrow();
    assert_ne!(accepted, refused);
    ui.answer(accepted, aylis_core::question::Answer::Accepted(Vec::new()));
    assert_eq!(ui.take_window_commands(), vec![(form, WindowCommand::Show)], "aceito depois: vem para a frente");
}

#[test]
fn the_screen_answers_outside_the_windows() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let screen = ui.create("Screen", Some(form)).unwrap();
    ui.show(form).unwrap();
    // Sem plataforma: o mouse não se sabe, nenhum form no ponto, a transparência ligada.
    assert_eq!(ui.invoke(screen, "cursor_position", &[]).unwrap(), PropValue::String("null".into()));
    assert_eq!(ui.invoke(screen, "form_at", &[0.into(), 0.into()]).unwrap(), PropValue::Component(None));
    assert_eq!(ui.invoke(screen, "system_transparency", &[]).unwrap(), PropValue::Bool(true));
    // A mudança da transparência sai no `on_transparency_change`, pelo aviso da plataforma (sem
    // timer: o app parado não acorda).
    let got: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = got.clone();
    ui.on(screen, "on_transparency_change", move |_, _, args| sink.borrow_mut().push(format!("{args:?}")));
    assert_eq!(ui.next_wake(), None, "o Screen sem timer");
    ui.set_system_transparency(true);
    ui.process_posted();
    ui.set_system_transparency(false);
    ui.process_posted();
    assert_eq!(*got.borrow(), vec![format!("{:?}", EventArgs::Value(PropValue::Bool(false)))]);
    // A captura sem o `allow_screen_capture`: o erro no `on_capture`.
    let sink = got.clone();
    ui.on(screen, "on_capture", move |_, _, args| sink.borrow_mut().push(format!("{args:?}")));
    ui.set_monitors(vec![aylis_core::monitors::Monitor { width: 100, height: 100, ..Default::default() }]);
    ui.invoke(screen, "capture_monitor", &[0.into(), 50.into()]).unwrap();
    ui.run_timers();
    let last = got.borrow().last().cloned().unwrap_or_default();
    assert!(last.contains("monitor") && last.contains("allow_screen_capture"), "{last}");
}

/// Os métodos do `Screen` sobre o sistema e os outros programas, sem plataforma: as teclas da
/// última entrada, sem tela cheia, a escala do monitor principal, o cursor sem imagem; as
/// janelas e a captura de uma só com o `allow_screen_capture` (desligado, o erro; ligado, sem
/// serviço, a lista vazia e o erro no `on_capture`).
#[test]
fn the_screen_answers_about_the_system_and_the_other_programs() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let screen = ui.create("Screen", Some(form)).unwrap();
    ui.show(form).unwrap();
    let json = |v: PropValue| -> serde_json::Value { serde_json::from_str(v.to_str().unwrap()).unwrap() };
    // As teclas: nenhuma; depois de uma tecla com o Ctrl e o Shift, as dela.
    let keys = json(ui.invoke(screen, "modifier_keys", &[]).unwrap());
    assert_eq!(keys, serde_json::json!({"ctrl": false, "shift": false, "alt": false, "meta": false}));
    let modifiers = Modifiers { ctrl: true, shift: true, ..Default::default() };
    ui.key_down(form, KeyEvent { key: Key::Char('a'), modifiers, ..Default::default() });
    assert_eq!(json(ui.invoke(screen, "modifier_keys", &[]).unwrap()), serde_json::json!({"ctrl": true, "shift": true, "alt": false, "meta": false}));
    assert!(ui.modifier_keys().ctrl && !ui.modifier_keys().alt);
    assert_eq!(ui.invoke(screen, "foreground_fullscreen", &[]).unwrap(), PropValue::Bool(false));
    // A escala: 1 sem monitor; a do principal com eles.
    assert_eq!(ui.invoke(screen, "system_scale", &[]).unwrap(), PropValue::Float(1.0));
    ui.set_monitors(vec![
        aylis_core::monitors::Monitor { width: 100, height: 100, scale: 2.0, ..Default::default() },
        aylis_core::monitors::Monitor { x: 100, width: 100, height: 100, scale: 1.5, primary: true, ..Default::default() },
    ]);
    assert_eq!(ui.invoke(screen, "system_scale", &[]).unwrap(), PropValue::Float(1.5));
    // O cursor: sem o sistema, largura 0 e PNG vazio; a forma que não existe, o erro.
    let cursor = json(ui.invoke(screen, "system_cursor_image", &["default".into(), 32.into()]).unwrap());
    assert_eq!(cursor, serde_json::json!({"png": "", "width": 0, "height": 0, "hot_x": 0, "hot_y": 0}));
    assert!(ui.invoke(screen, "system_cursor_image", &["seta".into(), 32.into()]).is_err());
    // As janelas: desligado, o erro, no `Screen` e no `Ui`.
    let err = ui.invoke(screen, "system_windows", &[]).unwrap_err();
    assert!(err.contains("allow_screen_capture"), "{err}");
    assert!(ui.system_windows().is_err());
    let got: Rc<RefCell<Vec<String>>> = Rc::default();
    let sink = got.clone();
    ui.on(screen, "on_capture", move |_, _, args| sink.borrow_mut().push(format!("{args:?}")));
    ui.invoke(screen, "capture_system_window", &[123.into(), 50.into()]).unwrap();
    ui.run_timers();
    let last = got.borrow().last().cloned().unwrap_or_default();
    assert!(last.contains("window") && last.contains("123") && last.contains("allow_screen_capture"), "{last}");
    assert!(ui.invoke(screen, "capture_system_window", &[0.into(), 50.into()]).is_err(), "sem o id");
    // Ligado, sem serviço: a lista vazia e o erro da captura (não a opção).
    ui.set_allow_screen_capture(true);
    assert_eq!(ui.invoke(screen, "system_windows", &[]).unwrap(), PropValue::String("[]".into()));
    ui.invoke(screen, "capture_system_window", &[123.into(), 50.into()]).unwrap();
    ui.process_posted();
    ui.run_timers();
    let last = got.borrow().last().cloned().unwrap_or_default();
    assert!(last.contains("error") && !last.contains("allow_screen_capture"), "{last}");
    // O registro de uma janela: o monitor pelo centro dela.
    let window = SystemWindow { id: 7, title: "Bloco \"de\" notas".into(), process: "notepad.exe".into(), process_id: 9, class: "Notepad".into(), x: 120, y: 10, width: 40, height: 40, client_x: 121, client_y: 20, client_width: 38, client_height: 29, minimized: false };
    let record: serde_json::Value = serde_json::from_str(&window.to_json(ui.system_window_monitor(&window))).unwrap();
    assert_eq!(record["monitor"], 1);
    assert_eq!((&record["client_y"], &record["client_height"]), (&20.into(), &29.into()));
    assert_eq!(record["title"], "Bloco \"de\" notas");
    // Os métodos estão no catálogo, com os registros tipados.
    let methods = ui.component(screen).unwrap().methods();
    for name in ["modifier_keys", "foreground_fullscreen", "system_windows", "capture_system_window", "system_cursor_image", "system_scale"] {
        assert!(methods.iter().any(|m| m.name == name), "{name}");
    }
}

/// O PNG sem compressão do núcleo: a assinatura, o cabeçalho e o tamanho dos blocos guardados.
#[test]
fn the_core_encodes_a_small_png() {
    let png = aylis_core::image::encode_png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
    assert!(png.ends_with(&[0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82]), "o IEND com o CRC certo");
    assert!(aylis_core::image::encode_png(2, 2, &[0; 4]).is_none(), "o tamanho errado");
}

/// A sessão pelo nome (o JSON e o MCP): o estado no `session_locked` e no
/// `session_connected`, e o `on_session_change` a cada mudança (a primeira informação não é
/// mudança).
#[test]
fn the_screen_tells_the_session_state_and_its_changes() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let screen = ui.create("Screen", Some(form)).unwrap();
    ui.show(form).unwrap();
    assert_eq!(ui.invoke(screen, "session_locked", &[]).unwrap(), PropValue::Bool(false));
    assert_eq!(ui.invoke(screen, "session_connected", &[]).unwrap(), PropValue::Bool(true));
    let got: Rc<RefCell<Vec<(bool, bool)>>> = Rc::default();
    let sink = got.clone();
    ui.on(screen, "on_session_change", move |ui, _, _| sink.borrow_mut().push((ui.session_locked(), ui.session_connected())));
    ui.set_system_session(false, true);
    ui.process_posted();
    ui.set_system_session(true, true);
    ui.process_posted();
    // Duas mudanças antes da volta do laço: um aviso só, com o estado de agora.
    ui.set_system_session(true, false);
    ui.set_system_session(false, false);
    ui.process_posted();
    assert_eq!(*got.borrow(), vec![(true, true), (false, false)]);
    assert_eq!(ui.invoke(screen, "session_locked", &[]).unwrap(), PropValue::Bool(false));
    // A troca dos monitores: o `on_change`, uma vez; um `Screen` criado depois não recebe o que
    // mudou antes dele.
    let changes: Rc<RefCell<usize>> = Rc::default();
    let sink = changes.clone();
    ui.on(screen, "on_change", move |_, _, _| *sink.borrow_mut() += 1);
    // A primeira lista (a da abertura) não é mudança.
    ui.set_monitors(vec![aylis_core::monitors::Monitor { width: 640, height: 480, ..Default::default() }]);
    ui.process_posted();
    assert_eq!(*changes.borrow(), 0);
    ui.set_monitors(vec![aylis_core::monitors::Monitor { width: 800, height: 600, ..Default::default() }]);
    let late = ui.create("Screen", Some(form)).unwrap();
    let late_changes: Rc<RefCell<usize>> = Rc::default();
    let sink = late_changes.clone();
    ui.on(late, "on_change", move |_, _, _| *sink.borrow_mut() += 1);
    ui.process_posted();
    assert_eq!((*changes.borrow(), *late_changes.borrow()), (1, 0));
    ui.free(screen);
    ui.set_monitors(vec![aylis_core::monitors::Monitor { width: 1024, height: 768, ..Default::default() }]);
    ui.process_posted();
    assert_eq!((*changes.borrow(), *late_changes.borrow()), (1, 1), "o liberado sai da lista");
}

/// Os métodos do app inteiro no `ApplicationEvents`: sem a plataforma do desktop, iniciar com o
/// sistema é desligado e ligar dá o erro; soltar a instância única não faz nada.
#[test]
fn the_application_events_answer_the_app_wide_methods() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let app = ui.create("ApplicationEvents", Some(form)).unwrap();
    assert_eq!(ui.invoke(app, "start_with_login", &[]).unwrap(), PropValue::Bool(false));
    assert!(ui.invoke(app, "set_start_with_login", &[true.into()]).is_err());
    assert!(ui.invoke(app, "set_start_with_login", &[]).is_err(), "sem o valor");
    assert_eq!(ui.invoke(app, "release_single_instance", &[]).unwrap(), PropValue::Null);
}

/// O clique direito no ícone, como a plataforma entrega.
fn right_click(ui: &mut Ui, tray: ComponentId) {
    let event = TrayEvent { kind: TrayEventKind::RightClick, screen: PointF::new(500.0, 400.0), scale: 1.0 };
    ui.send_message(tray, &event);
    ui.process_posted();
}

fn menu_open(ui: &Ui, before: usize) -> bool {
    ui.open_forms().len() > before
}

#[test]
fn the_tray_menu_asks_on_context_first() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let tray = ui.create("TrayIcon", Some(form)).unwrap();
    ui.set_prop(tray, "menu_items", r#"[{"text": "Abrir"}, {"text": "Sair"}]"#).unwrap();
    ui.show(form).unwrap();
    let before = ui.open_forms().len();
    // O erro do handler não abre o menu.
    let refuse = Rc::new(RefCell::new(true));
    let points: Rc<RefCell<Vec<PointF>>> = Rc::default();
    let (r, p) = (refuse.clone(), points.clone());
    ui.on(tray, "on_context", move |ui, _, args| {
        if let EventArgs::Pointer(e) = args {
            p.borrow_mut().push(e.position);
        }
        if *r.borrow() {
            ui.refuse("não agora");
        }
    });
    right_click(&mut ui, tray);
    assert_eq!(*points.borrow(), vec![PointF::new(500.0, 400.0)], "o ponto da tela vem no evento");
    assert!(!menu_open(&ui, before), "recusado: o menu não abre");
    *refuse.borrow_mut() = false;
    right_click(&mut ui, tray);
    assert!(menu_open(&ui, before), "aceito: o menu abre");
}

#[test]
fn the_tray_menu_waits_for_a_deferred_answer_and_opens_by_code() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let tray = ui.create("TrayIcon", Some(form)).unwrap();
    ui.set_prop(tray, "menu_items", r#"[{"text": "Abrir"}]"#).unwrap();
    ui.show(form).unwrap();
    let before = ui.open_forms().len();
    let token: Rc<RefCell<Option<u64>>> = Rc::default();
    let t = token.clone();
    ui.on(tray, "on_context", move |ui, _, _| *t.borrow_mut() = Some(ui.defer_question()));
    right_click(&mut ui, tray);
    assert!(!menu_open(&ui, before), "adiado: ainda não abre");
    let token = token.borrow().unwrap();
    ui.answer(token, Answer::Accepted(Vec::new()));
    assert!(menu_open(&ui, before), "a resposta aceita abre");
    // Por código: o `open_menu` abre de novo (sem passar pelo `on_context`).
    let open = ui.open_forms().to_vec();
    for f in open.into_iter().filter(|f| *f != form) {
        ui.close(f);
    }
    ui.invoke(tray, "open_menu", &[100.into(), 100.into()]).unwrap();
    ui.process_posted();
    assert!(menu_open(&ui, before));
}

/// O fim da sessão, os aparelhos e o administrador no `ApplicationEvents`, sem plataforma: os
/// eventos estão no registro (o `on_session_ending` é pergunta), sem serviço o processo não é
/// administrador e reabrir dá erro (o app continua aberto), a recusa do `on_session_ending` volta
/// com a mensagem (vazia, a padrão) e a rajada de avisos de aparelho vira um `on_devices_change`.
#[test]
fn application_events_session_devices_and_elevation_without_platform() {
    let mut ui = ui();
    let form = ui.create("Form", None).unwrap();
    let app = ui.create("ApplicationEvents", Some(form)).unwrap();
    ui.show(form).unwrap();
    let props = ui.component(app).unwrap().props();
    for event in ["on_devices_change", "on_session_ending", "on_session_end", "on_crash_report"] {
        assert!(props.iter().any(|p| p.name == event && p.kind == PropKind::Event), "{event}");
    }
    assert!(question::question_fields("on_session_ending").is_some(), "o on_session_ending pergunta");
    let methods = ui.component(app).unwrap().methods();
    for name in ["is_elevated", "relaunch_elevated"] {
        assert!(methods.iter().any(|m| m.name == name), "{name}");
    }
    // Sem serviço: não é administrador, e reabrir dá erro sem encerrar.
    assert_eq!(ui.invoke(app, "is_elevated", &[]).unwrap(), PropValue::Bool(false));
    assert!(!ui.is_elevated());
    assert!(ui.invoke(app, "relaunch_elevated", &[PropValue::String(r#"["--admin", "a b"]"#.into())]).is_err());
    assert!(ui.relaunch_elevated(&[]).is_err());
    assert!(ui.run_elevated("app.exe", &[]).is_err());
    assert!(!ui.close_requested(), "recusado, o app continua");
    // O fim da sessão: sem handler, segue.
    assert_eq!(ui.session_ending(), Ok(()));
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = log.clone();
    ui.on(app, "on_session_end", move |_, _, _| l.borrow_mut().push("end".into()));
    ui.session_end();
    assert_eq!(*log.borrow(), ["end"]);
    // A recusa volta com a mensagem do handler (a frase da tela do Windows).
    ui.on(app, "on_session_ending", |ui, _, _| ui.refuse("Gravando o pedido 42"));
    assert_eq!(ui.session_ending(), Err("Gravando o pedido 42".to_string()));
    ui.on(app, "on_session_ending", |ui, _, _| ui.refuse(""));
    assert!(ui.session_ending().is_err_and(|m| !m.trim().is_empty()), "recusa calada: a frase padrão");
    // O relatório de travamento da última vez: sem handler fica no disco; com ele, chega ao
    // `on_crash_report` e sai do disco.
    let crashes = std::env::temp_dir().join(format!("aylis-desktop-crashes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&crashes);
    let report = aylis_core::crash::CrashReport { time: "2026-12-20T09:00:00".into(), message: "índice fora".into(), version: "1.0.0".into(), ..Default::default() };
    aylis_core::crash::write_in(&crashes, &report).unwrap();
    assert_eq!(ui.deliver_crash_reports(&crashes), 0, "sem handler, fica");
    let got: Rc<RefCell<Vec<aylis_controls::CrashReportEvent>>> = Rc::default();
    let g = got.clone();
    ui.on(app, "on_crash_report", move |_, _, args| g.borrow_mut().extend(<aylis_controls::CrashReportEvent as aylis_core::EventValue>::from_args(args)));
    assert_eq!(ui.deliver_crash_reports(&crashes), 1);
    assert_eq!(got.borrow().len(), 1);
    assert_eq!(got.borrow()[0].message, "índice fora");
    assert_eq!(got.borrow()[0].version, "1.0.0");
    assert!(aylis_core::crash::pending(&crashes).is_empty(), "entregue, sai do disco");
    let _ = std::fs::remove_dir_all(&crashes);
    // A rajada de avisos de aparelho (ligar um fone USB) vira um evento só, depois do prazo.
    let devices: Rc<RefCell<usize>> = Rc::default();
    let d = devices.clone();
    assert!(!ui.sound_devices_watched(), "sem quem ouça, a plataforma não abre a conexão de som");
    ui.on(app, "on_devices_change", move |_, _, _| *d.borrow_mut() += 1);
    assert!(ui.sound_devices_watched());
    ui.set_time(10.0);
    for _ in 0..5 {
        ui.system_event(SystemEvent::Devices);
    }
    ui.run_timers();
    assert_eq!(*devices.borrow(), 0, "ainda juntando");
    ui.set_time(10.0 + system_state::DEVICES_SETTLE_MS as f64 / 1000.0 + 0.01);
    ui.run_timers();
    assert_eq!(*devices.borrow(), 1, "a rajada vira um evento");
    ui.system_event(SystemEvent::Devices);
    ui.set_time(20.0);
    ui.run_timers();
    assert_eq!(*devices.borrow(), 2, "o aviso seguinte é outro evento");
    // Quem confere a lista sabe se o sistema avisa.
    assert!(!ui.devices_notified());
    ui.set_devices_notified(true);
    assert!(ui.devices_notified());
}
