//! O foco, o teclado e o desligado em todas as classes registradas (tema N2 da auditoria de
//! 10/12), como o teste de cores: cada classe é montada num form, recebe o foco e é desligada
//! (pelo `set_prop` e direto no `ControlBase`); o foco tem de sair dela e as teclas não podem
//! mudar nada nela. A pintura desligada tem de diferir da ligada.
//!
//! Os que tratam tecla e nunca recebem o foco só aparecem numa lista (com `--nocapture`): o
//! foco de cada um é das sessões por lote.

use std::cell::Cell;
use std::rc::Rc;

use aylis::controls::Form;
use aylis::core::*;

/// Grava o desenho como texto, com a opacidade de cada camada.
#[derive(Default)]
struct Ops(Vec<String>);

impl Canvas for Ops {
    fn save(&mut self) {
        self.0.push("save".into());
    }
    fn restore(&mut self) {
        self.0.push("restore".into());
    }
    fn translate(&mut self, x: f32, y: f32) {
        self.0.push(format!("translate {x} {y}"));
    }
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, o: f32) {
        self.0.push(format!("layer {o}"));
    }
    fn fill_rect(&mut self, r: RectF, rad: f32, b: &Brush) {
        self.0.push(format!("fill_rect {r:?} {rad} {b:?}"));
    }
    fn stroke_rect(&mut self, r: RectF, rad: f32, s: &Stroke) {
        self.0.push(format!("stroke_rect {r:?} {rad} {s:?}"));
    }
    fn fill_ellipse(&mut self, r: RectF, b: &Brush) {
        self.0.push(format!("fill_ellipse {r:?} {b:?}"));
    }
    fn stroke_ellipse(&mut self, r: RectF, s: &Stroke) {
        self.0.push(format!("stroke_ellipse {r:?} {s:?}"));
    }
    fn fill_path(&mut self, _: &Path, b: &Brush) {
        self.0.push(format!("fill_path {b:?}"));
    }
    fn stroke_path(&mut self, _: &Path, s: &Stroke) {
        self.0.push(format!("stroke_path {s:?}"));
    }
    fn draw_line(&mut self, a: PointF, b: PointF, s: &Stroke) {
        self.0.push(format!("line {a:?} {b:?} {s:?}"));
    }
    fn draw_text(&mut self, text: &str, r: RectF, st: &TextStyle) {
        self.0.push(format!("text {text:?} {r:?} {:?}", st.color));
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn draw_image(&mut self, _: &Image, src: RectF, dest: RectF, o: f32) {
        self.0.push(format!("image {src:?} {dest:?} {o}"));
    }
}

/// O desenho de `id` depois das transições do tema.
fn drawing(ui: &mut Ui, id: ComponentId) -> Vec<String> {
    for _ in 0..3 {
        ui.layout();
        ui.paint(id, &mut Ops::default());
        ui.advance(2.0);
    }
    let mut ops = Ops::default();
    ui.paint(id, &mut ops);
    ops.0
}

/// As propriedades de `id` (menos as de evento), para ver se uma tecla mudou alguma.
fn props(ui: &Ui, id: ComponentId) -> Vec<(String, String)> {
    ui.prop_infos(id)
        .into_iter()
        .filter(|p| p.kind != PropKind::Event)
        .map(|p| (p.name.to_string(), format!("{:?}", ui.get_prop(id, p.name))))
        .collect()
}

/// Conta todos os eventos que o componente dispara.
fn count_events(ui: &mut Ui, id: ComponentId) -> Rc<Cell<usize>> {
    let n = Rc::new(Cell::new(0));
    // Sem os do foco: sair do controle desligado é o esperado.
    for p in ui.prop_infos(id).into_iter().filter(|p| p.kind == PropKind::Event && !matches!(p.name, "on_enter" | "on_exit")) {
        let c = n.clone();
        ui.on(id, p.name, move |_, _, _| c.set(c.get() + 1));
    }
    n
}

const KEYS: [Key; 12] = [Key::Space, Key::Enter, Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Delete, Key::Backspace];

fn type_keys(ui: &mut Ui, form: ComponentId) {
    for k in KEYS {
        ui.key_down(form, KeyEvent { key: k.clone(), ..Default::default() });
        ui.key_up(form, KeyEvent { key: k, ..Default::default() });
        ui.process_events();
    }
    ui.text_input(form, "a");
    ui.process_events();
}

