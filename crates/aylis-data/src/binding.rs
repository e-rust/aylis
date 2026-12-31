//! As ligações de propriedades a dados ([`aylis_core::Binding`]): mostra o
//! campo (ou o texto montado, ou a expressão) na propriedade quando o dataset muda e grava de
//! volta quando o usuário muda uma propriedade ligada só a um campo.
//!
//! O ligar fica no núcleo (`Ui::set_binding`, o JSON do form, a IDE em "Ligar a campo…");
//! aqui, [`install`] (chamado pelo [`register`](crate::register)) liga o `Ui` a este motor.
//!
//! O que vai em `path`:
//! - `nome`: o campo, como o dataset mostra (`display_format`, máscara);
//! - `Total: {valor:moeda}`: um texto com campos; depois do `:`, `moeda`, um formato de
//!   número (`#,##0.00`) ou de data (`dd/mm/yyyy`);
//! - `=quantidade * preco`: uma expressão com os campos do mesmo dataset (a do filtro).

use std::cell::Cell;
use std::rc::Rc;

use aylis_core::{Binding, ComponentId, PropKind, PropValue, Ui};

use crate::dataset::{DataEvent, DataSource};
use crate::expr::Expr;
use crate::handle::{data_set, view};
use crate::value::Value;

/// Liga o `Ui` ao motor das ligações.
pub fn install(ui: &mut Ui) {
    ui.set_binding_sink(Rc::new(write_back), Rc::new(|ui: &mut Ui, id| apply(ui, id)));
}

/// O dataset por trás do `DataSource` da ligação (se ligado e habilitado).
fn data_set_of(ui: &Ui, source: Option<ComponentId>) -> Option<ComponentId> {
    let s = ui.get::<DataSource>(source?)?;
    if s.enabled { s.data_set } else { None }
}

/// Mostra os valores de todas as ligações de `id`.
pub fn apply(ui: &mut Ui, id: ComponentId) {
    let mut bindings: Vec<Binding> = ui.bindings(id).to_vec();
    // As listas antes: o `value` de uma lista suspensa escolhe entre os `values`.
    bindings.sort_by_key(|b| !LIST_PROPS.contains(&b.property.as_str()));
    for b in bindings {
        if b.is_field() {
            metadata(ui, id, &b);
        }
        if let Some(value) = compute(ui, id, &b) {
            if ui.get_prop(id, &b.property).ok().as_ref() != Some(&value) {
                let _ = ui.set_prop(id, &b.property, value);
            }
        }
    }
}

/// As propriedades que guardam o valor de um controle de edição.
const MAIN_PROPS: [&str; 5] = ["text", "value", "checked", "item_index", "date"];

/// Os metadados do campo no componente (se ele tiver a propriedade): tamanho, máscara,
/// leitura e dado pessoal.
fn metadata(ui: &mut Ui, id: ComponentId, b: &Binding) {
    // No designer só o valor aparece: os metadados iriam para o JSON do form.
    if ui.design_mode() {
        return;
    }
    let Some(ds) = data_set_of(ui, b.source) else { return };
    let v = view(ui, ds);
    let Ok(field) = v.field(&b.path) else { return };
    let read_only = field.is_read_only() || ui.get::<crate::ClientDataSet>(ds).is_some_and(|c| c.read_only);
    let (size, mask, sensitive) = (field.size, field.edit_mask.clone(), field.sensitive);
    if !MAIN_PROPS.contains(&b.property.as_str()) {
        return;
    }
    let mut set = |name: &str, value: PropValue| {
        if ui.prop_info(id, name).is_some() && ui.get_prop(id, name).ok().as_ref() != Some(&value) {
            let _ = ui.set_prop(id, name, value);
        }
    };
    set("read_only", PropValue::Bool(read_only));
    if b.property == "text" {
        if size > 0 {
            set("max_length", PropValue::Int(size as i64));
        }
        if !mask.is_empty() {
            set("mask", PropValue::String(mask));
        }
        if sensitive {
            set("sensitive", PropValue::Bool(true));
        }
    }
}

