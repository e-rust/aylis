//! Os componentes de sistema (Timer, MessageDialog, TrayIcon, o aviso sem serviço, as caixas de
//! arquivo, LocalStorage, HttpClient, Updater, Permissions, AppLink, Clipboard, OleObject e as
//! ferramentas do McpServer): o que a auditoria de 10/12 achou (lote sistema) e foi corrigido.

use std::cell::RefCell;
use std::rc::Rc;

use aylis::controls::*;
use aylis::core::*;

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis::register_all(&mut ui);
    let f = ui.add_root(Form::new("teste", 800.0, 600.0));
    let _ = ui.show(f);
    (ui, f)
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            other => format!("{other:?}"),
        })
    });
    l
}

fn key(ui: &mut Ui, f: ComponentId, key: Key) {
    ui.key_down(f, KeyEvent { key, ..Default::default() });
    ui.key_up(f, KeyEvent { key, ..Default::default() });
    ui.process_events();
}

fn text_of(ui: &Ui, id: Option<ComponentId>) -> String {
    id.and_then(|i| ui.get_prop(i, "text").ok()).and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default()
}

fn run(ui: &mut Ui, secs: f64) {
    let steps = (secs / 0.01).ceil() as usize;
    for _ in 0..steps {
        ui.process_posted();
        ui.advance(0.01);
    }
}

/// Os botões da caixa, na ordem dos filhos (a do Tab).
fn dialog_buttons(ui: &Ui, dialog: ComponentId) -> Vec<String> {
    fn walk(ui: &Ui, id: ComponentId, out: &mut Vec<String>) {
        if ui.get::<Button>(id).is_some() {
            out.push(ui.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default());
        }
        for &c in ui.children(id) {
            walk(ui, c, out);
        }
    }
    let mut out = Vec::new();
    walk(ui, dialog, &mut out);
    out
}

#[test]
fn a_timer_stops_while_its_form_is_closed_and_resumes_when_it_opens() {
    let (mut ui, _main) = setup();
    let other = ui.add_root(Form::new("outro", 300.0, 200.0));
    ui.show(other).unwrap();
    let t = ui.add(Timer::new(100), other);
    let hidden = ui.add(Timer::new(100), other);
    ui.set_prop(hidden, "run_hidden", true).unwrap();
    let fired = log(&mut ui, t, "on_timer");
    let fired_hidden = log(&mut ui, hidden, "on_timer");
    run(&mut ui, 0.5);
    assert!(!fired.borrow().is_empty());
    ui.close(other);
    ui.process_events();
    fired.borrow_mut().clear();
    fired_hidden.borrow_mut().clear();
    run(&mut ui, 1.0);
    assert!(fired.borrow().is_empty(), "fechado, o Timer para: {} disparos", fired.borrow().len());
    assert!(fired_hidden.borrow().len() >= 9, "com run_hidden, continua: {}", fired_hidden.borrow().len());
    // Ligar com o form fechado não faz contar; abrir de novo volta.
    ui.set_prop(t, "enabled", false).unwrap();
    ui.set_prop(t, "enabled", true).unwrap();
    run(&mut ui, 0.5);
    assert!(fired.borrow().is_empty());
    assert_eq!(ui.get_prop(t, "enabled").unwrap(), PropValue::Bool(true), "o enabled não muda");
    ui.show(other).unwrap();
    run(&mut ui, 1.0);
    assert!(fired.borrow().len() >= 9, "aberto de novo, volta: {}", fired.borrow().len());
    // Um DataModule (nunca aberto) não para.
    let dm = ui.add_root(Form::new("dados", 10.0, 10.0));
    let t2 = ui.add(Timer::new(100), dm);
    let fired_dm = log(&mut ui, t2, "on_timer");
    run(&mut ui, 0.5);
    assert!(!fired_dm.borrow().is_empty(), "o timer de um form que nunca abriu conta como sempre");
}

