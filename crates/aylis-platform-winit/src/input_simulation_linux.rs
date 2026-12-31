//! No X11, a extensão XTEST. No Wayland, o portal `org.freedesktop.portal.RemoteDesktop`, com a
//! tela (`ScreenCast`) na mesma sessão: é por ela que o portal aceita a posição absoluta do mouse.
//! O usuário permite na tela, e o portal devolve uma ficha (`restore_token`) para não perguntar de
//! novo; ela fica na pasta do estado do app, só para o usuário. Sem o portal (o wlroots não o
//! tem), o erro: o XTEST do XWayland só alcança as janelas X.

use aylis_core::PointerButton;
use aylis_core::input_simulation::SimulatedInput;

pub(super) enum System {
    X(x::X),
    Portal(portal::Portal),
}

impl super::Backend for System {
    fn open() -> Result<Self, String> {
        if crate::desktop::x11::wayland_desktop() { portal::Portal::open().map(System::Portal) } else { x::X::open().map(System::X) }
    }

    fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
        match self {
            System::X(x) => x.send(events),
            System::Portal(p) => p.send(events),
        }
    }

    fn closed(&self) -> bool {
        matches!(self, System::Portal(p) if p.closed())
    }
}

/// O keysym de um caractere (`X11/keysymdef.h`): o Latin-1 é o próprio código, e o resto do
/// Unicode, o código com o bit 24.
fn keysym(c: char) -> Option<u32> {
    match c {
        '\n' => Some(0xFF0D),
        '\t' => Some(0xFF09),
        ' '..='~' | '\u{A0}'..='\u{FF}' => Some(c as u32),
        c if c.is_control() => None,
        c => Some(0x0100_0000 | c as u32),
    }
}

mod x {
    use std::os::raw::{c_int, c_ulong};

    use x11_dl::xlib::{Display, Xlib};
    use x11_dl::xtest::Xf86vmode;

    use super::{PointerButton, SimulatedInput, keysym};

    /// Uma conexão própria, só desta thread.
    pub(super) struct X {
        lib: Xlib,
        test: Xf86vmode,
        display: *mut Display,
        wheel: super::super::WheelSteps,
        /// Uma tecla sem símbolo nenhum, para o caractere que o layout não tem.
        spare: Option<u8>,
        shift: u8,
    }

    /// O programa em foco relê o mapa do teclado antes de a tecla emprestada chegar.
    const REMAP_WAIT: std::time::Duration = std::time::Duration::from_millis(12);

    impl X {
        pub(super) fn open() -> Result<Self, String> {
            let none = || aylis_core::messages::t("O teclado e o mouse não podem ser simulados neste sistema.");
            let lib = Xlib::open().map_err(|_| none())?;
            let test = Xf86vmode::open().map_err(|_| none())?;
            // SAFETY: a conexão é aberta aqui, conferida, e só esta thread a usa até o `drop`.
            unsafe {
                (lib.XInitThreads)();
                let display = (lib.XOpenDisplay)(std::ptr::null());
                if display.is_null() {
                    return Err(none());
                }
                crate::x_errors::own(&lib, display);
                let (mut a, mut b, mut c, mut d) = (0, 0, 0, 0);
                if (test.XTestQueryExtension)(display, &mut a, &mut b, &mut c, &mut d) == 0 {
                    (lib.XCloseDisplay)(display);
                    return Err(none());
                }
                let shift = (lib.XKeysymToKeycode)(display, 0xFFE1);
                let spare = spare_key(&lib, display);
                Ok(X { lib, test, display, wheel: Default::default(), spare, shift })
            }
        }

        pub(super) fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
            let mut result = Ok(());
            for event in events {
                if let Err(e) = self.one(event) {
                    result = Err(e);
                }
            }
            // SAFETY: a conexão está aberta.
            unsafe { (self.lib.XFlush)(self.display) };
            result
        }