/// O dataset avisou: mostra de novo os componentes ligados a ele.
/// O `DataSource` `source` foi ligado, desligado ou trocou de dataset: avisa os controles
/// ligados a ele ([`SourceChanged`](crate::SourceChanged)) e mostra de novo as propriedades
/// ligadas.
pub(crate) fn source_changed(ui: &mut Ui, source: ComponentId) {
    let message = crate::SourceChanged { source };
    let links: Vec<ComponentId> = ui.referrers(source).into_iter().filter(|&(_, prop)| prop == "data_source").map(|(c, _)| c).collect();
    for link in links {
        ui.send_message(link, &message);
    }
    notify(ui, &[source], &DataEvent::DataSetChanged);
}

pub(crate) fn notify(ui: &mut Ui, sources: &[ComponentId], event: &DataEvent) {
    if *event == DataEvent::UpdateData {
        return;
    }
    let mut bound: Vec<ComponentId> = Vec::new();
    for &s in sources {
        for c in ui.bound_to(s) {
            if !bound.contains(&c) {
                bound.push(c);
            }
        }
    }
    for c in bound {
        // Este componente está gravando de volta (o `edit` do dataset avisa no meio): mostrar
        // o campo agora apagaria o valor que o usuário acabou de escolher.
        if WRITING.with(Cell::get) == Some(c) {
            continue;
        }
        // O campo que mudou foi este mesmo componente (o usuário digitando): não sobrescreve.
        if let DataEvent::RecordChanged(Some(field)) = event {
            if ui.bindings(c).iter().any(|b| b.is_field() && b.path.eq_ignore_ascii_case(field)) && is_focused(ui, c) {
                continue;
            }
        }
        apply(ui, c);
    }
}

fn is_focused(ui: &Ui, id: ComponentId) -> bool {
    ui.control(id).is_some_and(|c| c.state().focused)
}

/// As propriedades que recebem o campo de todos os registros: as listas
/// e os rótulos do eixo do `Chart`.
pub const LIST_PROPS: [&str; 4] = ["items", "values", "labels", "series"];

/// As séries do `Chart` ligadas a campos, um ponto por registro. O caminho é só os campos
/// (`vendas;custos`: o nome da série é o do campo) ou a lista de séries do `series`
/// (`ChartSeries`) com o `field` de cada uma no lugar dos `values`
/// (`[{"name": "Custos", "kind": "line", "color": "#EF4444", "field": "custos"}]`). Sai o
/// JSON do `series`, com os `values`.
fn series_of(v: &crate::handle::DataView<'_>, path: &str) -> String {
    use serde_json::{Map, Value as Json};
    let values = |field: &str| -> Json {
        (0..v.record_count())
            .map(|r| {
                let x = v.value_at(r, field).ok().and_then(|x| x.as_f64()).unwrap_or(0.0);
                if x.fract() == 0.0 && x.abs() < 9.0e15 { Json::from(x as i64) } else { Json::from(x) }
            })
            .collect()
    };
    let path = path.trim();
    let series: Vec<Json> = if path.starts_with('[') {
        let Ok(Json::Array(items)) = serde_json::from_str::<Json>(path) else { return "[]".into() };
        items
            .into_iter()
            .filter_map(|item| {
                let Json::Object(mut o) = item else { return None };
                let field = o.remove("field")?.as_str()?.trim().to_string();
                o.insert("values".into(), values(&field));
                Some(Json::Object(o))
            })
            .collect()
    } else {
        path.split(';')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(|f| {
                let mut o = Map::new();
                o.insert("name".into(), f.into());
                o.insert("values".into(), values(f));
                Json::Object(o)
            })
            .collect()
    };
    Json::Array(series).to_string()
}

/// O valor da ligação, já no tipo da propriedade.
pub fn compute(ui: &Ui, id: ComponentId, b: &Binding) -> Option<PropValue> {
    let Some(ds) = data_set_of(ui, b.source) else {
        // O `DataSource` desligado (ou sem dataset): o controle fica sem dados.
        b.source.and_then(|s| ui.get::<DataSource>(s))?;
        return Some(empty(ui.prop_info(id, &b.property)?.kind));
    };
    let v = view(ui, ds);
    if !v.is_active() {
        return None;
    }
    let kind = ui.prop_info(id, &b.property)?.kind;
    if let Some(expr) = b.path.strip_prefix('=') {
        let expr = Expr::parse(expr).ok()?;
        let value = expr.eval(&|name| v.value(name).ok()).ok()?;
        return Some(to_prop(&value, kind, &text_of(&value)));
    }
    // As séries de um gráfico: um ponto por registro em cada uma (antes do modelo com `{}`:
    // o caminho delas pode ser JSON).
    if b.property == "series" {
        return Some(PropValue::String(series_of(&v, &b.path)));
    }
    if b.path.contains('{') {
        return Some(PropValue::String(template(ui, ds, &b.path)));
    }
    // As listas (`items` e `values` de uma lista suspensa, `labels` de um gráfico): o campo
    // de todos os registros.
    if LIST_PROPS.contains(&b.property.as_str()) {
        let all = (0..v.record_count()).map(|r| v.text_at(r, &b.path).unwrap_or_default());
        // A lista de números (os anéis, por exemplo) é um texto com `;`.
        return Some(if kind == PropKind::List { PropValue::List(all.collect()) } else { PropValue::String(all.map(|t| t.replace(';', ",")).collect::<Vec<_>>().join(";")) });
    }
    if v.is_empty() {
        return Some(empty(kind));
    }
    let value = v.value(&b.path).ok()?;
    let text = if is_focused(ui, id) { v.edit_text(&b.path).ok()? } else { v.text(&b.path).ok()? };
    Some(to_prop(&value, kind, &text))
}