/// Trata alguma das teclas, entregue direto (sem o foco)?
fn handles_keys(ui: &mut Ui, id: ComponentId) -> bool {
    let before = props(ui, id);
    let events = count_events(ui, id);
    let handled = KEYS.iter().chain([&Key::Escape, &Key::Tab]).any(|k| {
        let event = KeyEvent { key: k.clone(), ..Default::default() };
        ui.with_component(id, |c, ctx| {
            c.key_down(ctx, &event);
            ctx.handled()
        })
        .unwrap_or(false)
    });
    handled || events.get() > 0 || props(ui, id) != before
}

#[test]
fn every_class_loses_the_focus_and_the_keys_when_disabled() {
    let mut ui = Ui::new();
    aylis::register_all(&mut ui);
    let form = ui.add_root(Form::new("foco", 900.0, 700.0));
    let _ = ui.show(form);
    let names: Vec<&'static str> = ui.registry().iter().map(|c| c.name).collect();
    let (mut problems, mut unfocused, mut same_paint, mut interactive) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for name in names {
        let Ok(id) = ui.create(name, Some(form)) else { continue };
        let Some(cb) = ui.control_mut(id) else {
            ui.free(id);
            continue;
        };
        cb.set_rect(10.0, 10.0, 300.0, 160.0);
        for (k, v) in [("text", PropValue::String("Texto".into())), ("caption", "Texto".into()), ("items", PropValue::from(["A", "B", "C"])), ("value", PropValue::Float(50.0))] {
            let _ = ui.set_prop(id, k, v);
        }
        // O próximo focável: para onde o foco vai.
        let next = ui.create("Edit", Some(form)).unwrap();
        ui.control_mut(next).unwrap().set_rect(10.0, 400.0, 200.0, 30.0);
        ui.layout();

        let on = drawing(&mut ui, id);
        let _ = ui.set_prop(id, "enabled", false);
        let off = drawing(&mut ui, id);
        let _ = ui.set_prop(id, "enabled", true);
        if !on.is_empty() && on == off {
            same_paint.push(name);
        }

        if ui.set_focus(id) {
            // Pelo `set_prop`.
            let _ = ui.set_prop(id, "enabled", false);
            if ui.focused(form) == Some(id) {
                problems.push(format!("{name}: desligado pelo set_prop, continua com o foco"));
            }
            let (before, events) = (props(&ui, id), count_events(&mut ui, id));
            type_keys(&mut ui, form);
            if props(&ui, id) != before || events.get() > 0 {
                problems.push(format!("{name}: desligado (set_prop), as teclas ainda agem nele"));
            }
            // Direto no `ControlBase`, sem aviso: a tecla confere na hora.
            let _ = ui.set_prop(id, "enabled", true);
            if ui.set_focus(id) {
                ui.control_mut(id).unwrap().set_enabled(false);
                let fired = events.get();
                // A primeira tecla acha o desligado: é engolida e leva o foco adiante (a saída
                // do foco recolhe a seleção do campo, por isso a foto vem depois dela).
                ui.key_down(form, KeyEvent { key: Key::Space, ..Default::default() });
                ui.process_events();
                let before = props(&ui, id);
                type_keys(&mut ui, form);
                let after = props(&ui, id);
                if after != before || events.get() > fired {
                    let changed: Vec<String> = after.iter().filter(|p| !before.contains(p)).map(|(n, v)| format!("{n}={v}")).collect();
                    problems.push(format!("{name}: desligado direto no ControlBase, as teclas ainda agem nele ({} eventos; {})", events.get() - fired, changed.join(", ")));
                }
                if ui.focused(form) == Some(id) {
                    problems.push(format!("{name}: desligado direto no ControlBase, a tecla não tirou o foco"));
                }
            }
        } else if handles_keys(&mut ui, id) {
            unfocused.push(name);
        } else {
            // Sem tecla e sem foco, mas de mexer (valor, escolha): o teclado não alcança. O
            // `on_click` fica de fora: todo controle tem.
            let events: Vec<&'static str> = ui
                .prop_infos(id)
                .into_iter()
                .filter(|p| p.kind == PropKind::Event)
                .map(|p| p.name)
                .filter(|n| matches!(*n, "on_change" | "on_select" | "on_seek" | "on_item_click" | "on_tab_change" | "on_files"))
                .collect();
            if !events.is_empty() {
                interactive.push(format!("{name} ({})", events.join(", ")));
            }
        }
        ui.free(next);
        ui.free(id);
        ui.clear_focus(form);
    }
    println!("Tratam tecla e não recebem o foco ({}):\n{}", unfocused.len(), unfocused.join("\n"));
    println!("\nSem tecla e sem foco, com evento de uso ({}):\n{}", interactive.len(), interactive.join("\n"));
    assert!(same_paint.is_empty(), "desligados pintam igual aos ligados: {same_paint:?}");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
