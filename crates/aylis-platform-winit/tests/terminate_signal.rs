//! O `SIGTERM` no Linux com a tela desenhando: o app roda o `on_session_end` e sai com o código
//! 0. Ele caía com SIGSEGV em parte das vezes: a thread do sinal chamava o `exit`, que limpava o
//! Mesa com a thread da tela ainda desenhando nele. Com a tela travada, o app sai mesmo assim,
//! depois do prazo.
//!
//! E o desligamento cancelado: o `on_session_end` roda de novo na próxima vez (ele ficava como já
//! avisado, e o app saía sem gravar). O logind é simulado num barramento só do teste (o
//! `dbus-daemon`).
//!
//! O teste reabre o próprio executável como o app a encerrar, vários por vez (a queda depende do
//! momento). Abre janelas de verdade, por isso fica fora da bateria do `test-all` e precisa de
//! uma sessão gráfica:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features gpu --test terminate_signal
//! ```

fn main() {
    #[cfg(target_os = "linux")]
    linux_main::run();
}

#[cfg(target_os = "linux")]
mod linux_main {
    use std::io::{BufRead, BufReader, Read};
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use aylis_controls::{ApplicationEvents, Form, Label};
    use aylis_core::{ComponentId, Ui};

    /// O que o filho faz enquanto espera o sinal (`draw` ou `freeze`).
    const CHILD: &str = "AYLIS_TERMINATE_CHILD";
    const ROUNDS: usize = 4;
    const AT_ONCE: usize = 6;

    /// Muda o texto a cada 10 ms: a tela está sempre desenhando.
    fn draw(ui: &mut Ui, label: ComponentId, n: i64) {
        let _ = ui.set_prop(label, "text", format!("Desenhando: {n}"));
        ui.set_timeout(10, move |ui| draw(ui, label, n + 1));
    }