#[test]
fn the_message_dialog_buttons_accept_semicolons_and_skip_repeats() {
    let (mut ui, f) = setup();
    for (buttons, expected) in [("yes;no", vec!["Sim", "Não"]), ("ok,ok", vec!["OK"]), (" Yes , NO ", vec!["Sim", "Não"]), ("yes;no,cancel", vec!["Sim", "Não", "Cancelar"])] {
        let mut d = MessageDialog::default();
        d.buttons = buttons.into();
        let d = ui.add(d, f);
        let dlg = MessageDialog::execute(&mut ui, d).unwrap();
        assert_eq!(dialog_buttons(&ui, dlg), expected, "buttons = {buttons:?}");
        ui.close(dlg);
        run(&mut ui, 0.05);
    }
}

#[test]
fn the_message_dialog_tab_follows_the_visual_order() {
    let (mut ui, f) = setup();
    let mut d = MessageDialog::default();
    d.buttons = "yes,no,cancel".into();
    let d = ui.add(d, f);
    let closed = log(&mut ui, d, "on_close");
    let dlg = MessageDialog::execute(&mut ui, d).unwrap();
    ui.layout();
    // A ordem dos filhos é a da tela, da esquerda para a direita.
    assert_eq!(dialog_buttons(&ui, dlg), ["Sim", "Não", "Cancelar"]);
    let mut order = vec![text_of(&ui, ui.focused(dlg))];
    for _ in 0..3 {
        key(&mut ui, dlg, Key::Tab);
        order.push(text_of(&ui, ui.focused(dlg)));
    }
    assert_eq!(order, ["Sim", "Não", "Cancelar", "Sim"]);
    // E na tela: cada botão à direita do anterior.
    let mut xs = Vec::new();
    let mut stack = vec![dlg];
    while let Some(id) = stack.pop() {
        if ui.get::<Button>(id).is_some() {
            xs.push((text_of(&ui, Some(id)), ui.absolute_rect(id).map_or(0.0, |r| r.x)));
        }
        stack.extend(ui.children(id).iter().copied());
    }
    let x = |name: &str| xs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap();
    assert!(x("Sim") < x("Não") && x("Não") < x("Cancelar"), "{xs:?}");
    key(&mut ui, dlg, Key::Escape);
    run(&mut ui, 0.05);
    assert_eq!(closed.borrow().as_slice(), ["cancel"]);
}

fn two_monitors(ui: &mut Ui) {
    let left = aylis::core::monitors::Monitor { device: "DISPLAY2".into(), x: -1920, y: 0, width: 1920, height: 1080, work_x: -1920, work_y: 0, work_width: 1920, work_height: 1040, scale: 1.0, ..Default::default() };
    let main = aylis::core::monitors::Monitor { device: "DISPLAY1".into(), primary: true, x: 0, y: 0, width: 1920, height: 1080, work_x: 0, work_y: 0, work_width: 1920, work_height: 1040, scale: 1.0, ..Default::default() };
    ui.set_monitors(vec![main, left]);
}

fn tray(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let mut t = TrayIcon::default();
    t.menu_items = r#"[{"text":"Abrir"},{"separator":true},{"text":"Desligado","disabled":true},{"text":"Sair"}]"#.into();
    ui.add(t, f)
}

#[test]
fn the_tray_menu_opens_on_the_monitor_of_the_click() {
    let (mut ui, f) = setup();
    two_monitors(&mut ui);
    let t = tray(&mut ui, f);
    TrayIcon::open_menu(&mut ui, t, Some((-100, 1060)));
    let m = *ui.roots().last().unwrap();
    let place = ui.window_placement(m).unwrap();
    assert!(place.x < 0 && place.x >= -1920, "no monitor da esquerda: x = {}", place.x);
    assert!(place.y + place.height as i32 <= 1040, "dentro da área útil: y = {}", place.y);
    // No canto da direita do principal, o menu não sai da tela.
    TrayIcon::open_menu(&mut ui, t, Some((1919, 5)));
    let m = *ui.roots().last().unwrap();
    let place = ui.window_placement(m).unwrap();
    assert!(place.x >= 0 && place.x + place.width as i32 <= 1920 && place.y >= 0, "{place:?}");
}

