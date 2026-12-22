//! Escondido na bandeja, o laço dorme e continua vivo: o único form, com um `TrayIcon`, é
//! escondido em 1 s; um timer de 500 ms conta as voltas enquanto ele está escondido, e em 4 s
//! o form volta. Em 5 s imprime as voltas contadas escondido e a CPU gasta no tempo escondido
//! (no Linux), e fecha. No Wayland o form escondido fica sem janela, e o laço parava os timers
//! e a bandeja e girava a 100% de CPU (o app nunca fechava).
//!
//! ```text
//! cargo run -p aylis-platform-winit --example hidden_tray --features cpu,tray
//! ```

use aylis_controls::*;
use aylis_core::*;
use std::cell::Cell;
use std::rc::Rc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("aylis — escondido na bandeja", 360.0, 160.0));
    let mut tray = TrayIcon::default();
    tray.hint = "aylis — escondido".into();
    let tray = ui.add(tray, form);
    ui.on(tray, "on_click", move |ui, _, _| {
        println!("clique na bandeja");
        ui.window_command(form, WindowCommand::Show);
    });

    let hidden = Rc::new(Cell::new(false));
    let ticks = Rc::new(Cell::new(0u32));
    let cpu_at_hide = Rc::new(Cell::new(0.0f64));
    let timer = ui.add(Timer::new(500), form);
    let (h, t) = (hidden.clone(), ticks.clone());
    ui.on(timer, "on_timer", move |_, _, _| {
        if h.get() {
            t.set(t.get() + 1);
        }
    });
    let (h, c) = (hidden.clone(), cpu_at_hide.clone());
    ui.set_timeout(1000, move |ui| {
        h.set(true);
        c.set(cpu_seconds());
        ui.window_command(form, WindowCommand::Hide);
    });
    let (h, c, t) = (hidden.clone(), cpu_at_hide.clone(), ticks.clone());
    ui.set_timeout(4000, move |ui| {
        h.set(false);
        println!("escondido: {} voltas do timer, {:.2} s de CPU em 3 s", t.get(), cpu_seconds() - c.get());
        ui.window_command(form, WindowCommand::Show);
    });
    ui.set_timeout(5000, |ui| ui.request_close());
    aylis_platform_winit::run(ui, form)
}

/// A CPU gasta pelo processo até agora (no Linux, do `/proc/self/stat`; 0 nos outros).
fn cpu_seconds() -> f64 {
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else { return 0.0 };
    // Depois do nome do processo (entre parênteses), o utime e o stime são o 12º e o 13º campo.
    let rest = stat.rsplit_once(')').map_or("", |(_, r)| r);
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let ticks: f64 = [11, 12].iter().filter_map(|&i| fields.get(i)?.parse::<f64>().ok()).sum();
    ticks / 100.0
}