    /// O app a encerrar: avisa na saída padrão quando já desenha e quando a sessão acaba.
    fn child(mode: &str) {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("aylis — SIGTERM", 800.0, 600.0));
        let label = ui.add(Label::new("Desenhando"), form);
        let app = ui.add(ApplicationEvents::default(), form);
        ui.on(app, "on_session_end", |_, _, _| println!("session_end"));
        draw(&mut ui, label, 0);
        let freeze = mode == "freeze";
        ui.set_timeout(1500, move |_| {
            println!("ready");
            if freeze {
                std::thread::sleep(Duration::from_secs(60));
            }
        });
        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        println!("left_loop");
    }

    /// Abre um filho, manda o `SIGTERM` e devolve como ele saiu: o código (ou o sinal), o que
    /// ele escreveu depois do sinal e quanto levou.
    fn terminate_one(mode: &str, delay: Duration) -> (Result<i32, i32>, String, Duration) {
        let exe = std::env::current_exe().expect("o executável do teste");
        let mut child = Command::new(exe).env(CHILD, mode).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("o filho");
        let mut out = BufReader::new(child.stdout.take().expect("a saída do filho"));
        let mut line = String::new();
        out.read_line(&mut line).expect("o aviso do filho");
        assert_eq!(line.trim(), "ready", "o app não abriu a janela (precisa de uma sessão gráfica)");
        std::thread::sleep(delay);
        let sent = Instant::now();
        let killed = Command::new("kill").args(["-TERM", &child.id().to_string()]).status().expect("o kill");
        assert!(killed.success());
        let status = loop {
            if let Some(status) = child.try_wait().expect("a espera do filho") {
                break status;
            }
            if sent.elapsed() > Duration::from_secs(20) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("o app ({mode}) não saiu em 20 s");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let took = sent.elapsed();
        let mut rest = String::new();
        let _ = out.read_to_string(&mut rest);
        (status.code().ok_or(status.signal().unwrap_or(0)), rest, took)
    }

    /// O gerenciador do logind, só com o pedido de segurar o desligamento.
    struct Logind;

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Logind {
        fn inhibit(&self, _what: &str, _who: &str, _why: &str, _mode: &str) -> zbus::zvariant::OwnedFd {
            std::os::fd::OwnedFd::from(std::fs::File::open("/dev/null").expect("o /dev/null")).into()
        }
    }

    /// O desligamento que começa, é cancelado, começa de novo, é cancelado, e por fim o
    /// `SIGTERM`: o `on_session_end` roda nas três vezes.
    fn cancelled_shutdown() {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("o dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().expect("a saída do dbus-daemon")).read_line(&mut address).expect("o endereço do barramento");
        let address = address.trim();
        let logind = zbus::blocking::connection::Builder::address(address)
            .and_then(|b| b.serve_at("/org/freedesktop/login1", Logind))
            .and_then(|b| b.name("org.freedesktop.login1"))
            .and_then(|b| b.build())
            .expect("o logind simulado");
        let prepare = |starting: bool| {
            logind
                .emit_signal(None::<&str>, "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "PrepareForShutdown", &starting)
                .expect("o sinal");
            // O app atende numa thread própria.
            std::thread::sleep(Duration::from_millis(400));
        };

        let exe = std::env::current_exe().expect("o executável do teste");
        let mut app = Command::new(exe)
            .env(CHILD, "draw")
            .env("DBUS_SYSTEM_BUS_ADDRESS", address)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("o filho");
        let mut out = BufReader::new(app.stdout.take().expect("a saída do filho"));
        let mut line = String::new();
        out.read_line(&mut line).expect("o aviso do filho");
        assert_eq!(line.trim(), "ready");
        for _ in 0..2 {
            prepare(true);
            prepare(false);
        }
        let killed = Command::new("kill").args(["-TERM", &app.id().to_string()]).status().expect("o kill");
        assert!(killed.success());
        let mut said = String::new();
        let _ = out.read_to_string(&mut said);
        let status = app.wait().expect("a espera do filho");
        let _ = daemon.kill();
        let _ = daemon.wait();
        assert_eq!(said.lines().collect::<Vec<_>>(), ["session_end", "session_end", "session_end", "left_loop"], "o fim da sessão depois do cancelado");
        assert_eq!(status.code(), Some(0));
        println!("terminate_signal: ok (o desligamento cancelado duas vezes)");
    }

    pub fn run() {
        if let Ok(mode) = std::env::var(CHILD) {
            return child(&mode);
        }
        cancelled_shutdown();
        // A tela travada, ao lado das outras: sai no prazo, sem o `on_session_end`.
        let frozen = std::thread::spawn(|| terminate_one("freeze", Duration::ZERO));
        let mut failures = Vec::new();
        let mut slowest = Duration::ZERO;
        for round in 0..ROUNDS {
            let all: Vec<_> = (0..AT_ONCE)
                // Momentos diferentes do quadro.
                .map(|i| std::thread::spawn(move || terminate_one("draw", Duration::from_millis((round * 5 + i * 3) as u64))))
                .collect();
            for one in all {
                let (exit, said, took) = one.join().expect("um encerramento");
                slowest = slowest.max(took);
                let events = said.lines().collect::<Vec<_>>();
                if exit != Ok(0) || events != ["session_end", "left_loop"] {
                    failures.push(format!("{exit:?} {events:?}"));
                }
            }
        }
        let (exit, said, took) = frozen.join().expect("o app travado");
        assert!(failures.is_empty(), "{} de {} encerramentos com erro: {failures:?}", failures.len(), ROUNDS * AT_ONCE);
        assert_eq!((exit, said.as_str()), (Ok(0), ""), "o app travado sai pelo prazo");
        assert!(took >= Duration::from_secs(4), "o app travado teve o prazo dele: {took:?}");
        println!("terminate_signal: ok ({} encerramentos, o mais demorado em {slowest:?}; travado, em {took:?})", ROUNDS * AT_ONCE);
    }
}
