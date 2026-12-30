//! Carregar e salvar a árvore de componentes.

use aylis_core::{ComponentId, PropKind, PropValue, Ui, read_prop};
use serde_json::{Map, Value};

use crate::unknown::{KeptProperties, UnknownComponent, remember_baseline, save_unknown};
use crate::value::{describe, from_prop, object, to_prop};
use crate::{Error, FORMAT_VERSION, Result};

/// `uses`: os DataModules que o form usa (o aplicativo cria antes; ver
/// `aylis_project::ProjectForms`).
pub(crate) const RESERVED: [&str; 6] = ["class", "name", "children", "uses", "bindings", "views"];

/// As propriedades que limitam outras (o `value` cabe entre elas): carregadas primeiro.
const LIMITS: [&str; 6] = ["min", "max", "minimum", "maximum", "min_value", "max_value"];

/// Carrega um documento (`{"aylis": 1, "root": {...}}`) e devolve o componente raiz.
///
/// Com `parent`, a raiz vira filha dele (para carregar um pedaço de tela dentro de outra);
/// sem, vira um form. Se der erro, nada do documento fica no `Ui`.
pub fn load(ui: &mut Ui, json: &str, parent: Option<ComponentId>) -> Result<ComponentId> {
    let value: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
    load_value(ui, &value, parent)
}

/// Como [`load`], a partir de um valor já lido (por exemplo vindo do MCP).
///
/// Carregar não dispara o `on_change` dos valores.
pub fn load_value(ui: &mut Ui, document: &Value, parent: Option<ComponentId>) -> Result<ComponentId> {
    ui.without_change_events(|ui| load_document(ui, document, parent, &mut None))
}

/// Como [`load_value`], mas o que este Aylis não conhece não impede o form de abrir: a propriedade que a
/// classe não tem, o valor que ela não aceita e a classe que não existe (uma caixa com o nome) viram
/// avisos, e voltam ao arquivo como vieram quando o form for salvo ([`save`]).
/// Para a IDE abrir um form gravado por outra versão sem perder o que ele tinha.
pub fn load_value_keeping(ui: &mut Ui, document: &Value, parent: Option<ComponentId>) -> Result<(ComponentId, Vec<Error>)> {
    let mut warnings = Some(Vec::new());
    let id = ui.without_change_events(|ui| load_document(ui, document, parent, &mut warnings))?;
    Ok((id, warnings.unwrap_or_default()))
}

fn load_document(ui: &mut Ui, document: &Value, parent: Option<ComponentId>, warnings: &mut Option<Vec<Error>>) -> Result<ComponentId> {
    let doc = object(document, "o documento").map_err(structure(""))?;
    if let Some(version) = doc.get("aylis") {
        let version = version.as_u64().ok_or_else(|| structure("")("\"aylis\" deve ser o número da versão".into()))?;
        // Só o próprio formato: outro (mais novo ou mais antigo) passa pelo aylis-migrate.
        if version != FORMAT_VERSION {
            return Err(Error::Version(version));
        }
    }
    for key in doc.keys() {
        if !matches!(key.as_str(), "aylis" | "root" | "$schema") {
            return Err(structure("")(format!("chave desconhecida no documento: '{key}' (use \"aylis\" e \"root\")")));
        }
    }
    let root = doc.get("root").ok_or_else(|| structure("")("falta \"root\"".into()))?;

    let mut loader = Loader { ui, created: None, deferred: Vec::new(), bindings: Vec::new(), views: Vec::new(), errors: None, warnings: warnings.take(), unknown: Vec::new() };
    let result = loader.node(root, parent, &mut Vec::new()).and_then(|id| loader.fixup().map(|_| id));
    *warnings = loader.warnings.take();
    // As âncoras contam do tamanho do desenho, e não do tamanho do primeiro layout (o frame posto
    // numa célula de outro tamanho deixava o que é preso à direita no lugar do desenho).
    if let Ok(id) = result {
        loader.ui.settle_design_layout(id);
        let unknown = std::mem::take(&mut loader.unknown);
        remember_baseline(loader.ui, &unknown);
    }
    if result.is_err() {
        if let Some(created) = loader.created {
            loader.ui.free(created);
        }
    }
    result
}