fn text_of(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Decimal(d) => d.to_f64().to_string(),
        Value::String(s) => s.clone(),
        other => format!("{other:?}"),
    }
}

/// O valor vazio de cada tipo (dataset sem registros).
fn empty(kind: PropKind) -> PropValue {
    match kind {
        PropKind::Bool => PropValue::Bool(false),
        PropKind::Int => PropValue::Int(0),
        PropKind::Float | PropKind::Angle | PropKind::Duration => PropValue::Float(0.0),
        _ => PropValue::String(String::new()),
    }
}

fn to_prop(value: &Value, kind: PropKind, text: &str) -> PropValue {
    match kind {
        PropKind::Bool => PropValue::Bool(value.as_bool().unwrap_or_else(|| value.as_f64().is_some_and(|n| n != 0.0))),
        PropKind::Int => PropValue::Int(value.as_i64().or_else(|| value.as_f64().map(|f| f.round() as i64)).unwrap_or(0)),
        PropKind::Float | PropKind::Angle | PropKind::Duration => PropValue::Float(value.as_f64().unwrap_or(0.0)),
        PropKind::Enum(_) => PropValue::Enum(text.to_string()),
        PropKind::Color => aylis_core::Color::from_hex(text.trim()).map_or_else(|| PropValue::String(text.to_string()), PropValue::Color),
        _ => PropValue::String(text.to_string()),
    }
}

fn decimal(value: &Value, scale: u8) -> Option<crate::Decimal> {
    value.as_decimal().or_else(|| value.as_f64().and_then(|f| crate::Decimal::from_f64(f, scale)))
}

