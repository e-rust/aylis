//! A janela minimizada com algo marcado para pintar não gasta processador (Windows, 24/12): o
//! laço pedia um quadro que a minimizada não desenha, a marca continuava, e o pedido se repetia
//! sem fim (um núcleo inteiro). Confere a barra própria e a do Windows, com um pedido de layout e
//! com pedidos seguidos de um controle, e que a volta mostra o que mudou.
//!
//! Abre janelas de verdade, por isso fica fora da bateria do `test-all`:
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test minimized_sleeps
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::cell::RefCell;
    use std::rc::Rc;

    use aylis_controls::{Form, Label};
    use aylis_core::{Ui, WindowCommand};
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    /// Os milissegundos de processador desta thread (a da tela).
    fn cpu_ms() -> f64 {
        let mut t = [FILETIME::default(); 4];
        let [created, exited, kernel, user] = &mut t;
        // SAFETY: os quatro ponteiros são de estruturas locais; o identificador é o da própria
        // thread e não precisa ser fechado.
        unsafe { GetThreadTimes(GetCurrentThread(), created, exited, kernel, user) }.expect("o tempo da thread");
        [t[2], t[3]].iter().map(|f| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0).sum()
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let main = ui.add_root(Form::new("aylis — minimizada em repouso", 500.0, 300.0));
        ui.set_prop(main, "border_style", "custom").unwrap();
        let label = ui.add(Label::new("antes"), main);
        let native = ui.add_root(Form::new("aylis — minimizada com a barra do Windows", 500.0, 300.0));
        ui.add(Label::new("a outra janela"), native);

        let failures: Rc<RefCell<Vec<String>>> = Rc::default();
        let state = Rc::new(RefCell::new((0.0, None)));
        ui.set_timeout(300, move |ui| ui.show(native).unwrap());
        ui.set_timeout(1200, move |ui| {
            for form in [main, native] {
                ui.window_command(form, WindowCommand::Minimize);
            }
        });
        // Tudo marcado (o `invalidate`), por um segundo.
        let s = state.clone();
        ui.set_timeout(2000, move |ui| {
            ui.set_prop(label, "text", "depois").unwrap();
            ui.invalidate();
            *s.borrow_mut() = (cpu_ms(), ui.last_frame());
        });
        let (s, f) = (state.clone(), failures.clone());
        ui.set_timeout(3000, move |ui| {
            let used = cpu_ms() - s.borrow().0;
            println!("um pedido, minimizada: {used:.0} ms de processador em 1 s");
            if used > 200.0 {
                f.borrow_mut().push(format!("minimizada, um pedido de pintura gastou {used:.0} ms em 1 s"));
            }
            s.borrow_mut().0 = cpu_ms();
            // Um medidor que não para: um pedido a cada 20 ms.
            for n in 0..50 {
                ui.set_timeout(n * 20, move |ui| {
                    ui.set_prop(label, "text", format!("nível {n}").as_str()).unwrap();
                });
            }
        });
        let (s, f) = (state.clone(), failures.clone());
        ui.set_timeout(4200, move |ui| {
            let used = cpu_ms() - s.borrow().0;
            println!("50 pedidos, minimizada: {used:.0} ms de processador em 1,2 s");
            if used > 250.0 {
                f.borrow_mut().push(format!("minimizada, 50 pedidos gastaram {used:.0} ms em 1,2 s"));
            }
            if ui.last_frame() != s.borrow().1 {
                f.borrow_mut().push("minimizada, uma janela pintou".into());
            }
            if !ui.forms_to_paint(&[main, native]).contains(&main) {
                f.borrow_mut().push("o que mudou com a janela minimizada se perdeu".into());
            }
            ui.window_command(main, WindowCommand::Restore);
        });
        let (s, f) = (state.clone(), failures.clone());
        ui.set_timeout(5200, move |ui| {
            if ui.last_frame() == s.borrow().1 || ui.forms_to_paint(&[main, native]).contains(&main) {
                f.borrow_mut().push("na volta, o que mudou não foi pintado".into());
            }
            ui.request_close();
        });
        aylis_platform_winit::run(ui, main).expect("o laço da janela");
        let failures = failures.borrow();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        println!("minimized_sleeps: ok");
    }
}
