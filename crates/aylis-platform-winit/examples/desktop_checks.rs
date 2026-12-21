//! A conferência dos recursos de janela e de sistema: um cenário por vez, que escreve no console
//! o que aconteceu (para conferir na tela ou com o mouse e o teclado simulados).
//!
//! ```text
//! cargo run -p aylis-platform-winit --example desktop_checks -- <cenário>
//! ```
//!
//! - `topmost` (item 6): um form `topmost` com `no_activate`, no canto; escreve
//!   `on_topmost_lost` com quem cobriu quando outra janela sempre por cima passa à frente (o
//!   Gerenciador de Tarefas com "Sempre visível", o cenário `cover`) e volta ao topo 1 s depois
//!   (`UpdateLevel`), menos quando quem cobriu é o shell do Windows (`system`: o "^" da bandeja,
//!   o Iniciar, a central de notificações). Aos 2 s, o
//!   `place` (pixels físicos, no monitor 0, sem o foco) e o lugar que ficou;
//! - `cover`: outra janela sempre por cima, que ativa e cobre o canto (para o `topmost`);
//! - `border` (item 7): tela cheia sem moldura com `border_color: none`; aos 2 s tira a imagem do
//!   monitor e escreve a cor da borda de cima e a do meio (iguais: sem a linha de 1 px);
//!   `border system` e `border red` comparam com a borda do sistema e com uma vermelha;
//! - `single` (item 9): a instância única (`user`); a segunda abertura (`... single a b`) entrega
//!   os argumentos à primeira, que escreve `on_second_instance`, e sai;
//! - `monitors` (item 10): o `device` e o `device_path` de cada monitor;
//! - `capture` (item 11): a miniatura de cada monitor (320 de largura) e a cor média; sem o
//!   `allow_screen_capture`, o erro (`capture off`);
//! - `cursor` (itens 13 e 16): a cada 1 s (até 10 s), o mouse na tela e o form sob ele;
//! - `keys` (itens 14 e 32): duas janelas; cada tecla escreve o Caps Lock, o Num Lock, o form em
//!   que chegou (`KeyEvent.form`) e o `ui.active_form()`;
//! - `grab` (24/11): o `KeyboardCapture` ligado (com o Alt+F4) e o cursor de imagem (uma mira de
//!   32 × 32 com o ponto no meio) no form; cada tecla escreve o nome, a física e as três travas,
//!   e o `on_capture_change` quando o teclado é preso e solto (troque de janela com o mouse);
//!   aos 2 s e a cada 5 s, o `ui.lock_keys()` fora de um evento;
//! - `tray` (item 18, com `--features tray`): o clique direito no ícone escreve `on_context`; o
//!   primeiro é recusado, o segundo abre; aos 3 s o `open_menu` abre por código no mouse;
//! - `tray_id [uid] [guid]` (25/11, com `--features tray`): dois ícones, um com o `tray_uid`
//!   (padrão 1) e outro com o `guid`; aos 2 s trocam a dica e o indicador, aos 4 s o do GUID
//!   sai e aos 6 s o do número;
//! - `transparency` (item 21): os "Efeitos de transparência" agora e cada mudança (desligue e
//!   ligue em Configurações → Personalização → Cores).
//! - `logout [refuse]`: sair da conta (`on_session_ending`, que recusa com `refuse`, e
//!   `on_session_end`); no Linux, também o `kill -TERM <pid>`.
//! - `session`: a sessão agora (bloqueada, conectada) e cada mudança (`on_session_change`):
//!   bloqueie com Win+L e volte, ou feche a janela do RDP sem sair e reconecte;
//! - `quiet [nome]`: a instância única com o nome de trava dado (padrão
//!   `aylis-desktop-checks-quiet`) e a segunda abertura calada: a segunda sai sem entregar nada
//!   e sem trazer a primeira; aos 5 s a primeira solta a trava (`release_single_instance`), e
//!   a próxima abertura passa a ser a primeira;
//! - `login [on|off]`: liga ou desliga o início com o sistema (`start_with_login`) e escreve o
//!   estado; sem argumento, só o estado.
//! - `system [atalho]` (19/12): o atalho global (`GlobalHotkey`, padrão Ctrl+Alt+F9) com o
//!   `on_press` e o `on_error`, o estado da sessão e cada mudança, os aparelhos
//!   (`ApplicationEvents.on_devices_change`), os monitores (`Screen.on_change`) e o fim da
//!   sessão (`on_session_end`): aperte o atalho com outro programa em foco, bloqueie a tela,
//!   ligue um fone ou um pendrive, mude a resolução.