pub(crate) struct Loader<'a> {
    pub(crate) ui: &'a mut Ui,
    /// Primeiro componente criado (para desfazer em caso de erro).
    pub(crate) created: Option<ComponentId>,
    /// Referências a outros componentes, resolvidas no fim: (componente, propriedade, nome, caminho).
    pub(crate) deferred: Vec<(ComponentId, String, String, String)>,
    /// As ligações a dados, resolvidas no fim: (componente, propriedade, DataSource, campo).
    pub(crate) bindings: Vec<(ComponentId, String, String, String)>,
    /// As vistas por largura de um form (veja `aylis_core::views`), resolvidas no fim.
    pub(crate) views: Vec<(ComponentId, Value)>,
    /// Com `Some`, os erros de propriedade e de classe são juntados aqui e o carregamento
    /// segue ([`validate`]): todos de uma vez, em vez de um por tentativa.
    pub(crate) errors: Option<Vec<Error>>,
    /// Com `Some`, a propriedade que a classe não tem vira aviso aqui, e o form abre
    /// ([`load_value_keeping`]): a IDE abre o form de outra versão.
    pub(crate) warnings: Option<Vec<Error>>,
    /// As caixas criadas no lugar das classes que não existem.
    pub(crate) unknown: Vec<ComponentId>,
}

/// Confere um layout inteiro e devolve **todos** os erros (vazio: carrega). Monta numa raiz
/// de passagem no `ui` e a libera no fim. Um layout de 24 KB com cinco erros ia e voltava
/// cinco vezes, um erro por vez (relatório do RTSPlayer, 10/11).
pub fn validate(ui: &mut Ui, json: &str) -> Vec<Error> {
    let doc: Value = match serde_json::from_str(json.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => return vec![Error::Structure { path: String::new(), message: format!("JSON inválido: {e}") }],
    };
    let Some(root) = doc.get("root") else { return vec![structure("")("falta \"root\"".into())] };
    let mut loader = Loader { ui, created: None, deferred: Vec::new(), bindings: Vec::new(), views: Vec::new(), errors: Some(Vec::new()), warnings: None, unknown: Vec::new() };
    let result = loader.node(root, None, &mut Vec::new()).and_then(|_| loader.fixup());
    let mut errors = loader.errors.take().unwrap_or_default();
    if let Err(e) = result {
        errors.push(e);
    }
    if let Some(created) = loader.created {
        loader.ui.free(created);
    }
    errors
}

