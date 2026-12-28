//! O custo de criar e de liberar uma linha rica de uma `VirtualList` conforme o tamanho do app
//! (um chat com muitas conversas abertas, cada uma com a sua lista). O custo tem de seguir o
//! tamanho da linha, e não o do app: as colunas de 5 mil e de 38 mil componentes vivos têm de
//! ficar parecidas. Sem janela.
//!
//! ```text
//! cargo run --release -p aylis-controls --example large_app_rows
//! ```

use std::time::Instant;

use aylis_controls::VirtualList;
use aylis_core::*;

/// As peças de uma linha: grupos de painel, rótulos, botão e campo, alguns com nome.
fn template(ui: &mut Ui, list: ComponentId, pieces: usize) {
    let row = ui.create("Panel", Some(list)).unwrap();
    ui.set_prop(row, "height", 80.0).unwrap();
    let mut made = 1;
    let mut group = 0;
    while made + 6 <= pieces {
        let panel = ui.create("Panel", Some(row)).unwrap();
        ui.control_mut(panel).unwrap().set_rect((group % 10) as f32 * 120.0, (group / 10) as f32 * 16.0, 118.0, 15.0);
        ui.set_name(panel, &format!("pnl{group}")).unwrap();
        for (k, class) in ["Label", "Label", "Button", "Icon", "Edit"].iter().enumerate() {
            let c = ui.create(class, Some(panel)).unwrap();
            ui.control_mut(c).unwrap().set_rect(k as f32 * 22.0, 0.0, 20.0, 14.0);
            if k == 0 {
                ui.set_name(c, &format!("lbl{group}")).unwrap();
            }
        }
        made += 6;
        group += 1;
    }
}

fn conversation(ui: &mut Ui, index: usize, count: i64) -> (ComponentId, ComponentId) {
    let form = ui.create("Form", None).unwrap();
    ui.set_name(form, &format!("frm{index}")).unwrap();
    ui.control_mut(form).unwrap().set_rect(0.0, 0.0, 1280.0, 800.0);
    let list = ui.create("VirtualList", Some(form)).unwrap();
    ui.set_prop(list, "align", "client").unwrap();
    template(ui, list, 300);
    ui.set_prop(list, "item_height", 80.0).unwrap();
    ui.set_prop(list, "item_count", count).unwrap();
    ui.update_layout();
    ui.process_events();
    (form, list)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    println!("{:>8} {:>12} {:>14} {:>14} {:>16}", "vivos", "criar (ms)", "1a liberação", "as seguintes", "conversa (ms)");
    for forms in [1usize, 11] {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let renderer = aylis_skia::SkiaRenderer::new();
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        for f in 0..forms {
            conversation(&mut ui, f, 12);
        }
        let alive = ui.components().count();
        let (mut create, mut free, mut again, mut whole) = (vec![], vec![], vec![], vec![]);
        for round in 0..5 {
            let (form, list) = conversation(&mut ui, 1000 + round, 1);
            for n in 2..=8i64 {
                let t = Instant::now();
                ui.set_prop(list, "item_count", n).unwrap();
                ui.update_layout();
                ui.process_events();
                create.push(ms(t));
            }
            // A primeira liberação depois de criar algo, e as seguintes (os índices já prontos).
            for index in [7usize, 6, 5] {
                let row = VirtualList::item(&ui, list, index).unwrap();
                let t = Instant::now();
                ui.free(row);
                if index == 7 { free.push(ms(t)) } else { again.push(ms(t)) }
            }
            let t = Instant::now();
            ui.free(form);
            whole.push(ms(t));
        }
        println!("{alive:>8} {:>12.2} {:>14.2} {:>14.2} {:>16.2}", median(create), median(free), median(again), median(whole));
    }
}