use aylis_core::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let scenario = args.get(1).cloned().unwrap_or_else(|| "cursor".into());
    if scenario == "single" && !aylis_platform_winit::claim_single_instance(SingleInstance::User, "dev.aylis.desktop-checks") {
        println!("outra instância recebeu os argumentos; esta sai");
        return Ok(());
    }
    let lock_name = args.get(2).cloned().unwrap_or_else(|| "aylis-desktop-checks-quiet".into());
    if scenario == "quiet" && !aylis_platform_winit::claim_single_instance_with(SingleInstance::User, "dev.aylis.desktop-checks", &lock_name, SecondInstance::Quiet) {
        println!("a trava {lock_name} está com outra abertura; esta sai calada");
        return Ok(());
    }
    aylis_platform_winit::set_app_identity("dev.aylis.desktop-checks", "desktop_checks");
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.create("Form", None)?;
    ui.set_name(form, "frmChecks")?;
    ui.set_prop(form, "caption", format!("desktop_checks {scenario}"))?;
    ui.set_prop(form, "width", 640.0)?;
    ui.set_prop(form, "height", 400.0)?;
    let label = ui.create("Label", Some(form))?;
    ui.set_prop(label, "align", "top")?;
    ui.set_prop(label, "height", 40.0)?;
    ui.set_prop(label, "text", format!("cenário: {scenario}"))?;
    let say = |text: String| {
        println!("{text}");
        let _ = std::io::Write::flush(&mut std::io::stdout());
    };
    let screen = ui.create("Screen", Some(form))?;
    match scenario.as_str() {
        "topmost" => {
            ui.set_prop(form, "topmost", true)?;
            ui.set_prop(form, "width", 360.0)?;
            ui.set_prop(form, "height", 160.0)?;
            let settings = ui.create("WindowSettings", Some(form))?;
            ui.set_prop(settings, "no_activate", true)?;
            ui.on(form, "on_topmost_lost", move |ui, f, args| {
                // Quem cobriu: o shell do Windows (o "^" da bandeja, o Iniciar) não é tirado da
                // frente; outro programa sempre por cima, sim.
                let by = <aylis_controls::TopmostLost as aylis_core::EventValue>::from_args(args).unwrap_or_default();
                say(format!("on_topmost_lost: process {:?} window_class {:?} title {:?} system {}", by.process, by.window_class, by.title, by.system));
                if by.system {
                    return;
                }
                ui.set_timeout(1000, move |ui| {
                    ui.window_command(f, WindowCommand::UpdateLevel);
                    say("UpdateLevel".into());
                });
            });
            ui.set_timeout(2000, move |ui| {
                let _ = ui.invoke(form, "place", &[0.into(), 40.into(), 60.into(), 900.into(), 300.into(), false.into()]);
                ui.set_timeout(500, move |ui| {
                    let p = ui.window_placement(form).unwrap_or_default();
                    say(format!("place: x {} y {} {}x{}", p.x, p.y, p.width, p.height));
                });
            });
        }
        // Outra janela sempre por cima, que ativa e cobre o lugar do `topmost` (o outro processo).
        "cover" => {
            ui.set_prop(form, "topmost", true)?;
            ui.set_timeout(300, move |ui| {
                let _ = ui.invoke(form, "place", &[0.into(), 0.into(), 0.into(), 1200.into(), 500.into(), true.into()]);
                say("cover: por cima".into());
            });
        }
        "border" => {
            let variant = args.get(2).cloned().unwrap_or_default();
            // `custom`: a barra própria (a janela mantém a moldura de redimensionar do sistema).
            let style = if args.iter().any(|a| a == "custom") { "custom" } else { "none" };
            ui.set_prop(form, "border_style", style)?;
            ui.set_prop(form, "fill", Color::rgb(0x20, 0x60, 0x20))?;
            let settings = ui.create("WindowSettings", Some(form))?;
            let border = match variant.as_str() {
                "system" => PropValue::Null,
                "red" => PropValue::Color(Color::rgb(255, 0, 0)),
                _ => PropValue::String("none".into()),
            };
            ui.set_prop(settings, "border_color", border)?;
            ui.set_allow_screen_capture(true);
            // `window`: numa janela comum (a borda em volta dela); sem: em tela cheia.
            let windowed = args.get(3).is_some_and(|a| a == "window");
            if !windowed {
                ui.set_timeout(300, move |ui| ui.window_command(form, WindowCommand::SetFullscreen(true)));
            }
            ui.set_timeout(2500, move |ui| {
                let monitor = ui.form_monitor(form).unwrap_or(0);
                let p = ui.window_placement(form).unwrap_or_default();
                let origin = ui.monitors().get(monitor).map_or((0, 0), |m| (m.x, m.y));
                ui.capture_monitor(monitor, 0, move |_, result| match result {
                    Ok(image) => {
                        let at = |x: i32, y: i32| pixel(&image, (x - origin.0).max(0) as u32, (y - origin.1).max(0) as u32);
                        let (w, h) = image_size(&image);
                        if windowed {
                            let (left, top) = (p.x, p.y);
                            say(format!("janela em {left},{top}: em volta {:?} {:?} {:?}", at(left + p.width as i32 / 2, top - 1), at(left + p.width as i32 / 2, top), at(left + p.width as i32 / 2, top + 1)));
                        } else {
                            say(format!("borda de cima {:?}, esquerda {:?}, meio {:?}", at(w as i32 / 2, 0), at(0, h as i32 / 2), at(w as i32 / 2, h as i32 / 2)));
                        }
                    }
                    Err(e) => say(format!("captura: {e}")),
                });
            });
        }
        "single" => {
            let events = ui.create("ApplicationEvents", Some(form))?;
            ui.on(events, "on_second_instance", move |ui, _, args| {
                say(format!("on_second_instance: {:?} (exatos: {:?})", args, ui.second_instance_args()));
            });
        }
        "monitors" => {
            ui.set_timeout(500, move |ui| {
                for (i, m) in ui.monitors().iter().enumerate() {
                    say(format!("{i}: {} · {} · {}", m.name, m.device, m.device_path));
                }
                let json = ui.invoke(screen, "monitor", &[0.into()]).unwrap_or_default().to_str().unwrap_or_default().to_string();
                say(format!("Screen.monitor(0): {}", &json[..json.find("\"modes\"").unwrap_or(json.len())]));
            });
        }
        "capture" => {
            let off = args.get(2).is_some_and(|a| a == "off");
            ui.set_allow_screen_capture(!off);
            ui.on(screen, "on_capture", move |_, _, args| {
                let EventArgs::Text(json) = args else { return };
                say(format!("on_capture: {}", &json[..json.len().min(120)]));
            });
            ui.set_timeout(500, move |ui| {
                for i in 0..ui.monitors().len() {
                    ui.capture_monitor(i, 320, move |_, result| match result {
                        Ok(image) => {
                            let (w, h) = image_size(&image);
                            say(format!("monitor {i}: {w}x{h}, cor média {:?}", average(&image)));
                        }
                        Err(e) => say(format!("monitor {i}: {e}")),
                    });
                }
                let _ = ui.invoke(screen, "capture_monitor", &[0.into(), 160.into()]);
            });
        }
        "cursor" => {
            for s in 1..=10u64 {
                ui.set_timeout(s * 1000, move |ui| {
                    let at = ui.cursor_position();
                    let over = at.and_then(|c| ui.form_at_screen(c.x, c.y)).and_then(|f| ui.name(f).map(str::to_string));
                    let json = ui.invoke(screen, "cursor_position", &[]).unwrap_or_default();
                    say(format!("{s}: {at:?} sobre {over:?} · Screen {json:?}"));
                });
            }
        }
        "keys" => {
            let other = ui.create("Form", None)?;
            ui.set_name(other, "frmOutra")?;
            ui.set_prop(other, "caption", "desktop_checks outra")?;
            ui.set_prop(other, "width", 400.0)?;
            ui.set_prop(other, "height", 200.0)?;
            let events = ui.create("ApplicationEvents", Some(form))?;
            ui.on(events, "on_key_down", move |ui, _, args| {
                let EventArgs::Key(k) = args else { return };
                let name = |f: Option<ComponentId>| f.and_then(|f| ui.name(f).map(str::to_string));
                say(format!(
                    "{:?} (física {}, scancode 0x{:X}): caps {} num {} · form {:?} · ativo {:?}",
                    k.key,
                    k.code.name(),
                    k.scancode,
                    k.modifiers.caps_lock,
                    k.modifiers.num_lock,
                    name(k.form),
                    name(ui.active_form())
                ));
            });
            ui.set_timeout(200, move |ui| {
                let _ = ui.show(other);
            });
        }
        "grab" => {
            let capture = ui.create("KeyboardCapture", Some(form))?;
            ui.on(capture, "on_capture_change", move |_, _, args| say(format!("on_capture_change: {args:?}")));
            ui.set_prop(capture, "alt_f4", true)?;
            ui.set_prop(capture, "active", true)?;
            say(format!("available: {:?}", ui.get_prop(capture, "available")));
            // A mira: branca com o contorno preto, o ponto de clique no meio.
            let mut rgba = vec![0u8; 32 * 32 * 4];
            for i in 0..32usize {
                for (x, y) in [(i, 15), (i, 16), (15, i), (16, i)] {
                    rgba[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
                for (x, y) in [(i, 14), (i, 17), (14, i), (17, i)] {
                    if rgba[(y * 32 + x) * 4 + 3] == 0 {
                        rgba[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].copy_from_slice(&[0, 0, 0, 255]);
                    }
                }
            }
            ui.set_cursor_image(form, &Image::rgba(32, 32, rgba), 16, 16)?;
            let events = ui.create("ApplicationEvents", Some(form))?;
            for event in ["on_key_down", "on_key_up"] {
                ui.on(events, event, move |_, _, args| {
                    let EventArgs::Key(k) = args else { return };
                    let m = k.modifiers;
                    say(format!(
                        "{event} {:?} (física {}): caps {} num {} scroll {} · alt {} ctrl {} meta {}",
                        k.key,
                        k.code.name(),
                        m.caps_lock,
                        m.num_lock,
                        m.scroll_lock,
                        m.alt,
                        m.ctrl,
                        m.meta
                    ));
                });
            }
            for s in (2..=60u64).step_by(5) {
                ui.set_timeout(s * 1000, move |ui| say(format!("{s} s: lock_keys {:?}", ui.lock_keys())));
            }
        }
        "tray" => {
            let tray = ui.create("TrayIcon", Some(form))?;
            ui.set_prop(tray, "hint", "desktop_checks")?;
            ui.set_prop(tray, "menu_items", r#"[{"text": "Abrir"}, {"separator": true}, {"text": "Sair"}]"#)?;
            let count = std::rc::Rc::new(std::cell::Cell::new(0));
            ui.on(tray, "on_context", move |ui, _, args| {
                count.set(count.get() + 1);
                say(format!("on_context {}: {args:?}", count.get()));
                if count.get() == 1 {
                    ui.refuse("recusado no primeiro");
                }
            });
            ui.on(tray, "on_menu", move |_, _, args| say(format!("on_menu: {args:?}")));
            ui.set_timeout(3000, move |ui| {
                let _ = ui.invoke(tray, "open_menu", &[(-1).into(), (-1).into()]);
                say("open_menu".into());
            });
        }
        // A identidade fixa dos ícones: um com o `tray_uid` e outro com o `guid` (os dados na
        // linha de comando; vazio = sem); aos 2 s trocam a dica e o indicador, aos 4 s o do GUID
        // sai e aos 6 s o do número também.
        "tray_id" => {
            let uid: u32 = args.get(2).and_then(|t| t.parse().ok()).unwrap_or(1);
            let guid = args.get(3).cloned().unwrap_or_else(|| "{6B1C3F5A-2D4E-4F60-8A9B-0C1D2E3F4A5B}".into());
            let by_uid = ui.create("TrayIcon", Some(form))?;
            ui.set_prop(by_uid, "hint", format!("desktop_checks uid {uid}"))?;
            ui.set_prop(by_uid, "tray_uid", uid as i64)?;
            let by_guid = ui.create("TrayIcon", Some(form))?;
            ui.set_prop(by_guid, "hint", "desktop_checks guid")?;
            ui.set_prop(by_guid, "guid", guid.clone())?;
            say(format!("tray_id: uid {uid} e guid {guid}"));
            ui.set_timeout(2000, move |ui| {
                let _ = ui.set_prop(by_uid, "hint", format!("desktop_checks uid {uid} trocado"));
                let _ = ui.set_prop(by_uid, "badge", "3");
                let _ = ui.set_prop(by_guid, "hint", "desktop_checks guid trocado");
                let _ = ui.set_prop(by_guid, "badge", "•");
                say("trocados".into());
            });
            ui.set_timeout(4000, move |ui| {
                let _ = ui.free(by_guid);
                say("guid removido".into());
            });
            ui.set_timeout(6000, move |ui| {
                let _ = ui.free(by_uid);
                say("uid removido".into());
            });
        }
        "transparency" => {
            say(format!("agora: {}", ui.system_transparency()));
            ui.on(screen, "on_transparency_change", move |ui, _, args| say(format!("on_transparency_change: {args:?} (agora {})", ui.system_transparency())));
        }
        "system" => {
            let shortcut = args.get(2).cloned().unwrap_or_else(|| "Ctrl+Alt+F9".into());
            let hotkey = ui.create("GlobalHotkey", Some(form))?;
            ui.on(hotkey, "on_press", move |_, _, _| say("on_press".into()));
            ui.on(hotkey, "on_error", move |_, _, args| say(format!("on_error: {args:?}")));
            ui.set_prop(hotkey, "shortcut", shortcut.clone())?;
            ui.set_prop(hotkey, "enabled", true)?;
            say(format!("atalho {shortcut}; sessão: bloqueada {}, conectada {}", ui.session_locked(), ui.session_connected()));
            ui.on(screen, "on_session_change", move |ui, _, _| say(format!("on_session_change: bloqueada {}, conectada {}", ui.session_locked(), ui.session_connected())));
            ui.on(screen, "on_change", move |ui, _, _| say(format!("Screen.on_change: {} monitores", ui.monitors().len())));
            let events = ui.create("ApplicationEvents", Some(form))?;
            ui.on(events, "on_devices_change", move |_, _, _| say("on_devices_change".into()));
            ui.on(events, "on_session_end", move |_, _, _| say("on_session_end".into()));
        }
        "logout" => {
            // Sair da conta (no Linux, o gerenciador de sessão do GNOME e o `SIGTERM`): com
            // `refuse`, o `on_session_ending` recusa.
            let refuse = args.get(2).is_some_and(|a| a == "refuse");
            let events = ui.create("ApplicationEvents", Some(form))?;
            ui.on(events, "on_session_ending", move |ui, _, _| {
                say("on_session_ending".into());
                if refuse {
                    ui.refuse("Gravação em andamento");
                }
            });
            ui.on(events, "on_session_end", move |_, _, _| say("on_session_end".into()));
            say(format!("esperando sair da conta (pid {})", std::process::id()));
        }
        "session" => {
            say(format!("agora: bloqueada {}, conectada {}", ui.session_locked(), ui.session_connected()));
            ui.on(screen, "on_session_change", move |ui, _, _| say(format!("on_session_change: bloqueada {}, conectada {}", ui.session_locked(), ui.session_connected())));
        }
        "quiet" => {
            say(format!("primeira com a trava {lock_name}; solta em 5 s"));
            ui.set_timeout(5000, move |ui| {
                ui.release_single_instance();
                say("trava solta: a próxima abertura é a primeira".into());
            });
        }
        "login" => {
            // Com a janela aberta: os serviços da plataforma entram no `run`.
            let choice = args.get(2).cloned().unwrap_or_default();
            ui.set_timeout(300, move |ui| {
                if choice == "on" || choice == "off" {
                    match ui.set_start_with_login(choice == "on") {
                        Ok(()) => say(format!("gravado: {choice}")),
                        Err(e) => say(format!("erro: {e}")),
                    }
                }
                say(format!("start_with_login: {}", ui.start_with_login()));
            });
        }
        other => say(format!("cenário desconhecido: {other}")),
    }
    aylis_platform_winit::run(ui, form)?;
    Ok(())
}

fn image_size(image: &Image) -> (u32, u32) {
    match image.source() {
        image::ImageSource::Rgba { width, height, .. } => (*width, *height),
        _ => (0, 0),
    }
}

fn pixel(image: &Image, x: u32, y: u32) -> Option<[u8; 3]> {
    let image::ImageSource::Rgba { width, height, pixels } = image.source() else { return None };
    (x < *width && y < *height).then(|| {
        let i = (y as usize * *width as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    })
}

fn average(image: &Image) -> [u8; 3] {
    let image::ImageSource::Rgba { pixels, .. } = image.source() else { return [0; 3] };
    let n = (pixels.len() / 4).max(1) as u64;
    let mut sum = [0u64; 3];
    for px in pixels.chunks_exact(4) {
        for c in 0..3 {
            sum[c] += u64::from(px[c]);
        }
    }
    [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8]
}