impl Loader<'_> {
    /// Um erro que não impede o resto: no [`validate`], anotado (e segue); senão, devolvido.
    fn soft(&mut self, error: Error) -> Result<()> {
        match self.errors.as_mut() {
            Some(list) => {
                list.push(error);
                Ok(())
            }
            None => Err(error),
        }
    }

    pub(crate) fn node(&mut self, value: &Value, parent: Option<ComponentId>, path: &mut Vec<String>) -> Result<ComponentId> {
        // O caminho (`frmX > pnl > btn`) só é montado quando há um erro: cada componente de um
        // frame repetido (`FraX::create_in`) passava por dois `join` (G21 do Tabernáculo).
        let obj = object(value, "cada componente").map_err(|e| structure(&path.join(" > "))(e))?;
        let class = obj
            .get("class")
            .and_then(Value::as_str)
            .ok_or_else(|| structure(&path.join(" > "))("falta \"class\" (o nome da classe do componente)".into()))?;
        let name = match obj.get("name") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(other) => return Err(structure(&path.join(" > "))(format!("\"name\" deve ser texto, recebido {}", describe(other)))),
        };
        path.push(name.unwrap_or(class).to_string());
        let here = |path: &[String]| path.join(" > ");

        let base_class = class.split('.').next().unwrap_or(class);
        if let (Some(p), Some(warnings), true) = (parent, self.warnings.as_mut(), self.ui.registry().get(base_class).is_none()) {
            warnings.push(Error::Component { path: here(path), source: aylis_core::Error::UnknownClass(class.to_string()) });
            let id = self.unknown_node(class, name, obj, p, path);
            path.pop();
            return id;
        }
        let id = match self.ui.create(class, parent) {
            Ok(id) => id,
            // Classe que não existe: no `validate`, anota e pula o componente (e os filhos).
            Err(source) => {
                let error = Error::Component { path: here(path), source };
                match parent {
                    Some(p) if self.errors.is_some() => {
                        self.soft(error)?;
                        path.pop();
                        return Ok(p);
                    }
                    _ => return Err(error),
                }
            }
        };
        if self.created.is_none() && parent.is_some() && class == "Form" {
            // Um form carregado dentro de outro tem os próprios nomes (pode repetir os do
            // form de fora). Um pedaço de tela que não é form entra nos nomes do de fora.
            self.ui.set_name_scope(id, true);
        }
        self.created.get_or_insert(id);
        if let Some(name) = name {
            if let Err(source) = self.ui.set_name(id, name) {
                self.soft(Error::Component { path: here(path), source })?;
            }
        }

        // Os limites antes do resto: o `value` de um NumberBox ou de
        // uma TrackBar, gravado antes do `max` na ordem da classe, não é cortado pelo máximo
        // padrão ao abrir (o 10.000.000 virava 1000).
        // O `translate` também vem antes: desligado, os textos não são traduzidos ao carregar.
        // (Duas passadas pelo objeto, sem a lista ordenada de cada componente.)
        let first = |key: &str| LIMITS.contains(&key) || key == "translate";
        let entries = obj.iter().filter(|(key, _)| first(key)).chain(obj.iter().filter(|(key, _)| !first(key)));
        for (key, value) in entries {
            // `bindings`: as ligações de propriedade a campo (abaixo). A da lista (`VirtualList`,
            // `DataRepeater`) chama `item_bindings` e não colide com ela.
            if RESERVED.contains(&key.as_str()) {
                continue;
            }
            if let Err(e) = self.property(id, class, key, value, path) {
                // O valor que esta versão não aceita (uma opção nova de um enum) também fica no arquivo.
                let kept = matches!(e, Error::Property { .. }) && self.warnings.is_some();
                if kept { self.keep(id, key, value, e)? } else { self.soft(e)? }
            }
        }

        // "bindings": { "text": { "source": "dsClientes", "field": "nome" } }
        if let Some(Value::Object(list)) = obj.get("bindings") {
            for (property, b) in list {
                let source = b.get("source").and_then(Value::as_str).unwrap_or("").to_string();
                let field = b.get("field").and_then(Value::as_str).unwrap_or("").to_string();
                self.bindings.push((id, property.clone(), source, field));
            }
        }
        // "views": [ { "name": "phone", "max_width": 599, "changes": { "btn": { "visible": false } } } ]
        if let Some(views) = obj.get("views").filter(|v| v.is_array()) {
            self.views.push((id, views.clone()));
        }

        // O Frame mostra o form de `form`: filhos dele no JSON tomavam o lugar desse form, e
        // excluir o Frame os jogava no form de fora (relatório do InsightDB, 11/11).
        if class == "Frame" && obj.get("children").and_then(Value::as_array).is_some_and(|c| !c.is_empty()) {
            self.soft(structure(&here(path))("o Frame mostra o form da propriedade `form` e não tem filhos: ponha os componentes no form dele".into()))?;
            path.pop();
            return Ok(id);
        }
        match obj.get("children") {
            None | Some(Value::Null) => {}
            Some(Value::Array(children)) => {
                for child in children {
                    self.node(child, Some(id), path)?;
                }
            }
            Some(other) => {
                return Err(structure(&here(path))(format!("\"children\" deve ser uma lista, recebido {}", describe(other))));
            }
        }
        path.pop();
        Ok(id)
    }

    /// A caixa no lugar de um componente de classe desconhecida, com os filhos dele. O que ela também tem
    /// (a posição, o tamanho, o alinhamento) vale nela; o resto só fica guardado.
    fn unknown_node(&mut self, class: &str, name: Option<&str>, obj: &Map<String, Value>, parent: ComponentId, path: &mut Vec<String>) -> Result<ComponentId> {
        let id = self.ui.add(UnknownComponent::new(class), parent);
        if let Some(name) = name {
            self.ui.set_name(id, name).map_err(|source| Error::Component { path: path.join(" > "), source })?;
        }
        let props: Vec<(String, Value)> = obj.iter().filter(|(k, _)| !matches!(k.as_str(), "class" | "name" | "children")).map(|(k, v)| (k.clone(), v.clone())).collect();
        for (key, value) in &props {
            let own = self.ui.prop_info(id, key).is_some_and(|i| !matches!(i.kind, PropKind::Event | PropKind::Component));
            if own || key.contains('.') {
                // O que não couber na caixa fica só no arquivo.
                let _ = self.property(id, class, key, value, path);
            }
        }
        let kept = self.ui.extension::<KeptProperties>().0.entry(id).or_default();
        kept.class = Some(class.to_string());
        kept.props = props;
        self.unknown.push(id);
        for child in obj.get("children").and_then(Value::as_array).into_iter().flatten() {
            self.node(child, Some(id), path)?;
        }
        Ok(id)
    }

    /// Guarda a propriedade como veio e avisa, quando o carregamento guarda o que não conhece; senão,
    /// devolve o erro.
    fn keep(&mut self, id: ComponentId, key: &str, value: &Value, error: Error) -> Result<()> {
        let Some(warnings) = self.warnings.as_mut() else { return Err(error) };
        warnings.push(error);
        self.ui.extension::<KeptProperties>().0.entry(id).or_default().props.push((key.to_string(), value.clone()));
        Ok(())
    }

    /// Uma propriedade do componente `id` (da classe `class`) pelo JSON.
    fn property(&mut self, id: ComponentId, class: &str, key: &str, value: &Value, path: &[String]) -> Result<()> {
        let fail = |message: String| Error::Property { path: path.join(" > "), property: key.to_string(), message };
        // "margins.left": 4
        if key.contains('.') {
            let v = value.as_f64().ok_or_else(|| fail(format!("esperado número, recebido {}", describe(value))))?;
            return self.ui.set_prop(id, key, v).map_err(|e| fail(e.to_string()));
        }
        let Some(info) = self.ui.prop_info(id, key) else {
            // Guardada como veio, para voltar ao arquivo quando o form for salvo: abrir e salvar
            // um form de outra versão não apaga o que ela gravou (o `method` da `ApiRoute`, que
            // virou `methods`). O aviso diz o que entrou no lugar.
            let message = match REPLACED.iter().find(|(c, old, _)| *c == class && *old == key) {
                Some((_, _, new)) => format!("a classe {class} não tem esta propriedade: ela virou `{new}` (o valor antigo fica no arquivo até você passá-lo para `{new}`)"),
                None => format!("a classe {class} não tem esta propriedade (o valor fica no arquivo, sem efeito)"),
            };
            return self.keep(id, key, value, fail(message));
        };
        let prop = to_prop(value, info.kind, self.ui.theme()).map_err(fail)?;
        if info.kind == PropKind::Component {
            if let PropValue::String(target) = prop {
                self.deferred.push((id, key.to_string(), target, path.join(" > ")));
            }
            return Ok(());
        }
        // Textos da tela: traduzidos para o idioma atual (o original fica lembrado).
        if matches!(prop, PropValue::String(_) | PropValue::List(_)) && aylis_core::i18n::TRANSLATABLE.contains(&key) {
            return self.ui.set_translated(id, key, prop).map_err(|e| fail(strip_property(e)));
        }
        self.ui.set_prop(id, key, prop).map_err(|e| fail(strip_property(e)))
    }

    /// Resolve as referências por nome depois que tudo existe.
    pub(crate) fn fixup(&mut self) -> Result<()> {
        for (id, property, target, path) in std::mem::take(&mut self.deferred) {
            if let Err(e) = self.ui.set_prop(id, &property, target.as_str()) {
                let error = Error::Property { path, property: property.clone(), message: strip_property(e) };
                // A referência a uma caixa (o dataset de uma classe nova) volta como veio.
                if self.warnings.is_some() { self.keep(id, &property, &Value::String(target), error)? } else { self.soft(error)? }
            }
        }
        for (id, property, source, field) in std::mem::take(&mut self.bindings) {
            let source = self.ui.resolve_reference(id, &source);
            self.ui.set_binding(id, &property, source, &field);
        }
        for (form, list) in std::mem::take(&mut self.views) {
            let views = load_views(self.ui, form, &list);
            self.ui.set_views(form, views);
        }
        Ok(())
    }
}