        fn one(&mut self, event: &SimulatedInput) -> Result<(), String> {
            // SAFETY: a conexão está aberta e é só desta thread; a tela -1 é a do mouse.
            unsafe {
                match event {
                    SimulatedInput::Move { x, y } => {
                        (self.test.XTestFakeMotionEvent)(self.display, -1, *x, *y, 0);
                    }
                    SimulatedInput::MoveBy { dx, dy } => {
                        (self.test.XTestFakeRelativeMotionEvent)(self.display, -1, *dx, *dy, 0);
                    }
                    SimulatedInput::Button { button, down } => {
                        (self.test.XTestFakeButtonEvent)(self.display, button_number(*button), c_int::from(*down), 0);
                    }
                    SimulatedInput::Wheel { x, y } => {
                        // No X, a roda são botões: 4 e 5 (cima e baixo), 6 e 7 (esquerda e direita).
                        let (sx, sy) = self.wheel.add(*x, *y);
                        for (steps, back, forward) in [(sy, 4, 5), (sx, 6, 7)] {
                            let button = if steps < 0 { back } else { forward };
                            for _ in 0..steps.abs() {
                                (self.test.XTestFakeButtonEvent)(self.display, button, 1, 0);
                                (self.test.XTestFakeButtonEvent)(self.display, button, 0, 0);
                            }
                        }
                    }
                    SimulatedInput::Key { code, down } => {
                        // O código do X é o do evdev mais 8.
                        let native = super::super::native_code(*code).ok_or_else(|| super::super::unknown_key(*code))?;
                        (self.test.XTestFakeKeyEvent)(self.display, native + 8, c_int::from(*down), 0);
                    }
                    SimulatedInput::NativeKey { code, down } => {
                        (self.test.XTestFakeKeyEvent)(self.display, code + 8, c_int::from(*down), 0);
                    }
                    SimulatedInput::Text(text) => text.chars().for_each(|c| self.char(c)),
                }
            }
            Ok(())
        }

        /// Um caractere: a tecla do layout que o escreve (com o Shift, se preciso) ou a emprestada.
        fn char(&mut self, c: char) {
            let Some(sym) = keysym(c).map(c_ulong::from) else { return };
            // SAFETY: a conexão está aberta; o estado é nosso.
            unsafe {
                let mut state: x11_dl::xlib::XkbStateRec = std::mem::zeroed();
                (self.lib.XkbGetState)(self.display, 0x100, &mut state);
                let group = c_int::from(state.group);
                // O Caps Lock ligado troca a letra (o bit do `LockMask`).
                let caps = state.locked_mods & 2 != 0 && c.is_alphabetic();
                let code = (self.lib.XKeysymToKeycode)(self.display, sym);
                let level = (0..2).find(|&l| code != 0 && (self.lib.XkbKeycodeToKeysym)(self.display, code, group, l) == sym);
                if let Some(level) = level {
                    self.tap(code, (level == 1) != caps);
                    return;
                }
                let Some(spare) = self.spare else { return };
                self.remap(spare, sym);
                self.tap(spare, false);
                (self.lib.XSync)(self.display, 0);
                std::thread::sleep(REMAP_WAIT);
                self.remap(spare, 0);
            }
        }

        /// SAFETY: a conexão tem de estar aberta.
        unsafe fn tap(&self, code: u8, shift: bool) {
            // SAFETY: como acima.
            unsafe {
                let key = |code: u8, down: c_int| (self.test.XTestFakeKeyEvent)(self.display, code.into(), down, 0);
                if shift {
                    key(self.shift, 1);
                }
                key(code, 1);
                key(code, 0);
                if shift {
                    key(self.shift, 0);
                }
            }
        }

        /// SAFETY: a conexão tem de estar aberta.
        unsafe fn remap(&self, code: u8, sym: c_ulong) {
            let mut syms = [sym, sym];
            // SAFETY: a lista tem os dois símbolos ditos, de uma tecla só.
            unsafe {
                (self.lib.XChangeKeyboardMapping)(self.display, code.into(), 2, syms.as_mut_ptr(), 1);
                (self.lib.XSync)(self.display, 0);
            }
            std::thread::sleep(REMAP_WAIT);
        }
    }

    impl Drop for X {
        fn drop(&mut self) {
            // SAFETY: aberta no `open`, e ninguém mais a usa.
            unsafe {
                (self.lib.XSync)(self.display, 0);
                (self.lib.XCloseDisplay)(self.display);
            }
        }
    }

    fn button_number(button: PointerButton) -> u32 {
        match button {
            PointerButton::Primary => 1,
            PointerButton::Middle => 2,
            PointerButton::Secondary => 3,
            PointerButton::Back => 8,
            PointerButton::Forward => 9,
        }
    }

    /// A última tecla do teclado sem símbolo em nenhum nível.
    ///
    /// SAFETY: a conexão tem de estar aberta.
    unsafe fn spare_key(lib: &Xlib, display: *mut Display) -> Option<u8> {
        // SAFETY: a tabela vem com `per * count` símbolos e é solta aqui.
        unsafe {
            let (mut first, mut last, mut per) = (0, 0, 0);
            (lib.XDisplayKeycodes)(display, &mut first, &mut last);
            let count = last - first + 1;
            let table = (lib.XGetKeyboardMapping)(display, first as u8, count, &mut per);
            if table.is_null() || per <= 0 {
                return None;
            }
            let syms = std::slice::from_raw_parts(table, (per * count) as usize);
            let free = syms.chunks(per as usize).rposition(|k| k.iter().all(|&s| s == 0)).map(|i| (first + i as c_int) as u8);
            (lib.XFree)(table.cast());
            free
        }
    }
}