#[test]
fn the_tray_menu_works_with_the_keyboard() {
    let (mut ui, f) = setup();
    let t = tray(&mut ui, f);
    let chosen = log(&mut ui, t, "on_menu");
    TrayIcon::open_menu(&mut ui, t, Some((500, 500)));
    let m = *ui.roots().last().unwrap();
    // As setas pulam a divisória e o desligado, e dão a volta.
    key(&mut ui, m, Key::Down);
    key(&mut ui, m, Key::Down);
    key(&mut ui, m, Key::Enter);
    run(&mut ui, 0.05);
    assert_eq!(chosen.borrow().as_slice(), ["Sair"]);
    assert!(!ui.is_open(m), "escolher fecha o menu");
    // O Esc fecha sem escolher.
    TrayIcon::open_menu(&mut ui, t, Some((500, 500)));
    let m = *ui.roots().last().unwrap();
    key(&mut ui, m, Key::End);
    key(&mut ui, m, Key::Escape);
    run(&mut ui, 0.05);
    assert!(!ui.is_open(m), "o Esc fecha o menu");
    assert_eq!(chosen.borrow().len(), 1);
    // Os itens na acessibilidade, sem a divisória.
    TrayIcon::open_menu(&mut ui, t, Some((500, 500)));
    let m = *ui.roots().last().unwrap();
    let list = ui.children(m)[0];
    let items = ui.component(list).and_then(|c| c.accessible_items()).map(|a| a.access_items(&ui, list)).unwrap_or_default();
    let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Abrir", "Desligado", "Sair"]);
    assert!(items[1].disabled);
}

#[test]
fn notices_without_the_system_service_stack_and_wrap() {
    let (mut ui, f) = setup();
    let before = ui.children(f).len();
    aylis::controls::toast(&mut ui, "primeiro");
    aylis::controls::toast(&mut ui, &"um aviso bem comprido que não cabe numa linha só ".repeat(6));
    let toasts: Vec<ComponentId> = ui.children(f)[before..].to_vec();
    assert_eq!(toasts.len(), 2);
    let a = ui.bounds(toasts[0]).unwrap();
    let b = ui.bounds(toasts[1]).unwrap();
    assert!(b.y + b.height <= a.y, "o segundo fica acima do primeiro: {a:?} {b:?}");
    assert!(b.height > a.height, "o texto longo quebra em linhas: {} × {}", b.height, a.height);
}

#[test]
fn file_filters_skip_empty_parts_and_keep_the_extension_of_a_pattern() {
    let show = |f: &str| aylis::controls::parse_filter(f).into_iter().map(|(n, e)| format!("{n}:{}", e.join(","))).collect::<Vec<_>>().join(" / ");
    assert_eq!(show("A|*.a||B|*.b"), "A:a / B:b");
    assert_eq!(show("Texto|*.txt|"), "Texto:txt");
    assert_eq!(show("Relatório|rel_*.pdf"), "Relatório:pdf");
    assert_eq!(show("Imagens|*.png;*.jpg|Todos|*.*"), "Imagens:png,jpg / Todos:*");
    assert_eq!(show("Compactados|*.tar.gz"), "Compactados:tar.gz");
}