/// As vistas do JSON, com os valores no tipo de cada propriedade:
/// `[{ "name", "max_width", "min_width", "min_height", "max_height", "orientation",
/// "platforms": [...], "font_scale", "spacing_scale", "changes": { "componente": { "prop": valor,
/// "parent": "pnlRodape", "index": 0 } } }]` (só `name` é obrigatório). O que não existe mais
/// (componente, propriedade) fica de fora.
fn load_views(ui: &Ui, form: ComponentId, list: &Value) -> Vec<aylis_core::FormView> {
    use aylis_core::views::{INDEX, PARENT};
    let mut views = Vec::new();
    for v in list.as_array().into_iter().flatten() {
        let Some(name) = v.get("name").and_then(Value::as_str) else { continue };
        let number = |key: &str, default: f64| v.get(key).and_then(Value::as_f64).unwrap_or(default) as f32;
        let mut view = aylis_core::FormView::new(name, number("max_width", 0.0));
        view.min_width = number("min_width", 0.0);
        view.min_height = number("min_height", 0.0);
        view.max_height = number("max_height", 0.0);
        view.font_scale = number("font_scale", 1.0);
        view.spacing_scale = number("spacing_scale", 1.0);
        if let Some(o) = v.get("orientation").and_then(Value::as_str) {
            view.orientation = <aylis_core::ViewOrientation as aylis_core::PropEnum>::from_name(o).unwrap_or_default();
        }
        view.platforms = v.get("platforms").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        for (component, props) in v.get("changes").and_then(Value::as_object).into_iter().flatten() {
            let Some(id) = (if component.is_empty() { Some(form) } else { ui.find_in(form, component) }) else { continue };
            for (property, value) in props.as_object().into_iter().flatten() {
                let value = match property.as_str() {
                    PARENT => value.as_str().map(|s| PropValue::String(s.to_string())),
                    INDEX => value.as_i64().map(PropValue::Int),
                    _ => crate::prop_from_json(ui, id, property, value).ok(),
                };
                if let Some(value) = value {
                    view.changes.push(aylis_core::ViewChange { component: component.clone(), property: property.clone(), value });
                }
            }
        }
        views.push(view);
    }
    views
}