/// `Total: {valor:moeda}` com os campos do registro atual.
fn template(ui: &Ui, ds: ComponentId, text: &str) -> String {
    let v = view(ui, ds);
    let locale = ui.locale();
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &rest[open + 1..open + close];
        let (name, format) = inner.split_once(':').map_or((inner.trim(), ""), |(n, f)| (n.trim(), f.trim()));
        let shown = match (format, v.value(name)) {
            ("", _) => v.text(name).unwrap_or_default(),
            (_, Ok(value)) => format_as(&value, format, &locale),
            (_, Err(_)) => format!("{{{inner}?}}"),
        };
        out.push_str(&shown);
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// Mostra `message` no `error` dos controles ligados ao campo `field` do dataset `ds`.
pub(crate) fn show_error(ui: &mut Ui, ds: ComponentId, field: &str, message: &str) {
    let sources: Vec<ComponentId> = ui.referrers(ds).into_iter().filter(|&(c, prop)| prop == "data_set" && ui.get::<DataSource>(c).is_some_and(|s| s.enabled)).map(|(c, _)| c).collect();
    let mut shown = Vec::new();
    for source in sources {
        for id in ui.bound_to(source) {
            let linked = ui.bindings(id).iter().any(|b| b.is_field() && b.source == Some(source) && MAIN_PROPS.contains(&b.property.as_str()) && b.path.eq_ignore_ascii_case(field));
            if linked && ui.prop_info(id, "error").is_some() && ui.set_prop(id, "error", message.to_string()).is_ok() {
                shown.push((field.to_string(), id, message.to_string()));
            }
        }
    }
    if let Some(cds) = ui.get_mut::<crate::ClientDataSet>(ds) {
        cds.shown_errors.extend(shown);
    }
}

/// Apaga os erros do [`show_error`] (os do campo `field`, ou todos) que ainda estão lá.
pub(crate) fn clear_errors(ui: &mut Ui, ds: ComponentId, field: Option<&str>) {
    let Some(cds) = ui.get_mut::<crate::ClientDataSet>(ds).filter(|c| !c.shown_errors.is_empty()) else { return };
    let (gone, kept) = std::mem::take(&mut cds.shown_errors).into_iter().partition(|(f, _, _)| field.is_none_or(|x| x.eq_ignore_ascii_case(f)));
    cds.shown_errors = kept;
    let gone: Vec<(String, ComponentId, String)> = gone;
    for (_, id, message) in gone {
        if ui.get_prop(id, "error").is_ok_and(|e| e == PropValue::String(message)) {
            let _ = ui.set_prop(id, "error", String::new());
        }
    }
}

/// Um valor no formato pedido: `moeda`, um formato de número (`#,##0.00`) ou de data
/// (`dd/mm/yyyy`). O nulo é vazio.
pub fn format_as(value: &Value, format: &str, locale: &aylis_core::platform::LocaleInfo) -> String {
    match (format, value) {
        (_, Value::Null) => String::new(),
        ("moeda" | "currency", value) => match decimal(value, 2) {
            Some(n) => locale.with_currency(&crate::format::format_number(n, "#,##0.00", locale)),
            None => text_of(value),
        },
        (pattern, Value::Date(d)) => crate::format::format_date_time_with(Some(*d), None, pattern, locale),
        (pattern, Value::DateTime(dt)) => crate::format::format_date_time_with(Some(dt.date), Some(dt.time), pattern, locale),
        (pattern, Value::Timestamp(ts)) => {
            let dt = ts.to_local();
            crate::format::format_date_time_with(Some(dt.date), Some(dt.time), pattern, locale)
        }
        (pattern, value) => match decimal(value, 6).filter(|_| value.as_f64().is_some()) {
            Some(n) => crate::format::format_number(n, pattern, locale),
            None => text_of(value),
        },
    }
}

thread_local! {
    /// O componente que está gravando de volta agora.
    static WRITING: Cell<Option<ComponentId>> = const { Cell::new(None) };
}

/// O usuário mudou um componente ligado: grava as propriedades ligadas só a um campo.
fn write_back(ui: &mut Ui, id: ComponentId) {
    let outer = WRITING.with(|w| w.replace(Some(id)));
    write_fields(ui, id);
    WRITING.with(|w| w.set(outer));
}

fn write_fields(ui: &mut Ui, id: ComponentId) {
    let bindings: Vec<Binding> = ui.bindings(id).iter().filter(|b| b.is_field() && !LIST_PROPS.contains(&b.property.as_str())).cloned().collect();
    for b in bindings {
        let Some(ds) = data_set_of(ui, b.source) else { continue };
        let Ok(now) = ui.get_prop(id, &b.property) else { continue };
        // Só se mudou de verdade (o evento pode vir de um clique que não mexeu no valor).
        if compute(ui, id, &b).as_ref() == Some(&now) {
            continue;
        }
        let read_only = view(ui, ds).field(&b.path).map_or(true, |f| f.is_read_only());
        if read_only {
            apply(ui, id);
            continue;
        }
        let auto_edit = b.source.and_then(|s| ui.get::<DataSource>(s)).is_some_and(|s| s.auto_edit);
        let mut d = data_set(ui, ds);
        if !d.state().is_editing() {
            if !auto_edit || d.edit().is_err() {
                drop(d);
                apply(ui, id);
                continue;
            }
        }
        let result = match &now {
            PropValue::Bool(v) => d.set_value(&b.path, *v),
            PropValue::Int(n) => d.set_value(&b.path, *n),
            PropValue::Float(n) => d.set_value(&b.path, *n),
            PropValue::Enum(s) => d.set_text(&b.path, s),
            PropValue::Color(c) => d.set_text(&b.path, &c.to_hex()),
            PropValue::String(s) => d.set_text(&b.path, s),
            other => d.set_text(&b.path, &format!("{other:?}")),
        };
        // O erro de validação aparece no próprio componente (o `error` do Edit), se ele tiver.
        let error = match result {
            Ok(()) => String::new(),
            Err(e) => e.message,
        };
        drop(d);
        if ui.prop_info(id, "error").is_some() {
            let _ = ui.set_prop(id, "error", error);
        }
    }
}
