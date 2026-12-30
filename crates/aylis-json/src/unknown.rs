//! O que um form tem e este Aylis não conhece: a classe e a propriedade de outra versão. A IDE abre
//! o form assim mesmo ([`crate::load_value_keeping`]): a classe vira uma caixa com o nome dela, e tudo o
//! que veio no arquivo volta ao salvar.

use std::collections::HashMap;

use aylis_core::{Canvas, Component, ComponentId, ControlBase, PaintCtx, PropKind, Stroke, TextAlign, TextStyle, Ui};
use serde_json::{Map, Value};

use crate::value::from_prop;

/// A caixa no lugar de um componente de classe desconhecida. Não é registrada: só o carregamento cria.
pub(crate) struct UnknownComponent {
    base: ControlBase,
    class: String,
}

impl UnknownComponent {
    pub(crate) fn new(class: &str) -> Self {
        Self { base: ControlBase::new(160.0, 40.0), class: class.to_string() }
    }
}

impl Component for UnknownComponent {
    aylis_core::leaf_control!("UnknownComponent");

    fn paint_is_pure(&self) -> bool {
        true
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let color = aylis_core::Color { a: 160, ..ctx.style.text };
        canvas.stroke_rect(ctx.rect.inflate(-0.5), 0.0, &Stroke::new(color, 1.0).dashed(vec![4.0, 3.0]));
        // Com filhos (um contêiner), só a borda: o nome ficaria por baixo deles.
        if ctx.ui.children(ctx.id).is_empty() {
            let style = TextStyle { h_align: TextAlign::Center, v_align: TextAlign::Center, color, ..ctx.text_style() };
            canvas.draw_text(&self.class, ctx.rect, &style);
        }
    }
}

/// O que veio no arquivo para um componente e não tem lugar nele.
#[derive(Default)]
pub(crate) struct Kept {
    /// A classe de verdade, quando este Aylis não a tem.
    pub(crate) class: Option<String>,
    /// As propriedades como vieram. Numa classe desconhecida, todas, na ordem do arquivo.
    pub(crate) props: Vec<(String, Value)>,
    /// Numa classe desconhecida, o que a caixa mostrava logo depois de carregar: só o que mudou desde
    /// então (movida, redimensionada) toma o lugar do que veio.
    pub(crate) baseline: HashMap<&'static str, Value>,
}

/// Pelo id, que não se repete depois de liberado.
#[derive(Default)]
pub(crate) struct KeptProperties(pub(crate) HashMap<ComponentId, Kept>);

impl Kept {
    /// Troca (ou, com `None`, tira) uma propriedade guardada.
    fn set(&mut self, name: &str, value: Option<Value>) {
        match (self.props.iter().position(|(k, _)| k == name), value) {
            (Some(i), Some(v)) => self.props[i].1 = v,
            (Some(i), None) => drop(self.props.remove(i)),
            (None, Some(v)) => self.props.push((name.to_string(), v)),
            (None, None) => {}
        }
    }
}

/// A classe de verdade de um componente que este Aylis não conhece (`None`: conhece).
pub fn unknown_class(ui: &Ui, id: ComponentId) -> Option<&str> {
    ui.extension_ref::<KeptProperties>()?.0.get(&id)?.class.as_deref()
}

/// As propriedades do arquivo que o componente não tem neste Aylis (vão e voltam sem efeito).
pub fn extra_props(ui: &Ui, id: ComponentId) -> Vec<(String, Value)> {
    let Some(kept) = ui.extension_ref::<KeptProperties>().and_then(|k| k.0.get(&id)) else { return Vec::new() };
    // Na classe desconhecida, as que a caixa também tem já aparecem como as dela.
    kept.props.iter().filter(|(k, _)| kept.class.is_none() || ui.prop_info(id, k).is_none()).cloned().collect()
}

/// Muda uma propriedade que só o Aylis do projeto tem (`Null` tira): vai para o arquivo como veio.
pub fn set_extra_prop(ui: &mut Ui, id: ComponentId, name: &str, value: Value) {
    ui.extension::<KeptProperties>().0.entry(id).or_default().set(name, Some(value).filter(|v| !v.is_null()));
}

/// O valor de uma propriedade como vai para o arquivo (`None`: não vai).
fn written(ui: &Ui, id: ComponentId, name: &'static str) -> Option<Value> {
    let value = match ui.view_base(id, name) {
        Some(base) => base.clone(),
        None => ui.get_declared_prop(id, name).ok()?,
    };
    match value {
        aylis_core::PropValue::Component(target) => target.and_then(|t| ui.reference_name(id, t)).map(Value::String),
        other => Some(from_prop(&other)),
    }
}

fn own_props(ui: &Ui, id: ComponentId) -> Vec<&'static str> {
    ui.prop_infos(id).into_iter().filter(|i| !i.read_only && !i.runtime && i.kind != PropKind::Event).map(|i| i.name).collect()
}

/// Depois de carregar, anota o que as caixas de `ids` mostram.
pub(crate) fn remember_baseline(ui: &mut Ui, ids: &[ComponentId]) {
    for &id in ids {
        let shown: HashMap<&'static str, Value> = own_props(ui, id).into_iter().filter_map(|n| Some((n, written(ui, id, n)?))).collect();
        if let Some(kept) = ui.extension::<KeptProperties>().0.get_mut(&id) {
            kept.baseline = shown;
        }
    }
}

/// O componente de classe desconhecida para o arquivo: o que veio, com o que mudou na IDE por cima. Os
/// filhos ficam por conta de quem salva.
pub(crate) fn save_unknown(ui: &Ui, id: ComponentId, kept: &Kept) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("class".into(), Value::String(kept.class.clone().unwrap_or_default()));
    if let Some(name) = ui.name(id).filter(|n| !n.is_empty()) {
        map.insert("name".into(), Value::String(name.to_string()));
    }
    map.extend(kept.props.iter().cloned());
    for name in own_props(ui, id) {
        let now = written(ui, id, name);
        if now.as_ref() != kept.baseline.get(name) {
            match now {
                Some(v) => map.insert(name.to_string(), v),
                None => map.shift_remove(name),
            };
        }
    }
    map
}