mod portal {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{DynamicType, ObjectPath, OwnedObjectPath, OwnedValue, Value};

    use super::{PointerButton, SimulatedInput, keysym};
    use crate::keyboard_layout_linux::Layout;
    use crate::global_hotkey::portal::{request_path, response, subscribe, token};

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
    const CAST: &str = "org.freedesktop.portal.ScreenCast";
    /// Teclado (1) e mouse (2).
    const DEVICES: u32 = 3;
    /// Guardar a permissão até o usuário tirar.
    const PERSIST: u32 = 2;

    type Options<'a> = HashMap<&'a str, Value<'a>>;

    /// Um monitor da sessão: o nó do fluxo, onde fica e o tamanho.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Stream {
        node: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    }

    pub(super) struct Portal {
        remote: Proxy<'static>,
        session: OwnedObjectPath,
        streams: Vec<Stream>,
        wheel: super::super::WheelSteps,
        layout: Option<Layout>,
        closed: Arc<AtomicBool>,
    }

    impl Portal {
        pub(super) fn open() -> Result<Self, String> {
            let missing = |_| aylis_core::messages::t("O teclado e o mouse não podem ser simulados neste sistema.");
            let conn = Connection::session().map_err(missing)?;
            let remote = Proxy::new(&conn, DESTINATION, PATH, REMOTE).map_err(missing)?;
            let cast = Proxy::new(&conn, DESTINATION, PATH, CAST).map_err(missing)?;
            // Sem o portal, a versão não existe: a mensagem é a do sistema sem o recurso.
            remote.get_property::<u32>("version").map_err(missing)?;

            let session_token = token();
            let results = request(&conn, |t| {
                let options: Options = HashMap::from([("handle_token", Value::from(t)), ("session_handle_token", Value::from(session_token.as_str()))]);
                call(&remote, "CreateSession", &(options,))
            })?;
            let session = match results.get("session_handle").map(|v| &**v) {
                Some(Value::Str(s)) => OwnedObjectPath::try_from(s.as_str()).map_err(|e| e.to_string())?,
                Some(Value::ObjectPath(p)) => p.clone().into(),
                _ => return Err(aylis_core::messages::t("o portal não respondeu")),
            };
            let closed = watch_closed(&conn, &session)?;
            let saved = read_token();
            request(&conn, |t| {
                let mut options: Options = HashMap::from([("handle_token", Value::from(t)), ("types", Value::from(DEVICES)), ("persist_mode", Value::from(PERSIST))]);
                if let Some(saved) = &saved {
                    options.insert("restore_token", Value::from(saved.as_str()));
                }
                call(&remote, "SelectDevices", &(&session, options))
            })?;
            // A tela, para o mouse absoluto (monitores, mais de um). O portal que não a dá na
            // mesma sessão segue só com o movimento relativo.
            let screens = request(&conn, |t| {
                let options: Options = HashMap::from([("handle_token", Value::from(t)), ("types", Value::from(1u32)), ("multiple", Value::from(true))]);
                call(&cast, "SelectSources", &(&session, options))
            });
            if let Err(e) = screens {
                aylis_core::stderr_line!("aylis: InputSimulator: o portal não deu a tela, sem posição absoluta do mouse ({e})");
            }
            // A pergunta ao usuário.
            let results = request(&conn, |t| {
                let options: Options = HashMap::from([("handle_token", Value::from(t))]);
                call(&remote, "Start", &(&session, "", options))
            })
            .map_err(|_| aylis_core::messages::t("O sistema não permitiu simular o teclado e o mouse."))?;
            if let Some(Value::Str(new)) = results.get("restore_token").map(|v| &**v) {
                save_token(new);
            }
            Ok(Portal { remote, session, streams: streams(&results), wheel: Default::default(), layout: None, closed })
        }

        pub(super) fn closed(&self) -> bool {
            self.closed.load(Ordering::Acquire)
        }

        pub(super) fn send(&mut self, events: &[SimulatedInput]) -> Result<(), String> {
            let mut result = Ok(());
            for event in events {
                if let Err(e) = self.one(event) {
                    result = Err(e);
                }
            }
            result
        }

        fn notify(&self, method: &str, body: &(impl zbus::export::serde::Serialize + DynamicType)) -> Result<(), String> {
            self.remote.call_method(method, body).map(|_| ()).map_err(|e| e.to_string())
        }

        fn one(&mut self, event: &SimulatedInput) -> Result<(), String> {
            let none = || Options::new();
            let session = &self.session;
            match event {
                SimulatedInput::Move { x, y } => {
                    let Some((node, sx, sy)) = locate(&self.streams, *x, *y) else {
                        return Err(aylis_core::messages::t("O sistema não deu a posição da tela: o mouse só se move a partir de onde está."));
                    };
                    self.notify("NotifyPointerMotionAbsolute", &(session, none(), node, sx, sy))
                }
                SimulatedInput::MoveBy { dx, dy } => self.notify("NotifyPointerMotion", &(session, none(), f64::from(*dx), f64::from(*dy))),
                SimulatedInput::Button { button, down } => self.notify("NotifyPointerButton", &(session, none(), button_code(*button), u32::from(*down))),
                SimulatedInput::Wheel { x, y } => {
                    let (sx, sy) = self.wheel.add(*x, *y);
                    // Eixo 0: vertical (positivo para baixo); 1: horizontal.
                    for (axis, steps) in [(0u32, sy), (1, sx)] {
                        if steps != 0 {
                            self.notify("NotifyPointerAxisDiscrete", &(session, none(), axis, steps))?;
                        }
                    }
                    Ok(())
                }
                SimulatedInput::Key { code, down } => {
                    let native = super::super::native_code(*code).ok_or_else(|| super::super::unknown_key(*code))?;
                    self.notify("NotifyKeyboardKeycode", &(session, none(), native as i32, u32::from(*down)))
                }
                SimulatedInput::NativeKey { code, down } => self.notify("NotifyKeyboardKeycode", &(session, none(), *code as i32, u32::from(*down))),
                SimulatedInput::Text(text) => {
                    // O layout pode ter mudado desde o último texto.
                    self.layout = Layout::current(self.layout.take());
                    let mut missing = String::new();
                    for c in text.chars() {
                        let own = keysym(c);
                        let symbols = match &self.layout {
                            Some(layout) => layout.symbols(c),
                            None => own.as_ref().map(std::slice::from_ref),
                        };
                        let Some(symbols) = symbols else {
                            // O de controle (o `keysym` não o tem) sai calado, como nos outros sistemas.
                            if own.is_some() && !missing.contains(c) {
                                missing.push(c);
                            }
                            continue;
                        };
                        for &sym in symbols {
                            self.notify("NotifyKeyboardKeysym", &(&self.session, none(), sym as i32, 1u32))?;
                            self.notify("NotifyKeyboardKeysym", &(&self.session, none(), sym as i32, 0u32))?;
                        }
                    }
                    if missing.is_empty() { Ok(()) } else { Err(aylis_core::messages::tf("O layout do teclado não escreve: {0}", &[&missing])) }
                }
            }
        }
    }

    impl Drop for Portal {
        fn drop(&mut self) {
            if let Ok(session) = Proxy::new(self.remote.connection(), DESTINATION, self.session.as_str(), "org.freedesktop.portal.Session") {
                let _ = session.call_method("Close", &());
            }
        }
    }

    fn call(proxy: &Proxy<'_>, method: &str, body: &(impl zbus::export::serde::Serialize + DynamicType)) -> Result<OwnedObjectPath, String> {
        proxy.call(method, body).map_err(|e| e.to_string())
    }

    /// Um pedido ao portal: assina a resposta antes de pedir e a espera.
    fn request(conn: &Connection, ask: impl FnOnce(&str) -> Result<OwnedObjectPath, String>) -> Result<HashMap<String, OwnedValue>, String> {
        let token = token();
        let sender = conn.unique_name().ok_or("a conexão do D-Bus sem nome")?.to_string();
        let signals = subscribe(conn, &token)?;
        let path = ask(&token)?;
        response(conn, signals, &request_path(&sender, &token), &path)
    }

    /// Os monitores que o portal deu (`streams`: `a(ua{sv})`).
    fn streams(results: &HashMap<String, OwnedValue>) -> Vec<Stream> {
        let Some(Value::Array(list)) = results.get("streams").map(|v| &**v) else { return Vec::new() };
        let mut out = Vec::new();
        for item in list.iter() {
            let Value::Structure(s) = item else { continue };
            let [Value::U32(node), Value::Dict(props)] = s.fields() else { continue };
            let pair = |key: &str| props.get::<_, (i32, i32)>(&key).ok().flatten();
            let (x, y) = pair("position").unwrap_or((0, 0));
            let Some((w, h)) = pair("size") else { continue };
            out.push(Stream { node: *node, x, y, w, h });
        }
        out
    }

    /// O monitor de um ponto da área de trabalho e o ponto dentro dele; fora de todos, o mais
    /// perto do primeiro.
    fn locate(streams: &[Stream], x: i32, y: i32) -> Option<(u32, f64, f64)> {
        let inside = |s: &&Stream| (s.x..s.x + s.w).contains(&x) && (s.y..s.y + s.h).contains(&y);
        let s = streams.iter().find(inside).or_else(|| streams.first())?;
        let at = |v: i32, start: i32, size: i32| f64::from((v - start).clamp(0, (size - 1).max(0)));
        Some((s.node, at(x, s.x, s.w), at(y, s.y, s.h)))
    }

    /// Os códigos do evdev (`BTN_LEFT`...).
    fn button_code(button: PointerButton) -> i32 {
        match button {
            PointerButton::Primary => 0x110,
            PointerButton::Secondary => 0x111,
            PointerButton::Middle => 0x112,
            PointerButton::Back => 0x113,
            PointerButton::Forward => 0x114,
        }
    }

    /// O sistema encerrou a sessão (o usuário parou, a tela bloqueou).
    fn watch_closed(conn: &Connection, session: &OwnedObjectPath) -> Result<Arc<AtomicBool>, String> {
        let path: ObjectPath<'static> = session.clone().into_inner();
        let proxy = Proxy::new(conn, DESTINATION, path, "org.freedesktop.portal.Session").map_err(|e| e.to_string())?;
        let mut signals = proxy.receive_signal("Closed").map_err(|e| e.to_string())?;
        let closed = Arc::new(AtomicBool::new(false));
        let flag = closed.clone();
        std::thread::Builder::new()
            .name("aylis-input-closed".into())
            .spawn(move || {
                if signals.next().is_some() {
                    flag.store(true, Ordering::Release);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(closed)
    }

    fn token_file() -> Option<std::path::PathBuf> {
        Some(crate::storage::app_state_dir()?.join("input-simulation.token"))
    }

    fn read_token() -> Option<String> {
        let text = std::fs::read_to_string(token_file()?).ok()?;
        Some(text.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// A ficha vale por um uso: a nova substitui a anterior. Só o usuário a lê.
    fn save_token(token: &str) {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let Some(path) = token_file() else { return };
        let _ = std::fs::remove_file(&path);
        if let Ok(mut file) = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
            let _ = file.write_all(token.as_bytes());
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_point_goes_to_its_monitor() {
            let streams = [Stream { node: 7, x: 0, y: 0, w: 1920, h: 1080 }, Stream { node: 9, x: 1920, y: 100, w: 1280, h: 1024 }];
            assert_eq!(locate(&streams, 10, 20), Some((7, 10.0, 20.0)));
            assert_eq!(locate(&streams, 1920, 100), Some((9, 0.0, 0.0)));
            // Fora de todos: a borda do primeiro.
            assert_eq!(locate(&streams, -50, 5000), Some((7, 0.0, 1079.0)));
            assert_eq!(locate(&[], 1, 1), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_become_keysyms() {
        assert_eq!(keysym('a'), Some(0x61));
        assert_eq!(keysym('ç'), Some(0xE7));
        assert_eq!(keysym('€'), Some(0x0100_20AC));
        assert_eq!(keysym('\n'), Some(0xFF0D));
        assert_eq!(keysym('\r'), None);
    }

    /// No X11 de verdade (o XWayland do WSL serve): o mouse vai aonde se manda, e o texto não
    /// derruba nada. Mexe no mouse da sessão.
    #[test]
    #[ignore = "precisa de um servidor X e mexe no mouse dele"]
    fn the_x11_mouse_goes_where_it_is_told() {
        let mut x = x::X::open().unwrap();
        x.send(&[SimulatedInput::Move { x: 321, y: 123 }]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(crate::desktop::x11::with(|lib, display| {
            let (mut root, mut child, mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0, 0, 0);
            // SAFETY: a conexão está aberta e os destinos são nossos.
            unsafe { (lib.XQueryPointer)(display, (lib.XDefaultRootWindow)(display), &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask) };
            (rx, ry)
        }), Some((321, 123)));
        x.send(&[SimulatedInput::Text("aç€".into())]).unwrap();
    }
}
