//! A faixa declarada no `properties!`: `min`/`max` cortam (ou recusam) no `set_prop`, NaN e
//! infinito são recusados, o índice e o valor entre duas propriedades saem cortados na leitura.

use aylis_core::*;

#[derive(Default)]
struct Shape {
    base: ControlBase,
    sides: i64,
    level: f64,
    strict: f32,
    items: String,
    item_index: i64,
    min: f64,
    max: f64,
    value: f64,
    free: f64,
}

impl Shape {
    fn item_count(&self) -> usize {
        self.items.split(';').filter(|s| !s.is_empty()).count()
    }
}

impl Component for Shape {
    fn class_name(&self) -> &'static str {
        "Shape"
    }
    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }
    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        sides: i64 [min(3.0), max(1000.0)] => "Appearance",
        level: f64 [min(0.0), max(1.0)] => "Data",
        strict: f32 [min(0.0), max(10.0), reject] => "Data",
        items: String => "Data",
        item_index: i64 [index(item_count)] => "Data",
        min: f64 => "Data",
        max: f64 => "Data",
        value: f64 [between(min, max)] => "Data",
        free: f64 => "Data"
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    let id = ui.add_root(Shape::default());
    (ui, id)
}

#[test]
fn min_and_max_cut_the_value_written() {
    let (mut ui, id) = setup();
    ui.set_prop(id, "sides", 5_000_000).unwrap();
    assert_eq!(ui.get_prop(id, "sides").unwrap(), PropValue::Int(1000));
    ui.set_prop(id, "sides", -1).unwrap();
    assert_eq!(ui.get_prop(id, "sides").unwrap(), PropValue::Int(3));
    ui.set_prop(id, "sides", f64::MAX).unwrap();
    assert_eq!(ui.get_prop(id, "sides").unwrap(), PropValue::Int(1000));
    ui.set_prop(id, "level", 2.5).unwrap();
    assert_eq!(ui.get_prop(id, "level").unwrap(), PropValue::Float(1.0));
}

#[test]
fn reject_refuses_with_an_error_and_keeps_the_value() {
    let (mut ui, id) = setup();
    ui.set_prop(id, "strict", 4.0).unwrap();
    let error = ui.set_prop(id, "strict", 11.0).unwrap_err().to_string();
    assert!(error.contains("strict") && error.contains("0..10"), "{error}");
    assert_eq!(ui.get_prop(id, "strict").unwrap(), PropValue::Float(4.0));
}

#[test]
fn nan_and_infinity_are_refused_in_every_number() {
    let (mut ui, id) = setup();
    ui.set_prop(id, "free", 7.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(ui.set_prop(id, "free", bad).is_err(), "{bad}");
        assert!(ui.set_prop(id, "sides", bad).is_err(), "{bad}");
    }
    assert_eq!(ui.get_prop(id, "free").unwrap(), PropValue::Float(7.0));
    // As comuns do ControlBase também têm faixa.
    ui.set_prop(id, "opacity", 3.0).unwrap();
    assert_eq!(ui.get_prop(id, "opacity").unwrap(), PropValue::Float(1.0));
    assert!(ui.set_prop(id, "width", f64::NAN).is_err());
    ui.set_prop(id, "width", -5.0).unwrap();
    assert_eq!(ui.get_prop(id, "width").unwrap(), PropValue::Float(0.0));
}

#[test]
fn an_index_reads_from_minus_one_to_the_last_in_any_order() {
    let (mut ui, id) = setup();
    // O form pode trazer o índice antes dos itens: grava o pedido.
    ui.set_prop(id, "item_index", 2).unwrap();
    assert_eq!(ui.get_prop(id, "item_index").unwrap(), PropValue::Int(-1));
    ui.set_prop(id, "items", "A;B;C").unwrap();
    assert_eq!(ui.get_prop(id, "item_index").unwrap(), PropValue::Int(2));
    ui.set_prop(id, "item_index", 7).unwrap();
    assert_eq!(ui.get_prop(id, "item_index").unwrap(), PropValue::Int(2));
    ui.set_prop(id, "item_index", -9).unwrap();
    assert_eq!(ui.get_prop(id, "item_index").unwrap(), PropValue::Int(-1));
    let info = ui.prop_info(id, "item_index").unwrap();
    assert!(info.limits.index);
}

#[test]
fn a_value_between_two_properties_does_not_depend_on_the_order() {
    let (mut a, x) = setup();
    a.set_prop(x, "max", 100.0).unwrap();
    a.set_prop(x, "value", 150.0).unwrap();
    a.set_prop(x, "max", 200.0).unwrap();
    let (mut b, y) = setup();
    b.set_prop(y, "value", 150.0).unwrap();
    b.set_prop(y, "max", 200.0).unwrap();
    assert_eq!(a.get_prop(x, "value").unwrap(), PropValue::Float(150.0));
    assert_eq!(b.get_prop(y, "value").unwrap(), PropValue::Float(150.0));
    // `min` > `max`: as pontas trocadas.
    a.set_prop(x, "min", 300.0).unwrap();
    assert_eq!(a.get_prop(x, "value").unwrap(), PropValue::Float(200.0));
    assert_eq!(clamp_f64(5.0, 10.0, 0.0), 5.0);
    assert_eq!(clamp_f64(f64::NAN, 1.0, 2.0), 1.0);
    assert_eq!(clamp_f64(7.0, f64::NAN, 2.0), 2.0);
    assert_eq!(a.prop_info(x, "value").unwrap().limits.between, Some(("min", "max")));
}