#[test]
fn local_storage_keeps_prefixes_apart_and_lists_any_key() {
    let (mut ui, f) = setup();
    let mut app = LocalStorage::default();
    app.prefix = "app".into();
    let app = ui.add(app, f);
    let mut app2 = LocalStorage::default();
    app2.prefix = "app2".into();
    let app2 = ui.add(app2, f);
    let s = |v: &str| PropValue::String(v.into());
    ui.invoke(app, "write", &[s("x"), s("1")]).unwrap();
    ui.invoke(app2, "write", &[s("y"), s("2")]).unwrap();
    assert_eq!(ui.invoke(app, "keys", &[]).unwrap(), PropValue::from(["x"]));
    ui.invoke(app, "clear", &[]).unwrap();
    assert_eq!(ui.invoke(app2, "read", &[s("y"), s("")]).unwrap(), s("2"), "o clear do app não apaga o app2");
    ui.invoke(app, "write", &[s("a;b"), s("1")]).unwrap();
    assert_eq!(ui.invoke(app, "keys", &[]).unwrap(), PropValue::from(["a;b"]), "a chave com ';' é uma só");
}

#[test]
fn a_record_list_with_broken_json_is_refused() {
    let (mut ui, f) = setup();
    let http = ui.create("HttpClient", Some(f)).unwrap();
    let r = ui.set_prop(http, "headers", r#"[{"name":"Authorization","value":"Bearer x""#);
    assert!(r.is_err(), "os cabeçalhos sumiam em silêncio: {r:?}");
    assert!(ui.set_prop(http, "headers", r#"[{"name":"Authorization","value":"Bearer x"}]"#).is_ok());
    assert!(ui.set_prop(http, "headers", "").is_ok());
}

#[test]
fn updater_versions() {
    use aylis::providers::update::{is_newer, parse_manifest, safe_relative, valid_version};
    assert!(!is_newer("1.2.0", "v1.3.0"), "a atual com 'v' contava como 0.0.0");
    assert!(is_newer("1.4.0", "v1.3.0"));
    assert!(valid_version("1.2.0") && valid_version("1.2.0-beta.2+5") && valid_version("10"));
    for bad in ["1.2.0 beta lixo", "v1.2.0", "1..2", "1.2.x", "1.2.0-", ""] {
        assert!(!valid_version(bad), "{bad:?}");
    }
    let h = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let manifest = format!(r#"{{"version":"1.2.0 beta lixo","url":"App.exe","sha256":"{h}"}}"#);
    assert!(parse_manifest(&manifest, "https://exemplo.com/app/update.json").is_err());
    for reserved in ["CON", "nul.txt", "plugins/COM1.dll", "x.", "LPT9"] {
        assert!(!safe_relative(reserved), "{reserved}");
    }
    assert!(safe_relative("plugins/console.dll") && safe_relative("COM10.txt"));
}

#[test]
fn the_updater_explains_what_is_missing() {
    let (mut ui, f) = setup();
    let u = ui.create("Updater", Some(f)).unwrap();
    let errors = log(&mut ui, u, "on_error");
    ui.invoke(u, "download", &[]).unwrap();
    assert!(errors.borrow()[0].contains("check"), "{:?}", errors.borrow());
    // Sem a versão atual (nem a do projeto), o check não roda.
    if aylis::core::providers::app_version().is_empty() && cfg!(windows) {
        ui.set_prop(u, "manifest_url", "https://exemplo.invalid/update.json").unwrap();
        ui.invoke(u, "check", &[]).unwrap();
        assert!(errors.borrow().last().unwrap().contains("current_version"), "{:?}", errors.borrow());
    }
}

#[test]
fn permissions_refuse_an_unknown_name_and_say_if_the_system_has_them() {
    let (mut ui, f) = setup();
    let p = ui.create("Permissions", Some(f)).unwrap();
    let r = ui.invoke(p, "request", &[PropValue::String("camara".into())]);
    assert!(r.is_err(), "um nome errado virava 'tudo liberado': {r:?}");
    assert!(!PermissionResult::default().all_granted(), "nenhuma resposta não é tudo liberado");
    assert_eq!(ui.invoke(p, "supported", &[]).unwrap(), PropValue::Bool(false), "sem o serviço, não há permissões para pedir");
}

#[test]
fn an_idle_app_link_does_not_wake_the_app_and_still_receives_links() {
    let (mut ui, f) = setup();
    let link = ui.create("AppLink", Some(f)).unwrap();
    let got = log(&mut ui, link, "on_link");
    run(&mut ui, 0.5);
    assert!(ui.next_wake().is_none(), "parado, o AppLink acordava a cada 0,25 s: {:?}", ui.next_wake());
    aylis::core::platform::push_incoming(aylis::core::platform::Incoming::Link("meuapp://x".into()));
    ui.process_posted();
    assert_eq!(got.borrow().as_slice(), ["meuapp://x"]);
}

#[test]
fn the_clipboard_takes_a_json_list_of_files_and_refuses_relative_paths() {
    let (mut ui, f) = setup();
    let c = ui.add(Clipboard::default(), f);
    let s = |v: &str| PropValue::String(v.into());
    let path = if cfg!(windows) { r"C:\dados\a;b.txt" } else { "/dados/a;b.txt" };
    let list = serde_json::to_string(&[path]).unwrap();
    ui.invoke(c, "copy_files", &[s(&list)]).unwrap();
    let pasted = aylis::core::clipboard::files(&mut ui);
    assert_eq!(pasted.len(), 1, "{pasted:?}");
    assert!(pasted[0].ends_with("a;b.txt"), "{pasted:?}");
    assert!(ui.invoke(c, "copy_files", &[s("b.txt")]).is_err(), "o relativo virava '/b.txt'");
}

#[test]
fn ole_numbers() {
    use aylis::core::platform::OleValue;
    use aylis::providers::ole::number;
    assert_eq!(number(&OleValue::Bool(true)).unwrap(), 1.0, "o -1 do VARIANT_TRUE não vaza");
    assert_eq!(number(&OleValue::String("1.234,56".into())).unwrap(), 1234.56);
    assert_eq!(number(&OleValue::String("1,234.56".into())).unwrap(), 1234.56);
    assert_eq!(number(&OleValue::String("2,5".into())).unwrap(), 2.5);
    assert!(number(&OleValue::String("abc".into())).is_err());
}

mod mcp {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use aylis::core::{EventArgs, Ui};
    use serde_json::{Value, json};

    const TOKEN: &str = "fedcba9876543210fedcba9876543210";

    fn call(ui: &mut Ui, port: u16, body: Value) -> Value {
        let text = body.to_string();
        let request = format!("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
        let client = std::thread::spawn(move || {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(request.as_bytes()).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        });
        while !client.is_finished() {
            ui.process_posted();
            std::thread::yield_now();
        }
        let out = client.join().unwrap();
        let body = out.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or_default();
        serde_json::from_str(body).unwrap_or(Value::Null)
    }

    #[test]
    fn the_server_checks_the_arguments_and_reports_broken_tools() {
        let mut ui = Ui::new();
        aylis::register_all(&mut ui);
        let layout = json!({ "aylis": 1, "root": { "class": "Form", "name": "frmMcp", "children": [
            { "class": "McpServer", "name": "mcpB", "token": TOKEN, "children": [
                { "class": "McpTool", "name": "t1", "tool_name": "soma", "params": "a: integer, b: integer" },
                { "class": "McpTool", "name": "t2", "tool_name": "soma", "params": "x: string" },
                { "class": "McpTool", "name": "t3", "tool_name": "ruim", "params": "a: inteirro" }]}]}});
        aylis::json::load_value(&mut ui, &layout, None).unwrap();
        let server = ui.find("mcpB").unwrap();
        let errors = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let e = errors.clone();
        ui.on(server, "on_error", move |_, _, args: &EventArgs| e.borrow_mut().push(args.text().unwrap_or_default().to_string()));
        let t1 = ui.find("t1").unwrap();
        let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let g = got.clone();
        ui.on(t1, "on_execute", move |ui, _, args| {
            g.borrow_mut().push(args.text().unwrap_or_default().to_string());
            aylis::mcp::McpTool::reply(ui, "ok");
        });
        ui.set_prop(server, "active", true).unwrap();
        let port: u16 = ui.get::<aylis::mcp::McpServer>(server).unwrap().url().trim_start_matches("http://127.0.0.1:").trim_end_matches("/mcp").parse().unwrap();
        let list = call(&mut ui, port, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(names.iter().filter(|n| **n == "soma").count(), 1, "o nome repetido aparecia duas vezes: {names:?}");
        assert!(errors.borrow().iter().any(|e| e.contains("ruim") && e.contains("inteirro")), "{:?}", errors.borrow());
        assert!(errors.borrow().iter().any(|e| e.contains("repetida")), "{:?}", errors.borrow());
        let tool_call = |args: Value| json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "soma", "arguments": args } });
        let r = call(&mut ui, port, tool_call(json!({ "a": 1 })));
        assert_eq!(r["result"]["isError"], true, "{r}");
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("'b'"), "{r}");
        let r = call(&mut ui, port, tool_call(json!({ "a": "não é número", "b": 2 })));
        assert_eq!(r["result"]["isError"], true, "{r}");
        assert!(got.borrow().is_empty(), "a chamada errada chegava ao on_execute: {:?}", got.borrow());
        let r = call(&mut ui, port, tool_call(json!({ "a": 1, "b": 2 })));
        assert_eq!(r["result"]["isError"], false, "{r}");
        assert_eq!(got.borrow().len(), 1);
        let r = call(&mut ui, port, json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "ruim", "arguments": {} } }));
        assert_eq!(r["result"]["isError"], true, "a ferramenta com params errado não roda: {r}");
    }
}

