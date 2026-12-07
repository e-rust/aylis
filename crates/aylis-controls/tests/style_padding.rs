//! O `padding` do estilo de um contêiner no tema (`Panel.<nome>`) vale no layout dos filhos
//! quando o form não põe o dele; com a propriedade, vale a do form.

use aylis_controls::*;
use aylis_core::*;

#[test]
fn the_theme_style_padding_lays_out_the_children_when_the_form_sets_none() {
    let mut ui = Ui::new();
    ui.theme_mut().set_style("Panel.caixa", Style::new(StyleProps::new().padding(Bounds::new(10.0, 6.0, 10.0, 6.0))));
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    let panel = ui.add(Panel::default(), form);
    ui.control_mut(panel).unwrap().set_rect(0.0, 0.0, 200.0, 100.0).set_style("caixa");
    let child = ui.add(Panel::default(), panel);
    ui.control_mut(child).unwrap().set_align(Align::Client);
    ui.update_layout();
    assert_eq!(ui.control(child).unwrap().bounds(), RectF::new(10.0, 6.0, 180.0, 88.0), "o padding do estilo");

    // O form manda: com a propriedade (mesmo zero), vale a dele.
    ui.set_prop(panel, "padding", Bounds::new(2.0, 2.0, 2.0, 2.0)).unwrap();
    ui.update_layout();
    assert_eq!(ui.control(child).unwrap().bounds(), RectF::new(2.0, 2.0, 196.0, 96.0));
    ui.set_prop(panel, "padding", Bounds::ZERO).unwrap();
    ui.update_layout();
    assert_eq!(ui.control(child).unwrap().bounds(), RectF::new(0.0, 0.0, 200.0, 100.0));

    // O `auto_size` do contêiner conta o padding do estilo.
    let auto = ui.add(Panel::default(), form);
    ui.control_mut(auto).unwrap().set_rect(0.0, 120.0, 200.0, 10.0).set_style("caixa").set_auto_size(true);
    let inner = ui.add(Panel::default(), auto);
    ui.control_mut(inner).unwrap().set_align(Align::Top).set_height(30.0);
    ui.update_layout();
    assert_eq!(ui.control(auto).unwrap().height(), 42.0, "30 do filho e 6 + 6 do estilo");
}