/// As vistas do form para o JSON (as condições e escalas só quando não são as de sempre).
fn save_views(views: &[aylis_core::FormView]) -> Value {
    let list: Vec<Value> = views
        .iter()
        .map(|v| {
            let mut changes = Map::new();
            for c in &v.changes {
                let entry = changes.entry(c.component.clone()).or_insert_with(|| Value::Object(Map::new()));
                if let Value::Object(props) = entry {
                    props.insert(c.property.clone(), from_prop(&c.value));
                }
            }
            let mut map = Map::new();
            map.insert("name".into(), Value::from(v.name.clone()));
            map.insert("max_width".into(), crate::value::number(v.max_width as f64));
            for (key, value, default) in [
                ("min_width", v.min_width, 0.0),
                ("min_height", v.min_height, 0.0),
                ("max_height", v.max_height, 0.0),
                ("font_scale", v.font_scale, 1.0),
                ("spacing_scale", v.spacing_scale, 1.0),
            ] {
                if value != default {
                    map.insert(key.into(), crate::value::number(value as f64));
                }
            }
            if v.orientation != aylis_core::ViewOrientation::Any {
                map.insert("orientation".into(), Value::from(aylis_core::PropEnum::name(v.orientation)));
            }
            if !v.platforms.is_empty() {
                map.insert("platforms".into(), Value::from(v.platforms.clone()));
            }
            map.insert("changes".into(), Value::Object(changes));
            Value::Object(map)
        })
        .collect();
    Value::Array(list)
}

fn structure(path: &str) -> impl Fn(String) -> Error + '_ {
    move |message| Error::Structure { path: path.to_string(), message }
}