/// O menu da bandeja que o painel mostra (o Linux): os itens do `popup_menu` na ordem, com o
/// submenu recuado, e o item escolhido lá dispara o mesmo que no menu desenhado (o `on_click`
/// do `MenuItem`, o `auto_check` e o `on_menu`). A divisória e o título não disparam nada.
#[test]
fn the_tray_menu_shown_by_the_panel_chooses_like_the_drawn_one() {
    let (mut ui, f) = setup();
    let menu = ui.add(PopupMenu::default(), f);
    let item = |ui: &mut Ui, parent: ComponentId, text: &str| {
        let mut it = MenuItem::default();
        it.text = text.into();
        ui.add(it, parent)
    };
    let open = item(&mut ui, menu, "&Abrir");
    let _sep = item(&mut ui, menu, "-");
    let record = item(&mut ui, menu, "Gravar");
    let _screen = item(&mut ui, record, "Tela");
    let sound = item(&mut ui, record, "Com som");
    ui.get_mut::<MenuItem>(sound).unwrap().auto_check = true;
    let mut t = TrayIcon::default();
    t.popup_menu = Some(menu);
    let t = ui.add(t, f);
    let entries = ui.tray_menu(t);
    let shown: Vec<(&str, usize, bool)> = entries.iter().map(|e| (e.text.as_str(), e.depth, e.separator)).collect();
    assert_eq!(shown, [("Abrir", 0, false), ("-", 0, true), ("Gravar", 0, false), ("Tela", 1, false), ("Com som", 1, false)]);
    assert!(entries[2].header, "o item com submenu é título");
    let chosen = log(&mut ui, t, "on_menu");
    let clicked = log(&mut ui, open, "on_click");
    let pick = |ui: &mut Ui, index: usize| {
        ui.send_message(t, &TrayEvent { kind: TrayEventKind::MenuItem(index), screen: PointF::default(), scale: 1.0 });
        run(ui, 0.05);
    };
    pick(&mut ui, 0);
    assert_eq!(clicked.borrow().len(), 1);
    pick(&mut ui, 4);
    assert!(ui.get::<MenuItem>(sound).unwrap().checked, "o auto_check marca");
    pick(&mut ui, 1);
    pick(&mut ui, 2);
    pick(&mut ui, 99);
    assert_eq!(chosen.borrow().as_slice(), ["Abrir", "Com som"]);
}