/// A mensagem do core já cita a propriedade; aqui ela vai no campo próprio.
fn strip_property(e: aylis_core::Error) -> String {
    match e {
        aylis_core::Error::TypeMismatch { expected, got, .. } => format!("esperado {expected}, recebido {got}"),
        aylis_core::Error::InvalidValue { message, .. } => message,
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------

/// As propriedades trocadas de nome numa versão (a 0.x não converte os forms): (classe, antiga,
/// nova). O aviso ao abrir um form antigo diz a nova. Cada troca incompatível ganha uma linha.
const REPLACED: &[(&str, &str, &str)] = &[("ApiRoute", "method", "methods")];

/// Salva o componente e seus descendentes como documento JSON (formatado).
///
/// Só são gravadas as propriedades que diferem do padrão da classe. Eventos ligados
/// por closure não têm nome e ficam de fora; os ligados por nome são gravados.
pub fn save(ui: &Ui, root: ComponentId) -> Result<String> {
    let value = save_value(ui, root)?;
    Ok(crate::format::to_form_text(&value))
}

/// Como [`save`], devolvendo o valor JSON.
pub fn save_value(ui: &Ui, root: ComponentId) -> Result<Value> {
    let mut doc = Map::new();
    doc.insert("aylis".into(), Value::from(FORMAT_VERSION));
    doc.insert("root".into(), save_node(ui, root, &mut Vec::new())?);
    Ok(Value::Object(doc))
}

fn save_node(ui: &Ui, id: ComponentId, path: &mut Vec<String>) -> Result<Value> {
    let component = ui.component(id).ok_or_else(|| structure(&path.join(" > "))("componente inexistente".into()))?;
    let class = component.class_name();
    let name = ui.name(id).unwrap_or_default();
    path.push(if name.is_empty() { class.to_string() } else { name.to_string() });
    let here = path.join(" > ");

    if let Some(kept) = ui.extension_ref::<KeptProperties>().and_then(|k| k.0.get(&id)).filter(|k| k.class.is_some()) {
        let mut map = save_unknown(ui, id, kept);
        let children: Vec<Value> = ui.base_children(id).iter().map(|&c| save_node(ui, c, path)).collect::<Result<_>>()?;
        if !children.is_empty() {
            map.insert("children".into(), Value::Array(children));
        }
        path.pop();
        return Ok(Value::Object(map));
    }

    // Uma instância nova da classe dá os valores padrão.
    let create = ui
        .registry()
        .get(class)
        .ok_or_else(|| structure(&here)(format!("a classe {class} não está registrada; registre-a para poder salvar")))?
        .create;
    let defaults = create();

    let mut map = Map::new();
    map.insert("class".into(), Value::String(class.to_string()));
    if !name.is_empty() {
        map.insert("name".into(), Value::String(name.to_string()));
    }
    for info in ui.prop_infos(id) {
        if info.read_only || info.runtime {
            continue;
        }
        // O valor de uma propriedade ligada vem dos dados (o designer mostra o registro atual).
        if ui.binding(id, info.name).is_some() {
            continue;
        }
        // Com uma vista por largura ativa, grava o valor do form base (o da vista fica nela).
        let value = match ui.view_base(id, info.name) {
            Some(base) => base.clone(),
            None => ui.get_declared_prop(id, info.name).map_err(|source| Error::Component { path: here.clone(), source })?,
        };
        let json = match (&value, info.kind) {
            (PropValue::Event(None), _) => continue,
            (PropValue::Component(target), PropKind::Component) => {
                match target.and_then(|t| ui.reference_name(id, t)) {
                    Some(target_name) => Value::String(target_name),
                    None => continue,
                }
            }
            (PropValue::Event(Some(_)), _) => from_prop(&value),
            _ => {
                if read_prop(defaults.as_ref(), info.name).as_ref() == Some(&value) {
                    continue;
                }
                match (&value, info.kind) {
                    // O registro e a lista de registros vão como JSON de verdade (bom para merge).
                    (PropValue::String(text), PropKind::Record(_) | PropKind::RecordList(_)) => {
                        match serde_json::from_str::<Value>(text) {
                            Ok(v @ (Value::Array(_) | Value::Object(_))) => v,
                            _ => from_prop(&value),
                        }
                    }
                    _ => from_prop(&value),
                }
            }
        };
        map.insert(info.name.to_string(), json);
    }
    if let Some(kept) = ui.extension_ref::<KeptProperties>().and_then(|k| k.0.get(&id)) {
        for (key, value) in &kept.props {
            map.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }

    if !ui.bindings(id).is_empty() {
        let mut list = Map::new();
        for b in ui.bindings(id) {
            let mut item = Map::new();
            if let Some(name) = b.source.and_then(|s| ui.reference_name(id, s)) {
                item.insert("source".into(), Value::String(name));
            }
            item.insert("field".into(), Value::String(b.path.clone()));
            list.insert(b.property.clone(), Value::Object(item));
        }
        map.insert("bindings".into(), Value::Object(list));
    }
    if !ui.views(id).is_empty() {
        map.insert("views".into(), save_views(ui.views(id)));
    }

    // O conteúdo de um Frame é o form dele (fica no arquivo do form, não aqui).
    // Com uma vista ativa que mudou componentes de contêiner, os filhos do base.
    let own: Vec<ComponentId> = if class == "Frame" { Vec::new() } else { ui.base_children(id) };
    let children: Vec<Value> = own.iter().map(|&c| save_node(ui, c, path)).collect::<Result<_>>()?;
    if !children.is_empty() {
        map.insert("children".into(), Value::Array(children));
    }
    path.pop();
    Ok(Value::Object(map))
}
