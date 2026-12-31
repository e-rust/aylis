//! Acesso tipado aos componentes: cada form vira uma struct com um campo por componente, e
//! cada componente tem as propriedades com o tipo certo (`self.pnlLateral.visible(ui)`), sem
//! procurar pelo nome em texto.
//!
//! As classes e propriedades vêm de `crates/aylis/components.json` (o catálogo do registro;
//! veja `aylis_json::catalog`). A geração escreve em `generated/components` as classes dos
//! componentes que os forms usam e a struct de cada form.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use crate::Project;

/// O tipo de uma propriedade no código.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bool,
    Int,
    Float,
    Text,
    /// Uma referência a outro componente: o tipo do componente (vai pelo id).
    Component,
    /// A cor (o `Color`: RGBA ou um nome do tema).
    Color,
    /// As margens (`margins`, `padding`): o tipo `Bounds` de cada cliente.
    Bounds,
    /// Um ícone (`icon`, `left_icon`...: o texto `pacote:nome` ou o caminho de uma imagem): o
    /// `IconRef`, que aceita as constantes `aylis::icons::material::ADD`.
    Icon,
    /// Um enum: o nome do tipo (em [`Model::enums`]).
    Enum(String),
    /// Um conjunto: o nome do tipo do elemento (um enum, em [`Model::enums`]).
    Set(String),
    /// Uma data, uma hora, ou o dia e a hora (no fio, o texto ISO; vazio = nenhum).
    Date,
    Time,
    DateTime,
    /// Uma lista de textos, de números ou de cores (no fio, separados por `;`).
    List,
    NumberList,
    ColorList,
    /// A sombra, a curva de suavização e os pontos (no fio, o texto de sempre).
    Shadow,
    Easing,
    PointList,
    /// Um registro e uma lista de registros (no fio, o JSON; em [`Model::records`]).
    Record(String),
    RecordList(String),
}

/// O que um evento leva, para o handler tipado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EventKind {
    /// Nada: o handler recebe só quem disparou.
    None,
    Pointer,
    Wheel,
    Gesture,
    Swipe,
    Key,
    DateRange,
    /// Um valor (o texto, um número, uma data, um enum...).
    Value(Kind),
}

/// A assinatura tipada de um handler: a classe de quem dispara (`None`: componentes de classes
/// diferentes ligados ao mesmo handler) e o que o evento leva.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HandlerSig {
    pub sender: Option<String>,
    pub arg: EventKind,
}

/// A assinatura tipada do handler ligado a `events` (a classe e o evento de cada ligação):
/// só quando todos os eventos declaram o que levam e levam o mesmo. Os não declarados (e os
/// eventos que perguntam sem tipo, como o `on_close_query`) ficam com a assinatura de sempre
/// (`None`); o `on_key_down`, pergunta com o `KeyEvent`, é tipado e ainda responde.
pub(crate) fn handler_signature(events: &[(String, String)]) -> Option<HandlerSig> {
    if events.is_empty() {
        return None;
    }
    let catalog = catalog();
    let mut arg: Option<EventKind> = None;
    let mut sender: Option<String> = Some(events[0].0.clone());
    for (class, event) in events {
        let kind = catalog.event_kind(class, event)?;
        if arg.as_ref().is_some_and(|a| *a != kind) {
            return None;
        }
        arg = Some(kind);
        if sender.as_deref() != Some(class.as_str()) {
            sender = None;
        }
    }
    Some(HandlerSig { sender, arg: arg? })
}

/// Os registros de evento que o `aylis::prelude` não traz: vão pelo `aylis::controls`. O teste
/// `every_event_record_resolves_in_rust` confere contra o prelude. O `ProcessInfo` também volta
/// num método (o `ProcessWatcher.list`), que gera o registro tipado com o mesmo nome: no prelude,
/// os dois colidiriam.
const EVENT_RECORDS_OUTSIDE_PRELUDE: [&str; 7] = ["AudioLevel", "BluetoothDevice", "ChartClick", "MapMarkerMove", "MapPoint", "ProcessInfo", "Trade"];

/// O tipo do que o evento leva, em Rust (`None`: o evento não leva nada).
fn rust_event_ty(arg: &EventKind) -> Option<String> {
    let catalog = catalog();
    Some(match arg {
        EventKind::None => return None,
        EventKind::Pointer => "aylis::prelude::PointerEvent".into(),
        EventKind::Wheel => "aylis::prelude::WheelEvent".into(),
        EventKind::Gesture => "aylis::prelude::GestureEvent".into(),
        EventKind::Swipe => "aylis::prelude::SwipeEvent".into(),
        EventKind::Key => "aylis::prelude::KeyEvent".into(),
        EventKind::DateRange => "aylis::prelude::DateRange".into(),
        // O registro de um evento (o texto com o JSON): a struct do framework, no prelude; as
        // que ficam fora dele, pelo `aylis::controls`.
        EventKind::Value(Kind::Record(n)) if n == "AudioLevel" => "aylis::media::AudioLevel".into(),
        EventKind::Value(Kind::Record(n)) if EVENT_RECORDS_OUTSIDE_PRELUDE.contains(&n.as_str()) => format!("aylis::controls::{n}"),
        EventKind::Value(Kind::Record(n)) => format!("aylis::prelude::{n}"),
        EventKind::Value(k) => rust_ty(k, &catalog.enums),
    })
}

/// Os parâmetros do handler tipado em Rust, depois do `&mut self`: `ui`, `sender` (o handle da
/// classe) e, quando o evento leva algo, `value`.
pub(crate) fn rust_handler_params(sig: &HandlerSig) -> String {
    let sender = sig.sender.as_ref().map_or("ComponentId".to_string(), |c| format!("crate::generated::{c}"));
    match rust_event_ty(&sig.arg) {
        Some(t) => format!("ui: &mut Ui, sender: {sender}, value: {t}"),
        None => format!("ui: &mut Ui, sender: {sender}"),
    }
}

/// O catálogo de um projeto noutro Aylis, com a marca de qual é.
type InUse = (*const serde_json::Map<String, Value>, std::sync::Arc<Catalog>);

thread_local! {
    /// O do projeto que está sendo gerado ([`use_catalog_of`]); `None`: o destas ferramentas.
    static IN_USE: std::cell::RefCell<Option<InUse>> = const { std::cell::RefCell::new(None) };
}

/// As assinaturas dos handlers passam a sair do catálogo do Aylis do projeto.
pub(crate) fn use_catalog_of(project: &Project) {
    let other = crate::catalog::other(project);
    IN_USE.with(|c| {
        let mut c = c.borrow_mut();
        let key = other.as_ref().map(|o| std::sync::Arc::as_ptr(&o.classes));
        if c.as_ref().map(|(k, _)| *k) != key {
            *c = other.map(|o| (std::sync::Arc::as_ptr(&o.classes), std::sync::Arc::new(Catalog::from_map((*o.classes).clone()))));
        }
    });
}

/// O catálogo, lido uma vez por processo (a geração pede a assinatura de cada handler).
fn catalog() -> std::sync::Arc<Catalog> {
    static CATALOG: std::sync::Mutex<Option<std::sync::Arc<Catalog>>> = std::sync::Mutex::new(None);
    if let Some(c) = IN_USE.with(|c| c.borrow().as_ref().map(|(_, c)| c.clone())) {
        return c;
    }
    let mut c = CATALOG.lock().unwrap_or_else(|e| e.into_inner());
    c.get_or_insert_with(|| std::sync::Arc::new(Catalog::load())).clone()
}

#[derive(Clone, Debug)]
struct Prop {
    name: String,
    kind: Kind,
    read_only: bool,
}

/// Um enum do acesso tipado: os valores e, quando existe, o tipo Rust dele no `aylis::prelude`
/// (o mesmo tipo do framework, ou um gerado).
#[derive(Clone, Debug, PartialEq, Eq)]
struct EnumDef {
    values: Vec<String>,
    rust: Option<String>,
    /// O tipo Rust do conjunto que usa este enum como elemento (`Anchors` do `Anchor`).
    rust_set: Option<String>,
    /// De onde vêm os valores do projeto (os do catálogo são só os do Aylis): veja
    /// [`project_names`].
    names: Option<ProjectNames>,
}

/// Os enums com nomes do projeto: os valores mudam com os temas e os forms dele.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ProjectNames {
    /// As variantes do tema para a classe (o `style`).
    Style(String),
    /// Os temas (o `theme`).
    Theme,
    /// Os forms (o `form` do Frame, o `item_form` da lista).
    Form,
}

/// Nomes que um enum não pode ter: os tipos que os clientes e o gerado já usam.
const RESERVED_TYPES: [&str; 22] = [
    "Color", "Bounds", "Ref", "Component", "Form", "Handle", "Ui", "PropValue", "ComponentId", "Error", "Result", "Option", "String", "Vec", "Event", "Aylis", "Json",
    "Object", "Enum", "List", "Map", "Set",
];

/// O catálogo: as propriedades de cada classe, na ordem do Object Inspector, e os enums.
pub struct Catalog {
    map: serde_json::Map<String, Value>,
    /// `(classe, propriedade)` (ou `(classe, "método.argumento")`) → o nome do enum.
    enum_of: std::collections::HashMap<(String, String), String>,
    enums: BTreeMap<String, EnumDef>,
    /// Os registros (`$records` do catálogo): o nome e os campos (o tipo de cada um).
    records: BTreeMap<String, Vec<(String, Kind)>>,
}

/// `enum(WindowState:normal|maximized)` → (é conjunto, o tipo Rust, os valores).
fn enum_spec(text: &str) -> Option<(bool, String, Vec<String>)> {
    let (set, rest) = if let Some(r) = text.strip_prefix("enum(") {
        (false, r)
    } else {
        (true, text.strip_prefix("set(")?)
    };
    let inner = rest.strip_suffix(')')?;
    let (ty, values) = inner.split_once(':').unwrap_or(("", inner));
    let values: Vec<String> = values.split('|').filter(|v| !v.is_empty()).map(str::to_string).collect();
    // O `font_weight` é o `FontWeight` do núcleo (com o `default` como `None`), e não um enum
    // gerado com outros nomes (`Semibold` × `SemiBold`).
    let ty = if !set && ty.is_empty() && values.iter().map(String::as_str).eq(aylis_core::FONT_WEIGHTS) { "FontWeight" } else { ty };
    (!values.is_empty()).then(|| (set, ty.to_string(), values))
}

/// Os tipos do núcleo que o catálogo usa como `Option<T>`: o primeiro valor (`default`) é o
/// `None`, porque o tipo não o tem (o peso "do pai" não é um peso).
const OPTIONAL_CORE_ENUMS: [&str; 1] = ["FontWeight"];

/// Um argumento de método do catálogo (`path:string`, `string`, `orientation:enum(T:a|b)`):
/// o nome (vazio, sem nome) e o tipo.
fn split_arg(arg: &str) -> (&str, &str) {
    if arg.starts_with("enum(") || arg.starts_with("set(") {
        return ("", arg);
    }
    arg.split_once(':').unwrap_or(("", arg))
}

/// O tipo sem o `:ro` do fim (`enum(..):ro` → `enum(..)`, `float:ro` → `float`).
fn split_ro(text: &str) -> (&str, bool) {
    match text.strip_suffix(":ro") {
        Some(t) => (t, true),
        None => (text, false),
    }
}

/// O nome do elemento de um conjunto (`Anchors` → `Anchor`).
fn singular(name: &str) -> String {
    name.strip_suffix('s').filter(|n| !n.is_empty()).unwrap_or(name).to_string()
}

impl Catalog {
    /// O do Aylis destas ferramentas (`crates/aylis/components.json`; vazio se não houver).
    pub fn load() -> Catalog {
        Catalog::from_map((*crate::catalog::own()).clone())
    }

    /// O catálogo para o projeto, o do Aylis dele ([`crate::catalog`]): num console ou serviço em Rust sem a tela, o `Form` (que todo
    /// projeto tem no acesso tipado) sai sem propriedades nem métodos, porque os tipos deles
    /// (`FormPosition`, `BorderStyle`...) são dos controles, que não entram no programa.
    fn for_project(project: &Project) -> Catalog {
        let mut catalog = crate::catalog::other(project).map_or_else(Catalog::load, |o| Catalog::from_map((*o.classes).clone()));
        if !crate::codegen::uses_window(project) {
            if let Some(form) = catalog.map.get_mut("Form").and_then(Value::as_object_mut) {
                form.clear();
            }
        }
        catalog
    }

    fn from_map(map: serde_json::Map<String, Value>) -> Catalog {
        // Os enums de todas as classes: o nome é o do tipo Rust (ou o da propriedade). Dois
        // enums com o mesmo nome e valores diferentes ficam com o nome da classe na frente.
        // `$records` não é classe.
        let classes: BTreeSet<String> = map.iter().filter(|(k, v)| v.is_object() && !k.starts_with('$')).map(|(k, _)| k.clone()).collect();
        let mut enum_of = std::collections::HashMap::new();
        let mut enums: BTreeMap<String, EnumDef> = BTreeMap::new();
        for (class, props) in map.iter().filter(|(k, _)| !k.starts_with('$')).filter_map(|(k, v)| v.as_object().map(|o| (k, o))) {
            for (key, value) in props {
                let Some(text) = value.as_str() else { continue };
                // As propriedades e os argumentos dos métodos (`resize(width:int)`).
                let mut found: Vec<(String, String, &str)> = Vec::new();
                if let Some((name, rest)) = key.split_once('(') {
                    for (i, arg) in rest.strip_suffix(')').unwrap_or(rest).split(',').filter(|a| !a.is_empty()).enumerate() {
                        let (param, kind) = split_arg(arg);
                        let param = if param.is_empty() { format!("a{}", i + 1) } else { param.to_string() };
                        found.push((format!("{name}.{param}"), param, kind));
                    }
                    if let Some((_, ret)) = text.split_once(':') {
                        found.push((format!("{name}()"), name.to_string(), ret));
                    }
                } else {
                    found.push((key.clone(), key.clone(), split_ro(text).0));
                }
                for (slot, base, kind) in found {
                    let Some((set, rust, values)) = enum_spec(kind) else { continue };
                    let rust = (!rust.is_empty()).then_some(rust);
                    let mut name = match (&rust, set) {
                        (Some(r), true) => singular(r),
                        (Some(r), false) => r.clone(),
                        (None, true) => singular(&pascal(&base)),
                        (None, false) => pascal(&base),
                    };
                    if classes.contains(&name) || RESERVED_TYPES.contains(&name.as_str()) {
                        name.push_str("Kind");
                    }
                    let def = EnumDef { values, rust: if set { None } else { rust.clone() }, rust_set: if set { rust.clone() } else { None }, names: None };
                    // O mesmo nome com outros valores: o da classe na frente (sem o tipo Rust, que
                    // ficaria ambíguo).
                    if enums.get(&name).is_some_and(|d| d.values != def.values) {
                        name = format!("{class}{name}");
                        let def = EnumDef { rust: None, rust_set: None, ..def.clone() };
                        while enums.get(&name).is_some_and(|d| d.values != def.values) {
                            name.push('_');
                        }
                        enums.entry(name.clone()).or_insert(def);
                    } else {
                        let entry = enums.entry(name.clone()).or_insert_with(|| def.clone());
                        // O mesmo enum, visto como elemento de um conjunto e sozinho.
                        if entry.rust.is_none() {
                            entry.rust = def.rust.clone();
                        }
                        if entry.rust_set.is_none() {
                            entry.rust_set = def.rust_set.clone();
                        }
                    }
                    enum_of.insert((class.clone(), slot), name);
                }
            }
        }
        // Os nomes do projeto: o `style` de cada classe (um enum por classe), o `theme` e as
        // referências a form, com os valores do Aylis (`$styles`, `$themes`); o gerador junta
        // os do projeto ([`project_names`]). O primeiro valor, vazio, é o padrão.
        let strings = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_array).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default() };
        let free = |name: String, enums: &BTreeMap<String, EnumDef>| {
            let mut name = name;
            while classes.contains(&name) || RESERVED_TYPES.contains(&name.as_str()) || enums.contains_key(&name) {
                name.push_str("Name");
            }
            name
        };
        let theme_enum = free("ThemeName".into(), &enums);
        let form_enum = free("FormName".into(), &enums);
        let mut uses_theme = false;
        let mut uses_form = false;
        for (class, props) in map.iter().filter(|(k, _)| !k.starts_with('$')).filter_map(|(k, v)| v.as_object().map(|o| (k, o))) {
            for (key, value) in props.iter().filter(|(k, _)| !k.contains('(')) {
                match value.as_str().map(|t| split_ro(t).0) {
                    Some("style") => {
                        let name = free(format!("{class}Style"), &enums);
                        let values = std::iter::once(String::new()).chain(strings(map.get("$styles").and_then(|s| s.get(class)))).collect();
                        enums.insert(name.clone(), EnumDef { values, rust: None, rust_set: None, names: Some(ProjectNames::Style(class.clone())) });
                        enum_of.insert((class.clone(), key.clone()), name);
                    }
                    Some("theme") => {
                        uses_theme = true;
                        enum_of.insert((class.clone(), key.clone()), theme_enum.clone());
                    }
                    Some("form") => {
                        uses_form = true;
                        enum_of.insert((class.clone(), key.clone()), form_enum.clone());
                    }
                    _ => {}
                }
            }
        }
        if uses_theme {
            let values = std::iter::once(String::new()).chain(strings(map.get("$themes"))).collect();
            enums.insert(theme_enum, EnumDef { values, rust: None, rust_set: None, names: Some(ProjectNames::Theme) });
        }
        if uses_form {
            enums.insert(form_enum, EnumDef { values: vec![String::new()], rust: None, rust_set: None, names: Some(ProjectNames::Form) });
        }
        // Os registros (o resultado dos métodos com campos: `Screen.monitors`).
        let mut catalog = Catalog { map, enum_of, enums, records: BTreeMap::new() };
        let records: Vec<(String, Vec<(String, String)>)> = catalog
            .map
            .get("$records")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(name, fields)| {
                        let fields = fields.as_object().map(|f| f.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
                        (name.clone(), fields)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (name, fields) in records {
            let slot_class = format!("$record:{name}");
            for (f, k) in &fields {
                let Some((set, rust, values)) = enum_spec(k) else { continue };
                let rust = (!rust.is_empty()).then_some(rust);
                let mut enum_name = match (&rust, set) {
                    (Some(r), true) => singular(r),
                    (Some(r), false) => r.clone(),
                    (None, true) => singular(&format!("{name}{}", pascal(f))),
                    (None, false) => format!("{name}{}", pascal(f)),
                };
                let def = EnumDef { values, rust: if set { None } else { rust.clone() }, rust_set: if set { rust.clone() } else { None }, names: None };
                if catalog.enums.get(&enum_name).is_some_and(|d| d.values != def.values) {
                    enum_name = format!("{name}{enum_name}");
                }
                catalog.enums.entry(enum_name.clone()).or_insert(def);
                catalog.enum_of.insert((slot_class.clone(), f.clone()), enum_name);
            }
            let kinds = fields.into_iter().map(|(f, k)| {
                let kind = catalog.kind(&slot_class, &f, &k);
                (f, kind)
            }).collect();
            catalog.records.insert(name, kinds);
        }
        // A tecla física do `KeyEvent` (`event_record`): não é propriedade de classe, então não
        // vem do catálogo. O Rust usa o `KeyCode` do framework.
        let values = aylis_core::KeyCode::all().into_iter().map(|k| k.name()).collect();
        catalog.enums.entry(KEY_CODE.into()).or_insert(EnumDef { values, rust: Some(KEY_CODE.into()), rust_set: None, names: None });
        catalog
    }

    /// O tipo de uma propriedade (ou argumento) no código.
    fn kind(&self, class: &str, slot: &str, text: &str) -> Kind {
        match text {
            "bool" => Kind::Bool,
            "int" => Kind::Int,
            "float" => Kind::Float,
            "color" => Kind::Color,
            "bounds" => Kind::Bounds,
            "component" => Kind::Component,
            "date" => Kind::Date,
            "time" => Kind::Time,
            "datetime" => Kind::DateTime,
            "list" => Kind::List,
            "numbers" => Kind::NumberList,
            "colors" => Kind::ColorList,
            "shadow" => Kind::Shadow,
            "easing" => Kind::Easing,
            "points" => Kind::PointList,
            // O ícone de uma propriedade (`icon`, `left_icon`; a mesma regra do seletor de ícones
            // do Inspetor), não o de um registro ou de um argumento.
            "string" if !class.starts_with('$') && is_icon_slot(slot) => Kind::Icon,
            t if t.starts_with("record(") => Kind::Record(t["record(".len()..].trim_end_matches(')').to_string()),
            t if t.starts_with("records(") => Kind::RecordList(t["records(".len()..].trim_end_matches(')').to_string()),
            "style" | "theme" | "form" => self.enum_of.get(&(class.to_string(), slot.to_string())).map_or(Kind::Text, |n| Kind::Enum(n.clone())),
            t if t.starts_with("enum(") || t.starts_with("set(") => match self.enum_of.get(&(class.to_string(), slot.to_string())) {
                Some(name) if t.starts_with("set(") => Kind::Set(name.clone()),
                Some(name) => Kind::Enum(name.clone()),
                None => Kind::Text,
            },
            _ => Kind::Text,
        }
    }

    /// O que o evento `event` da classe leva, quando o componente declara (`"event:float"`;
    /// num evento-pergunta, depois dos campos: `"question:key;event:key"`).
    fn event_kind(&self, class: &str, event: &str) -> Option<EventKind> {
        let text = declared_event(self.map.get(class)?.get(event)?.as_str()?)?;
        Some(match text {
            "none" => EventKind::None,
            "pointer" => EventKind::Pointer,
            "wheel" => EventKind::Wheel,
            "gesture" => EventKind::Gesture,
            "swipe" => EventKind::Swipe,
            "key" => EventKind::Key,
            "daterange" => EventKind::DateRange,
            "string" => EventKind::Value(Kind::Text),
            other => match self.kind(class, event, other) {
                // Os tipos que o `EventValue` do Rust sabe tirar do evento.
                k @ (Kind::Bool | Kind::Int | Kind::Float | Kind::Color | Kind::Bounds | Kind::Date | Kind::Time | Kind::DateTime | Kind::List | Kind::Component | Kind::Enum(_) | Kind::Shadow | Kind::Easing | Kind::Record(_)) => EventKind::Value(k),
                _ => return None,
            },
        })
    }

    /// A classe está no catálogo (sem montar a lista das propriedades: o filtro de cada componente
    /// de cada form montava, 50 mil vezes no ERP de 1009 forms).
    fn has(&self, class: &str) -> bool {
        self.map.get(class).is_some_and(Value::is_object)
    }

    /// A classe do catálogo mais parecida com `class`: a que está contida no nome
    /// (`ImageView` → `Image`) ou a de menos letras trocadas (até 3).
    fn closest(&self, class: &str) -> Option<String> {
        let names: Vec<&String> = self.map.iter().filter(|(k, v)| v.is_object() && !k.starts_with('$')).map(|(k, _)| k).collect();
        let lower = class.to_lowercase();
        if let Some(inside) = names.iter().filter(|n| lower.contains(&n.to_lowercase()) || n.to_lowercase().contains(&lower)).max_by_key(|n| n.len()) {
            return Some((*inside).clone());
        }
        let distance = |a: &str, b: &str| {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            let mut row: Vec<usize> = (0..=b.len()).collect();
            for i in 1..=a.len() {
                let mut prev = row[0];
                row[0] = i;
                for j in 1..=b.len() {
                    let cur = row[j];
                    row[j] = (row[j] + 1).min(row[j - 1] + 1).min(prev + usize::from(a[i - 1] != b[j - 1]));
                    prev = cur;
                }
            }
            row[b.len()]
        };
        names.into_iter().map(|n| (distance(&lower, &n.to_lowercase()), n)).filter(|(d, _)| *d <= 3).min_by_key(|(d, _)| *d).map(|(_, n)| n.clone())
    }

    /// Muda quando o catálogo muda (os pedaços gerados com outro catálogo não valem).
    fn stamp(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&self.map).unwrap_or_default().hash(&mut h);
        format!("{:016x}", h.finish())
    }

    fn props(&self, class: &str) -> Option<Vec<Prop>> {
        let map = self.map.get(class)?.as_object()?;
        Some(
            map.iter()
                .filter(|(name, _)| !name.contains('('))
                .filter_map(|(name, kind)| {
                    let text = kind.as_str()?;
                    // Os eventos-pergunta (`"on_close_query": "question:can_close"`) não são propriedades.
                    if text.starts_with("question") || text == "coalesce" {
                        return None;
                    }
                    let (kind, read_only) = split_ro(text);
                    Some(Prop { name: name.clone(), kind: self.kind(class, name, kind), read_only })
                })
                .collect(),
        )
    }

    /// Os métodos (`"resize(width:int,height:int)": "invoke:bool"`; o argumento sem nome
    /// vem só com o tipo, `"move_to_monitor(int)"`).
    fn methods(&self, class: &str) -> Vec<Method> {
        let Some(map) = self.map.get(class).and_then(Value::as_object) else { return Vec::new() };
        map.iter()
            .filter_map(|(key, value)| {
                let (name, rest) = key.split_once('(')?;
                let (mut args, mut params) = (Vec::new(), Vec::new());
                for (i, arg) in rest.strip_suffix(')').unwrap_or(rest).split(',').filter(|a| !a.is_empty()).enumerate() {
                    let (param, kind) = split_arg(arg);
                    let slot = format!("{name}.{}", if param.is_empty() { format!("a{}", i + 1) } else { param.to_string() });
                    args.push(self.kind(class, &slot, kind));
                    // Só um identificador simples vira nome (o resto, o `a1` de sempre).
                    let ok = !param.is_empty() && param.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && param.starts_with(|c: char| c.is_ascii_lowercase());
                    params.push(if ok { param.to_string() } else { format!("a{}", i + 1) });
                }
                let (via, ret) = value.as_str()?.split_once(':')?;
                let returns = (ret != "void").then(|| self.kind(class, &format!("{name}()"), ret));
                Some(Method { name: name.to_string(), args, params, via: via.to_string(), returns })
            })
            .collect()
    }
}

/// Um método: pelo `invoke` ou por um comando (`media`, `execute`, `show`, `close`).
#[derive(Clone, Debug)]
struct Method {
    name: String,
    args: Vec<Kind>,
    /// O nome de cada argumento (do catálogo; sem nome, `a1`, `a2`...).
    params: Vec<String>,
    via: String,
    returns: Option<Kind>,
}

impl Method {
    fn arg_names(&self) -> Vec<String> {
        self.params.clone()
    }
}

/// Um form: o nome e os componentes (nome e classe), juntando as variantes por plataforma.
#[derive(Clone)]
struct FormModel {
    name: String,
    components: Vec<(String, String)>,
    /// O módulo do arquivo do form (`forms/clientes.json` → `clientes`).
    module: String,
    /// Os componentes que só existem em algumas variantes (no código, opcionais).
    optional: BTreeSet<String>,
    /// Cada `VirtualList` e as peças do modelo da linha dela (os componentes de dentro):
    /// o acesso tipado da linha (`lstMusicas_row(ui, i).lblTitulo`; decidido em 21/11).
    lists: Vec<(String, Vec<(String, Vec<String>)>)>,
    /// A classe da raiz (`Form`, `DataModule`, `Frame`): o `sender` do `on_create` dela.
    root: String,
}

/// O modelo de um form, lido do disco.
fn form_model(project: &Project, entry: &crate::FormEntry, files: &mut crate::FormFiles) -> Result<FormModel, String> {
    {
        let mut model = FormModel { name: entry.name.clone(), components: Vec::new(), module: crate::codegen::module_name(&entry.file), optional: BTreeSet::new(), lists: Vec::new(), root: String::new() };
        let mut each: Vec<BTreeSet<String>> = Vec::new();
        for (_, layout) in project.read_entry_variants(entry, files)? {
            let doc: Value = serde_json::from_str(layout.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", entry.file))?;
            let root = doc.get("root").unwrap_or(&doc);
            if let Some(name) = root.get("name").and_then(Value::as_str) {
                model.name = name.to_string();
            }
            if let Some(class) = root.get("class").and_then(Value::as_str) {
                model.root = class.split('.').next().unwrap_or(class).to_string();
            }
            let mut mine = Vec::new();
            for child in root.get("children").and_then(Value::as_array).into_iter().flatten() {
                walk(child, &mut mine);
                virtual_lists(child, &mut model.lists);
            }
            each.push(mine.iter().map(|(n, _)| n.clone()).collect());
            for c in mine {
                if !model.components.iter().any(|(n, _)| *n == c.0) {
                    model.components.push(c);
                }
            }
        }
        model.optional = model.components.iter().map(|(n, _)| n.clone()).filter(|n| each.iter().any(|v| !v.contains(n))).collect();
        Ok(model)
    }
}

/// As `VirtualList` de um nó e as peças do modelo de cada uma (os componentes com nome de
/// dentro dela), sem repetir a lista (as variantes de plataforma).
fn virtual_lists(node: &Value, out: &mut Vec<(String, Vec<(String, Vec<String>)>)>) {
    let class = node.get("class").and_then(Value::as_str).unwrap_or_default();
    let name = node.get("name").and_then(Value::as_str).unwrap_or_default();
    // O `DataRepeater` é um `VirtualList` ligado a um dataset: a mesma linha tipada (22/11).
    if matches!(class.split('.').next(), Some("VirtualList" | "DataRepeater")) && crate::is_identifier(name) {
        // Cada filho direto é um modelo de linha, com as peças dele.
        let mut models = Vec::new();
        for child in node.get("children").and_then(Value::as_array).into_iter().flatten() {
            let mut parts = Vec::new();
            walk(child, &mut parts);
            let model = child.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            models.push((model, parts.into_iter().map(|(n, _)| n).collect()));
        }
        if !out.iter().any(|(n, _)| n == name) {
            out.push((name.to_string(), models));
        }
        return;
    }
    for child in node.get("children").and_then(Value::as_array).into_iter().flatten() {
        virtual_lists(child, out);
    }
}

fn walk(node: &Value, out: &mut Vec<(String, String)>) {
    let name = node.get("name").and_then(Value::as_str).unwrap_or_default();
    let class = node.get("class").and_then(Value::as_str).unwrap_or_default();
    let base = class.split('.').next().unwrap_or(class);
    if !name.is_empty() && !base.is_empty() && crate::is_identifier(name) && !out.iter().any(|(n, _)| n == name) {
        out.push((name.to_string(), base.to_string()));
    }
    for child in node.get("children").and_then(Value::as_array).into_iter().flatten() {
        walk(child, out);
    }
}

/// O código Rust das linhas tipadas das `VirtualList` de um form: as structs e os métodos
/// (`lstX_row(ui, i)`, `lstX_row_of(ui, componente)`), iguais no form e nos `Components`.
struct ListRows {
    types: String,
    methods: String,
}

fn rust_list_rows(f: &FormModel, ty: &str, optional: &dyn Fn(&str) -> bool) -> ListRows {
    let mut out = ListRows { types: String::new(), methods: String::new() };
    let class_of = |n: &str| f.components.iter().find(|(c, _)| c == n).map(|(_, k)| k.clone());
    for (list, models) in &f.lists {
        if optional(list) || RUST_FORM_FIELDS.contains(&list.as_str()) {
            continue;
        }
        // Um modelo: `lstX_row`. Vários: um por modelo, `lstX_<modelo>` (`None` no item de outro).
        let several = models.len() > 1;
        for (model, parts) in models {
            // Só com as peças sempre presentes (uma variante sem elas não teria a linha).
            let parts: Vec<(&String, String)> = parts.iter().filter(|p| !optional(p)).filter_map(|p| Some((p, class_of(p)?))).collect();
            if parts.is_empty() || (several && !crate::is_identifier(model)) {
                continue;
            }
            let (row, method) = if several {
                (format!("{ty}{}{}Row", pascal(list), pascal(model)), format!("{}_{}", rust_ident(list), model))
            } else {
                (format!("{ty}{}Row", pascal(list)), format!("{}_row", rust_ident(list)))
            };
            out.types.push_str(&format!("/// Uma linha do `{list}` (as cópias das peças do modelo na linha do item `index`).\n#[derive(Clone, Copy, Debug)]\npub struct {row} {{\n    pub index: usize,\n"));
            for (p, class) in &parts {
                out.types.push_str(&format!("    pub {}: {class},\n", rust_ident(p)));
            }
            out.types.push_str("}\n\n");
            let fields: String = parts
                .iter()
                .map(|(p, class)| format!("            {f}: {class} {{ id: aylis::prelude::VirtualList::part(ui, self.{l}.id, index, self.{f}.id)? }},\n", f = rust_ident(p), l = rust_ident(list)))
                .collect();
            out.methods.push_str(&format!(
                "    /// A linha do item `index` do `{list}` (no `on_bind`, as peças daquele item); `None`\n\
                 \x20   /// fora da tela{other}.\n\
                 \x20   pub fn {method}(&self, ui: &Ui, index: usize) -> Option<{row}> {{\n        Some({row} {{\n            index,\n{fields}        }})\n    }}\n\n\
                 \x20   /// A linha do `{list}` em que está `component` (quem disparou um clique dentro da linha).\n\
                 \x20   pub fn {method}_of(&self, ui: &Ui, component: ComponentId) -> Option<{row}> {{\n        let index = aylis::prelude::VirtualList::index_of(ui, self.{l}.id, component)?;\n        self.{method}(ui, index)\n    }}\n\n",
                l = rust_ident(list),
                other = if several { " ou com outro modelo" } else { "" }
            ));
        }
    }
    out
}

/// O arquivo gerado (relativo à pasta do código).
pub const FILE: &str = "generated/components.rs";

/// Uma propriedade de ícone (`icon`, `left_icon`, `window_icon`): a regra do seletor de ícones do
/// Inspetor. Os argumentos de método (`set.a1`) e os resultados (`x()`) ficam de fora.
fn is_icon_slot(slot: &str) -> bool {
    (slot == "icon" || slot.ends_with("_icon")) && slot.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `font_size` → `FontSize`.
pub(crate) fn pascal(name: &str) -> String {
    name.split('_').filter(|p| !p.is_empty()).map(|p| p[..1].to_uppercase() + &p[1..]).collect()
}

/// `PaintCanvas` → `paint_canvas`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// Os nomes dos valores de um enum como identificadores no estilo de `style`
/// (`full_screen` → `FullScreen`), sem repetir.
fn variants(values: &[String], style: fn(&str) -> String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let mut name = style(v);
        while out.contains(&name) {
            name.push('_');
        }
        out.push(name);
    }
    out
}

/// As palavras de um valor (`top-left`, `full_screen`, `2x` → `top`, `left` / `full`, `screen` / `2x`).
/// O camelCase também separa (`frmOutro` → `frm`, `Outro`: o nome de um form vira `FRM_OUTRO`).
fn words(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in value.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let mut word = String::new();
        let mut prev_lower = false;
        for c in chunk.chars() {
            if c.is_ascii_uppercase() && prev_lower && !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            prev_lower = c.is_ascii_lowercase();
            word.push(c);
        }
        out.push(word);
    }
    out
}

/// `full_screen` → `FullScreen` (`2x` → `N2x`; vazio, o padrão do `style` e do `theme` → `Default`).
fn variant_pascal(value: &str) -> String {
    let name: String = words(value).iter().map(|w| w[..1].to_uppercase() + &w[1..]).collect();
    match name.chars().next() {
        None => "Default".into(),
        Some(c) if c.is_ascii_digit() => format!("N{name}"),
        _ => name,
    }
}

/// O tipo de um valor em Rust (os enums do framework pelo `aylis::prelude`).
fn rust_ty(kind: &Kind, enums: &BTreeMap<String, EnumDef>) -> String {
    match kind {
        Kind::Bool => "bool".into(),
        Kind::Int => "i64".into(),
        Kind::Float => "f64".into(),
        Kind::Text => "String".into(),
        Kind::Icon => "aylis::prelude::IconRef".into(),
        Kind::Color => "aylis::prelude::Color".into(),
        Kind::Bounds => "aylis::prelude::Bounds".into(),
        Kind::Component => "Option<ComponentId>".into(),
        Kind::Enum(n) => match enums.get(n).and_then(|d| d.rust.as_ref()) {
            Some(r) if OPTIONAL_CORE_ENUMS.contains(&r.as_str()) => format!("Option<aylis::prelude::{r}>"),
            Some(r) => format!("aylis::prelude::{r}"),
            None => n.clone(),
        },
        Kind::Set(n) => match enums.get(n).and_then(|d| d.rust_set.as_ref()) {
            Some(r) => format!("aylis::prelude::{r}"),
            None => format!("Vec<{n}>"),
        },
        Kind::Date => "Option<aylis::prelude::Date>".into(),
        Kind::Time => "Option<aylis::prelude::Time>".into(),
        Kind::DateTime => "Option<aylis::prelude::DateTime>".into(),
        Kind::List => "Vec<String>".into(),
        Kind::NumberList => "Vec<f64>".into(),
        Kind::ColorList => "Vec<aylis::prelude::Color>".into(),
        Kind::Shadow => "Option<aylis::prelude::Shadow>".into(),
        Kind::Easing => "aylis::prelude::Easing".into(),
        Kind::PointList => "Vec<aylis::prelude::PointF>".into(),
        Kind::Record(n) => format!("Option<{n}>"),
        Kind::RecordList(n) => format!("Vec<{n}>"),
    }
}

/// Um conjunto que tem o tipo Rust do framework (`Anchors`)?
fn rust_set_type(kind: &Kind, enums: &BTreeMap<String, EnumDef>) -> bool {
    matches!(kind, Kind::Set(n) if enums.get(n).is_some_and(|d| d.rust_set.is_some()))
}

/// O tipo de um argumento de método em Rust.
fn rust_arg(kind: &Kind, enums: &BTreeMap<String, EnumDef>) -> String {
    match kind {
        Kind::Text => "&str".into(),
        Kind::Component => "impl Handle".into(),
        Kind::Set(n) if !rust_set_type(kind, enums) => format!("&[{n}]"),
        Kind::List => "&[&str]".into(),
        Kind::NumberList => "&[f64]".into(),
        Kind::ColorList => "&[aylis::prelude::Color]".into(),
        Kind::PointList => "&[aylis::prelude::PointF]".into(),
        k => rust_ty(k, enums),
    }
}

/// O argumento `a` (de tipo `kind`) como `PropValue`, em Rust.
fn rust_value(a: &str, kind: &Kind, enums: &BTreeMap<String, EnumDef>) -> String {
    match kind {
        Kind::Text => format!("PropValue::String({a}.to_string())"),
        Kind::Icon => format!("PropValue::String({a}.into_string())"),
        Kind::Component => format!("PropValue::Component(Some({a}.id()))"),
        Kind::Color => format!("PropValue::Color({a})"),
        Kind::Bounds => format!("PropValue::Bounds({a})"),
        Kind::Enum(_) => format!("PropValue::enum_value({a})"),
        Kind::Set(_) if rust_set_type(kind, enums) => format!("PropValue::from({a})"),
        Kind::Set(_) => format!("handles::set_value({a})"),
        Kind::Date => format!("handles::date_value({a})"),
        Kind::Time => format!("handles::time_value({a})"),
        Kind::DateTime => format!("handles::datetime_value({a})"),
        Kind::List => format!("handles::list_value({a})"),
        Kind::NumberList => format!("handles::numbers_value({a})"),
        Kind::ColorList => format!("handles::colors_value({a})"),
        Kind::Shadow => format!("handles::shadow_value({a})"),
        Kind::Easing => format!("handles::easing_value({a})"),
        Kind::PointList => format!("handles::points_value({a})"),
        Kind::RecordList(n) => format!("PropValue::String({n}::list_text(&{a}))"),
        Kind::Record(_) => format!("PropValue::String({a}.as_ref().map(|r| r.to_json().to_string()).unwrap_or_default())"),
        _ => format!("{a}.into()"),
    }
}

/// O `PropValue` `v` como o tipo `kind`, em Rust (o padrão quando não serve).
fn rust_from(v: &str, kind: &Kind, enums: &BTreeMap<String, EnumDef>) -> String {
    let ty = rust_ty(kind, enums);
    match kind {
        Kind::Bool => format!("{v}.to_bool().unwrap_or_default()"),
        Kind::Int => format!("{v}.to_i64().unwrap_or_default()"),
        Kind::Float => format!("{v}.to_f64().unwrap_or_default()"),
        Kind::Text => format!("handles::text(ui, Some({v}))"),
        Kind::Icon => format!("aylis::prelude::IconRef::from(handles::text(ui, Some({v})))"),
        Kind::Color => format!("{v}.to_color().unwrap_or_default()"),
        Kind::Bounds => format!("{v}.to_bounds().unwrap_or_default()"),
        Kind::Component => format!("{v}.to_component().ok().flatten()"),
        Kind::Enum(_) => format!("{v}.to_enum::<{ty}>().ok().or_else(|| <{ty} as aylis::prelude::PropEnum>::from_index(0)).expect(\"enum\")"),
        Kind::Set(_) if rust_set_type(kind, enums) => format!("<{ty} as aylis::core::prop::PropType>::from_value({v}).unwrap_or_default()"),
        Kind::Set(n) => format!("match {v} {{ PropValue::Set(names) => names.iter().filter_map(|n| <{n} as aylis::prelude::PropEnum>::from_name(n)).collect(), _ => Vec::new() }}"),
        Kind::Date => format!("{v}.to_str().ok().and_then(aylis::prelude::Date::parse_iso)"),
        Kind::Time => format!("{v}.to_str().ok().and_then(aylis::prelude::Time::parse_iso)"),
        Kind::DateTime => format!("{v}.to_str().ok().and_then(aylis::prelude::DateTime::parse_iso)"),
        Kind::List => format!("{v}.to_list().unwrap_or_default()"),
        Kind::NumberList => format!("{v}.to_str().unwrap_or_default().split(';').filter_map(|s| s.trim().parse().ok()).collect()"),
        Kind::ColorList => format!("{v}.to_str().unwrap_or_default().split(';').filter_map(|s| aylis::prelude::Color::from_hex(s.trim())).collect()"),
        Kind::Shadow => format!("{v}.to_str().ok().and_then(aylis::prelude::Shadow::parse)"),
        Kind::Easing => format!("{v}.to_str().ok().and_then(aylis::prelude::Easing::parse).unwrap_or_default()"),
        Kind::PointList => format!("{v}.to_str().unwrap_or_default().split_whitespace().filter_map(|p| {{ let (x, y) = p.split_once(',')?; Some(aylis::prelude::PointF::new(x.parse().ok()?, y.parse().ok()?)) }}).collect()"),
        Kind::Record(n) => format!("{v}.to_str().ok().and_then(|t| aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(t).ok()).filter(|j| !j.is_null()).map(|j| {n}::from_json(&j))"),
        Kind::RecordList(n) => format!("{v}.to_str().ok().and_then(|t| aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(t).ok()).and_then(|j| j.as_array().map(|a| a.iter().map({n}::from_json).collect())).unwrap_or_default()"),
    }
}

/// Os enums do acesso tipado, refeitos ao juntar o arquivo.
fn types(enums: &BTreeMap<String, EnumDef>, records: &BTreeMap<String, Vec<(String, Kind)>>) -> String {
    let enums_text = rust_types(enums);
    let order = record_order(records);
    let records_text = rust_records(records, &order, enums);
    format!("{enums_text}{records_text}")
}

/// Os enums sem tipo no framework (os outros vêm do `aylis::prelude`), com o `PropEnum`.
fn rust_types(enums: &BTreeMap<String, EnumDef>) -> String {
    let mut s = String::new();
    for (name, def) in enums.iter().filter(|(_, d)| d.rust.is_none() && d.rust_set.is_none()) {
        let vs = variants(&def.values, variant_pascal);
        s.push_str(&format!("\n/// Os valores de um enum do acesso tipado.\n#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]\npub enum {name} {{\n"));
        for (i, v) in vs.iter().enumerate() {
            s.push_str(&format!("    {}{v},\n", if i == 0 { "#[default]\n    " } else { "" }));
        }
        let names: Vec<String> = def.values.iter().map(|v| format!("\"{v}\"")).collect();
        let all: Vec<String> = vs.iter().map(|v| format!("Self::{v}")).collect();
        s.push_str(&format!(
            "}}\n\nimpl aylis::prelude::PropEnum for {name} {{\n    const NAMES: &'static [&'static str] = &[{}];\n    fn from_index(index: usize) -> Option<Self> {{\n        [{}].get(index).copied()\n    }}\n    fn index(self) -> usize {{\n        self as usize\n    }}\n}}\n",
            names.join(", "),
            all.join(", ")
        ));
    }
    s
}

const RUST_KEYWORDS: [&str; 38] = [
    "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "box", "yield", "try", "macro",
];

pub(crate) fn rust_ident(name: &str) -> String {
    match name {
        "self" | "Self" | "super" | "crate" => format!("{name}_"),
        n if RUST_KEYWORDS.contains(&n) => format!("r#{n}"),
        n => n.to_string(),
    }
}

/// O que o gerador precisa saber de um projeto: os forms e as classes usadas.
struct Model {
    forms: Vec<FormModel>,
    /// As classes usadas (e `Form`), com as propriedades, em ordem.
    classes: Vec<(String, Vec<Prop>)>,
    /// Os métodos de cada classe usada.
    methods: std::collections::BTreeMap<String, Vec<Method>>,
    /// Os enums que as classes usadas usam (nas propriedades e nos métodos).
    enums: BTreeMap<String, EnumDef>,
    /// Os registros que os métodos das classes usadas devolvem (e os de dentro deles).
    records: BTreeMap<String, Vec<(String, Kind)>>,
}

impl Model {
    fn methods(&self, class: &str) -> &[Method] {
        self.methods.get(class).map_or(&[], Vec::as_slice)
    }

    /// As classes dos componentes de um form, sem repetir (o `SenderAs<Classe>`).
    fn classes_of(form: &FormModel) -> Vec<&str> {
        let set: BTreeSet<&str> = form.components.iter().map(|(_, c)| c.as_str()).collect();
        set.into_iter().collect()
    }
}

/// O modelo com os forms dados e as classes que eles usam (e `Form`).
/// Os componentes cuja classe não é do Aylis nem de um pacote usado, mas é parecida com uma do
/// Aylis: quase sempre um nome errado (`"class": "ImageView"` no lugar de `Image`), que o gerador
/// deixa de fora do acesso tipado. Uma classe do próprio app (registrada por ele) sem nenhuma
/// parecida não entra. As mensagens vão no "Gerar código" (o relatório do Tabernáculo, G02).
pub fn suspicious_classes(project: &Project) -> Vec<String> {
    let catalog = Catalog::for_project(project);
    let packages: BTreeSet<String> = crate::packages::used(&crate::Files::Dir(project.dir())).into_iter().map(|m| m.component).filter(|c| !c.is_empty()).collect();
    let mut files = crate::FormFiles::default();
    let mut out = Vec::new();
    for entry in &project.forms {
        let Ok(form) = form_model(project, entry, &mut files) else { continue };
        for (name, class) in form.components.iter().filter(|(_, c)| !catalog.has(c) && !packages.contains(c)) {
            if let Some(near) = catalog.closest(class) {
                out.push(format!("{}.{name}: a classe '{class}' não é do Aylis (você quis dizer '{near}'?)", form.name));
            }
        }
    }
    out
}

fn model_of(catalog: &Catalog, mut forms: Vec<FormModel>) -> Model {
    for f in &mut forms {
        f.components.retain(|(_, class)| catalog.has(class));
    }
    let mut used: BTreeSet<String> = forms.iter().flat_map(|f| f.components.iter().map(|(_, c)| c.clone())).collect();
    used.insert("Form".into());
    // A raiz de outra classe (o `DataModule`): o handler dela recebe o handle como `sender`.
    used.extend(forms.iter().map(|f| f.root.clone()).filter(|c| catalog.has(c)));
    model_with(catalog, forms, used)
}

fn model_with(catalog: &Catalog, forms: Vec<FormModel>, classes: BTreeSet<String>) -> Model {
    let methods: BTreeMap<String, Vec<Method>> = classes.iter().map(|c| (c.clone(), catalog.methods(c))).collect();
    let classes: Vec<(String, Vec<Prop>)> = classes.into_iter().filter_map(|c| catalog.props(&c).map(|p| (c, p))).collect();
    let kinds = classes.iter().flat_map(|(_, p)| p.iter().map(|p| &p.kind)).chain(methods.values().flatten().flat_map(|m| m.args.iter().chain(m.returns.as_ref())));
    let kinds: Vec<&Kind> = kinds.collect();
    let enums: BTreeMap<String, EnumDef> = kinds
        .iter()
        .filter_map(|k| match k {
            Kind::Enum(n) | Kind::Set(n) => catalog.enums.get(n).map(|d| (n.clone(), d.clone())),
            _ => None,
        })
        .collect();
    // Os registros, com os de dentro deles (a lista de modos do monitor).
    let mut records = BTreeMap::new();
    let mut pending: Vec<String> = kinds.iter().filter_map(|k| if let Kind::Record(n) | Kind::RecordList(n) = k { Some(n.clone()) } else { None }).collect();
    while let Some(name) = pending.pop() {
        if records.contains_key(&name) {
            continue;
        }
        let Some(fields) = catalog.records.get(&name) else { continue };
        pending.extend(fields.iter().filter_map(|(_, k)| if let Kind::Record(n) | Kind::RecordList(n) = k { Some(n.clone()) } else { None }));
        records.insert(name, fields.clone());
    }
    let mut enums = enums;
    for k in records.values().flatten().map(|(_, k)| k) {
        if let Kind::Enum(n) | Kind::Set(n) = k {
            if let Some(d) = catalog.enums.get(n) {
                enums.insert(n.clone(), d.clone());
            }
        }
    }
    Model { forms, classes, methods, enums, records }
}

// ---------------------------------------------------------------------------
// Um pedaço por form e por classe

/// O que um laço do gerador percorre: as classes ou os forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Class,
    Form,
    /// Os enums das classes usadas (refeitos inteiros ao juntar o arquivo; veja [`types`]).
    Types,
}

enum Seg {
    Text(String),
    Items(Part, Vec<(String, String)>),
}

/// O texto de um gerador com o pedaço de cada classe e de cada form marcado (os laços chamam
/// `begin`, `item` e `end`): juntar tudo dá o arquivo de sempre, e o pedaço de um form sai sem
/// os outros. É o que deixa regerar só o form que mudou.
struct Out {
    segs: Vec<Seg>,
    open: bool,
}

impl From<String> for Out {
    fn from(text: String) -> Self {
        Out { segs: vec![Seg::Text(text)], open: false }
    }
}

impl Out {
    fn push_str(&mut self, text: &str) {
        if self.open {
            if let Some(Seg::Items(_, items)) = self.segs.last_mut() {
                if let Some((_, item)) = items.last_mut() {
                    item.push_str(text);
                    return;
                }
            }
        }
        match self.segs.last_mut() {
            Some(Seg::Text(s)) => s.push_str(text),
            _ => self.segs.push(Seg::Text(text.to_string())),
        }
    }

    fn begin(&mut self, part: Part) {
        self.segs.push(Seg::Items(part, Vec::new()));
        self.open = true;
    }

    fn item(&mut self, name: &str) {
        if let Some(Seg::Items(_, items)) = self.segs.last_mut() {
            items.push((name.to_string(), String::new()));
        }
    }

    fn end(&mut self) {
        self.open = false;
    }

    /// Os pedaços de `name` em cada laço de `part`, na ordem (vazio onde ele não aparece).
    fn pieces(&self, part: Part, name: &str) -> Vec<String> {
        self.segs
            .iter()
            .filter_map(|s| match s {
                Seg::Items(p, items) if *p == part => Some(items.iter().find(|(n, _)| n == name).map(|(_, t)| t.clone()).unwrap_or_default()),
                _ => None,
            })
            .collect()
    }
}

/// A versão do gerador: mudar o que ele escreve (ou o catálogo) faz regerar todos os pedaços.
/// 8: as classes de cada form (`classes.json`), para tirar as que nenhum usa mais.
/// 9: a feature `text-shaping` no `Cargo.toml` só com fontes em `assets/fonts`.
/// 10: o `generated/mod.rs` sem o `use form_handler` (G07) e o `main.rs` com o `_` (G06).
/// 11: o `create_in` transparente sem `fill` próprio, como o Frame (G05).
/// 12: o `on_back` do Pascal com `var Handled: Boolean` (14/11).
/// 13: a `orientation` do Form e o `orientation`/`set_orientation` do Screen no catálogo (14/11).
/// 14: os enums, os conjuntos, a cor, as margens e as referências tipados em todas as
/// linguagens (18/11).
/// 15: as datas, as horas e as listas separadas por `;` tipadas (18/11).
/// 16: os handlers tipados (quem disparou e o valor do evento no tipo) e o `FromSender` (19/11).
/// 17: a sombra, a curva e os pontos tipados (19/11).
/// 18: os enums dos argumentos e dos resultados dos métodos; o `property` do Python (19/11).
/// 19: os registros (o resultado dos métodos com campos: `Screen.monitors`) (19/11).
/// 20: o registro do C# pelo nome inteiro (o `Screen.Monitor` escondia o tipo).
/// 21: os itens com campos num texto (`ListView.items`: `Título|detalhe;Outro`) (19/11).
/// 22: os nomes do projeto tipados: o `style` de cada classe, o `theme` e os forms (19/11).
/// 23: o ponteiro, a tecla, a roda, o gesto e o deslize tipados nas outras linguagens (os
/// registros `PointerEvent`...) e o handler de classes diferentes com quem disparou (19/11).
/// 24: os registros em JSON nas propriedades (o fim dos itens `a|b;c`), com cor, data, listas,
/// enum e registro dentro de registro; os eventos com registro (19/11).
/// 25: o `field` dos registros em Python e o campo com o nome do registro em C# (19/11).
/// 26: o `problems` do `bind` sem o aviso de `mut` num form sem componentes (19/11).
/// 27: o import do form em Python traz também as classes das anotações dos handlers (21/11).
/// 30: no Rust, a cor e a medida dos registros com `Option` (sem valor fica fora do JSON), o
/// `to_json` sem `.clone()` nos `Copy` e o `font_weight` com o `FontWeight` do núcleo (23/11).
/// 34: o `KeyEvent` das outras linguagens com a tecla física (`code`, o enum `KeyCode`) e o
/// `scancode` (24/11).
/// 35: o `on_key_down` tipado (o `KeyEvent`, como o `on_key_up`), ainda respondendo: o `Result`
/// em Rust e o `reply` dos clientes; o `clippy::too_many_arguments` nos gerados (24/11).
/// 36: a lista dos eventos (os caminhos do `on_files_drop` e do `on_select` do OpenDialog) vem
/// como array JSON, lida sem partir por `;` (01/12).
/// 37: o conjunto com tipo do framework (`Anchors`, `EmojiGroups`) lido pelo `PropType` dele, e
/// não pelo `to_anchors` (01/12).
/// 38: o `on_paste` virou evento-pergunta (o handler responde se cola) (01/12).
/// 40: a subpasta do form se repete no código em TypeScript, C#, Java, C++ e Pascal (o
/// registro importa da subpasta, e os fontes de antes vão uma vez para ela); no Python de
/// subpasta, o acesso tipado vem do pacote de cima (`from ..components`) (09/12).
/// 41: `Gauge.decimals`, `Stepper.linear` e o `x`/`y` do `Joystick` só de leitura (10/12).
/// 42: o `Gamepad` lê joysticks (`pressed_buttons`, `axis_count`, o método `axis`) (11/12).
/// 43: os tipos de projeto (`kind`): console, serviço e biblioteca, com o `Cargo.toml`, o
/// `lib.rs` e o `main.rs` de cada um; o `ServiceEvents` no catálogo (11/12).
/// 45: `Markdown.visited_links` e `WebView.scripts` (12/12).
/// 46: o `BackgroundService.kind` como `ServiceTypes`, o `PictureInPicture`, o `SystemCall` e
/// a `NotifyAction` de conversa (14/12).
/// 52: as páginas prontas da API (`api-docs`, `api-stats`) só quando o `ApiServer` as mostra (17/12).
/// 53: as propriedades de ícone (`icon`, `left_icon`...) com o `IconRef` no Rust (aceita as
/// constantes `aylis::icons::material::ADD`) e, nas outras linguagens, as constantes `icons` dos
/// ícones que o código cita (18/12).
/// 54: a feature `trash` no `Cargo.toml` quando o código de qualquer linguagem chama o
/// `move_to_trash` do `AppLink` (19/12).
/// 55: o `on_error_response` do `ApiServer` (o registro e o esqueleto) e as propriedades novas do
/// catálogo (21/12).
/// 56: só Rust: sem a linguagem na versão das partes, sem o `code-sync.json` das outras (21/12).
/// 57: o `on_error_response` só no `generated/api.rs`, sem o registro de evento de tela (22/12).
/// 58: as propriedades `effect_*` de todo controle e as do degradê do `Rectangle` no catálogo (22/12).
/// 61: o evento que leva `Bounds` (o `on_safe_area_change` do form) com o valor tipado (28/12).
const GENERATOR_VERSION: u32 = 61;

/// Entre os pedaços de um arquivo (os laços do gerador).
const SEP: &str = "\u{1e}\n";

/// A pasta dos pedaços (`generated/components/forms`, `.../classes`) : cada um é um arquivo
/// de verdade (`include!`).
fn parts_dir(project: &Project) -> PathBuf {
    project.code_dir().join("generated/components")
}

fn write_if_changed(path: &std::path::Path, text: &str) -> Result<bool, String> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
    Ok(true)
}

/// A versão dos pedaços: a do gerador e o catálogo.
fn parts_version(catalog: &Catalog) -> String {
    format!("{GENERATOR_VERSION} {}\n", catalog.stamp())
}

/// Os pedaços estão todos valendo (a mesma versão, e o arquivo de sempre existe)?
fn parts_valid(project: &Project, catalog: &Catalog) -> bool {
    let dir = parts_dir(project);
    std::fs::read_to_string(dir.join("version")).ok().as_deref() == Some(parts_version(catalog).as_str())
        && project.code_dir().join(FILE).is_file()
}

/// As marcas dos JSON de que cada pedaço foi feito (o do form e o das variantes), pelo módulo
/// do form: o pedaço vale enquanto elas são as de agora.
type SourceStamps = std::collections::BTreeMap<String, Vec<crate::FileStamp>>;

fn sources_file(project: &Project) -> PathBuf {
    parts_dir(project).join("sources")
}

fn load_sources(project: &Project) -> SourceStamps {
    std::fs::read_to_string(sources_file(project)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// As marcas de agora do JSON do form e das variantes dele.
fn form_stamps(project: &Project, entry: &crate::FormEntry, files: &mut crate::FormFiles) -> Vec<crate::FileStamp> {
    std::iter::once(entry.file.clone())
        .chain(project.entry_variants(entry, files).iter().map(|v| crate::variant_file(&entry.file, v)))
        .filter_map(|f| files.stamp(&project.file(&f)))
        .collect()
}

/// O pedaço do form está em dia: existe e foi feito dos JSON como estão agora (a marca de cada
/// um, não a hora comparada com a do pedaço: gravado no mesmo milissegundo, o form parecia
/// mais velho que o pedaço).
fn piece_fresh(project: &Project, entry: &crate::FormEntry, files: &mut crate::FormFiles, sources: &SourceStamps) -> bool {
    let module = crate::codegen::module_name(&entry.file);
    let piece = parts_dir(project).join("forms").join(format!("{module}.rs"));
    files.exists(&piece) && sources.get(&module).is_some_and(|recorded| *recorded == form_stamps(project, entry, files))
}

/// Os forms que mudaram desde a última geração (o pedaço deles ficou para trás); `None`: todos
/// (outra versão do gerador ou do catálogo, ou nunca gerado). Quem gera o resto (as units, o
/// registro, a verificação) olha só estes.
pub fn stale_forms(project: &Project) -> Option<Vec<String>> {
    let catalog = Catalog::for_project(project);
    if !parts_valid(project, &catalog) {
        return None;
    }
    let mut files = crate::FormFiles::default();
    let sources = load_sources(project);
    Some(project.forms.iter().filter(|e| !piece_fresh(project, e, &mut files, &sources)).map(|e| e.name.clone()).collect())
}

/// Os arquivos de tema do projeto: os de `themes/` e o do `theme` do projeto, se for arquivo.
fn theme_files(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = crate::Files::Dir(project.dir()).list("themes/").into_iter().filter(|f| f.to_lowercase().ends_with(".json")).collect();
    if project.theme.to_lowercase().ends_with(".json") && !out.contains(&project.theme) {
        out.push(project.theme.clone());
    }
    out
}

/// A marca dos nomes do projeto que entram nos enums (os temas; os forms já estão no índice):
/// mudou, o arquivo de sempre é refeito com os valores novos.
fn names_stamp(project: &Project) -> String {
    let themes = theme_files(project).into_iter().map(|f| {
        let stamp = std::fs::metadata(project.file(&f)).ok().and_then(|m| crate::FileStamp::of(&m));
        format!("theme {f} {}\n", stamp.map_or_else(String::new, |s| format!("{} {}", s.nanos, s.len)))
    });
    themes.chain(package_names(project).into_iter().map(|p| format!("package {p}\n"))).collect()
}

/// Os pacotes do projeto (as pastas de `packages/` com `package.json`), sem descer nelas: o
/// `Frame` mostra o form de um pelo `pkg:Nome`.
fn package_names(project: &Project) -> Vec<String> {
    let dir = project.dir().join(crate::packages::DIR);
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("package.json").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    out.sort();
    out
}

/// Junta aos enums com nomes do projeto (o `style` de cada classe, o `theme`, as referências a
/// form) os do projeto: as variantes e os nomes dos temas dele e os forms. O catálogo só
/// conhece os do Aylis.
fn project_names(project: &Project, enums: &mut BTreeMap<String, EnumDef>) {
    if !enums.values().any(|d| d.names.is_some()) {
        return;
    }
    let files = crate::Files::Dir(project.dir());
    let themes: Vec<aylis_core::Theme> = theme_files(project).iter().filter_map(|f| files.read_text(f).ok().and_then(|t| crate::load_project_theme(&files, f, &t).ok())).collect();
    // Só o que vira texto no código gerado (sem aspas, barra invertida nem controle).
    let fits = |v: &str| !v.is_empty() && !v.chars().any(|c| c.is_control() || matches!(c, '"' | '\'' | '\\'));
    for def in enums.values_mut() {
        let more: Vec<String> = match &def.names {
            None => continue,
            Some(ProjectNames::Style(class)) => themes.iter().flat_map(|t| t.variants_of(class)).collect(),
            Some(ProjectNames::Theme) => themes.iter().map(|t| t.name.clone()).collect(),
            Some(ProjectNames::Form) => project.forms.iter().map(|f| f.name.clone()).chain(package_names(project).into_iter().map(|p| format!("{}{p}", crate::packages::PREFIX))).collect(),
        };
        for v in more {
            if fits(&v) && !def.values.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                def.values.push(v);
            }
        }
    }
}

/// Gera o acesso tipado e põe o `use` da
/// instância em cada arquivo de eventos. Devolve os arquivos escritos.
pub fn generate(project: &Project) -> Result<Vec<PathBuf>, String> {
    generate_in(project, None)
}

/// O [`generate`] olhando só o form `only` (o F12; `None`: todos). Cada form tem o pedaço dele em
/// `generated/components/forms`, refeito só quando o JSON do form (ou de uma variante) não é
/// mais o de que ele foi feito (as marcas em `generated/components/sources`); cada classe
/// usada, o dela em `.../classes`. O arquivo de sempre só junta os pedaços.
pub fn generate_in(project: &Project, only: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let catalog = Catalog::for_project(project);
    let dir = parts_dir(project);
    let (forms_dir, classes_dir) = (dir.join("forms"), dir.join("classes"));
    let ext = "rs";
    let main = project.code_dir().join(FILE);
    let mut written = Vec::new();
    // Outra versão do gerador ou outro catálogo: os pedaços de antes não valem.
    let version = parts_version(&catalog);
    let full = !parts_valid(project, &catalog);
    if full {
        // Só os pedaços: a lista dos forms e a marca do registro, na mesma pasta, ficam.
        let _ = std::fs::remove_dir_all(&forms_dir);
        let _ = std::fs::remove_dir_all(&classes_dir);
        std::fs::create_dir_all(&forms_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&classes_dir).map_err(|e| e.to_string())?;
        write_if_changed(&dir.join("version"), &version)?;
    }
    let mut files = crate::FormFiles::default();
    let mut sources = if full { SourceStamps::new() } else { load_sources(project) };
    let sources_before = sources.clone();
    let mut changed = full;
    let mut regenerated: Vec<String> = Vec::new();
    // As classes que cada form usa (o módulo dele → as classes): a classe que nenhum form usa
    // mais sai, sem reler os forms que não mudaram. Ficava o acesso de uma classe cuja feature
    // saiu do Cargo.toml, e o build quebrava no gerado (relatório do RTSPlayer, 10/11).
    let uses_file = dir.join("classes.json");
    let mut uses: std::collections::BTreeMap<String, BTreeSet<String>> =
        if full { Default::default() } else { std::fs::read_to_string(&uses_file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() };
    let uses_before = uses.clone();
    for entry in project.forms.iter().filter(|e| full || only.is_none_or(|o| e.name.eq_ignore_ascii_case(o))) {
        let module = crate::codegen::module_name(&entry.file);
        let piece = forms_dir.join(format!("{module}.{ext}"));
        if !full && piece_fresh(project, entry, &mut files, &sources) {
            continue;
        }
        // As marcas de antes de ler: um form salvo enquanto o pedaço é feito fica para trás.
        sources.insert(module.clone(), form_stamps(project, entry, &mut files));
        let model = model_of(&catalog, vec![form_model(project, entry, &mut files)?]);
        uses.insert(module, model.classes.iter().map(|(c, _)| c.clone()).collect());
        // As classes que ainda não têm pedaço (as que este form passou a usar).
        for (class, _) in &model.classes {
            let path = classes_dir.join(format!("{class}.{ext}"));
            if !path.is_file() {
                let one = model_with(&catalog, Vec::new(), BTreeSet::from([class.clone()]));
                std::fs::write(&path, rust(&one).pieces(Part::Class, class).join(SEP)).map_err(|e| e.to_string())?;
                changed = true;
            }
        }
        let form = &model.forms[0];
        if write_if_changed(&piece, &rust(&model).pieces(Part::Form, &form.name).join(SEP))? {
            changed = true;
        }
        regenerated.push(entry.name.clone());
    }
    // Os forms que saíram do projeto saem das marcas.
    let modules: BTreeSet<String> = project.forms.iter().map(|e| crate::codegen::module_name(&e.file)).collect();
    sources.retain(|m, _| modules.contains(m));
    uses.retain(|m, _| modules.contains(m));
    // Com as classes de todos os forms conhecidas (um projeto gerado antes desta lista ainda não
    // tem as de todos), a classe que nenhum usa sai.
    if modules.iter().all(|m| uses.contains_key(m)) {
        let used: BTreeSet<&String> = uses.values().flatten().collect();
        for e in std::fs::read_dir(&classes_dir).into_iter().flatten().flatten() {
            let stem = e.path().file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if !used.contains(&stem) && std::fs::remove_file(e.path()).is_ok() {
                changed = true;
            }
        }
    }
    if uses != uses_before {
        let text = serde_json::to_string(&uses).map_err(|e| e.to_string())?;
        std::fs::write(&uses_file, text).map_err(|e| format!("não consegui gravar {}: {e}", uses_file.display()))?;
    }
    if sources != sources_before {
        let text = serde_json::to_string(&sources).map_err(|e| e.to_string())?;
        std::fs::write(sources_file(project), text).map_err(|e| format!("não consegui gravar {}: {e}", sources_file(project).display()))?;
    }
    files.forget(&classes_dir);
    files.forget(&forms_dir);
    // O arquivo de sempre: o que é fixo do gerador e, em cada laço, os pedaços na ordem (as
    // classes pelo nome, os forms na ordem do projeto). Os forms que saíram do projeto saem.
    // Com os temas: os enums com nomes do projeto mudam com eles.
    let list: String = project.forms.iter().map(|e| format!("{}\n", e.name)).chain(std::iter::once(names_stamp(project))).collect();
    if changed || std::fs::read_to_string(dir.join("index")).ok().as_deref() != Some(list.as_str()) {
        let modules: Vec<String> = project.forms.iter().map(|e| crate::codegen::module_name(&e.file)).collect();
        for e in std::fs::read_dir(&forms_dir).into_iter().flatten().flatten() {
            let stem = e.path().file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if !modules.contains(&stem) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let mut classes: Vec<String> = std::fs::read_dir(&classes_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()))
            .collect();
        classes.sort();
        let skeleton = rust(&Model { forms: Vec::new(), classes: Vec::new(), methods: Default::default(), enums: Default::default(), records: Default::default() });
        // Os enums das classes que entram no arquivo.
        let mut used = model_with(&catalog, Vec::new(), classes.iter().cloned().collect());
        project_names(project, &mut used.enums);
        let types_text = types(&used.enums, &used.records);
        let mut types_once = Some(types_text.as_str());
        let mut text = String::new();
        for seg in &skeleton.segs {
            match seg {
                Seg::Text(t) => text.push_str(t),
                Seg::Items(Part::Class, _) => {
                    for c in &classes {
                        text.push_str(&format!("include!(\"components/classes/{c}.rs\");\n"))
                    }
                }
                Seg::Items(Part::Form, _) => {
                    for m in &modules {
                        text.push_str(&format!("include!(\"components/forms/{m}.rs\");\n"))
                    }
                }
                Seg::Items(Part::Types, _) => text.push_str(types_once.take().unwrap_or_default()),
            }
        }
        if write_if_changed(&main, &text)? {
            written.push(main.clone());
        }
        write_if_changed(&dir.join("index"), &list)?;
    }
    // O `import` da instância do form no arquivo de eventos dele.
    for entry in project.forms.iter().filter(|e| regenerated.contains(&e.name) || only.is_some_and(|o| e.name.eq_ignore_ascii_case(o))) {
        let source = crate::codegen::entry_source(project, entry);
        let Ok(text) = std::fs::read_to_string(&source) else { continue };
        if let Some(new) = with_import(&text, &entry.name) {
            std::fs::write(&source, new).map_err(|e| format!("não consegui gravar {}: {e}", source.display()))?;
            written.push(source);
        }
    }
    Ok(written)
}

/// O arquivo de eventos com a linha que traz a struct do form, se ainda não tem.
fn with_import(text: &str, form: &str) -> Option<String> {
    let insert_after = |text: &str, line_matches: &dyn Fn(&str) -> bool, new: &str| -> Option<String> {
        let mut lines: Vec<&str> = text.split('\n').collect();
        let at = lines.iter().rposition(|l| line_matches(l)).map_or(0, |i| i + 1);
        lines.insert(at, new);
        Some(lines.join("\n"))
    };
    // A struct do form (os handlers são métodos dela).
    if text.contains("crate::generated::") {
        return None;
    }
    insert_after(text, &|l| l.starts_with("use "), &format!("use crate::generated::{};", form_struct(form)))
}

// ---------------------------------------------------------------------------
// Rust (no mesmo processo: as funções recebem o `ui`)

/// O nome da struct de um form em Rust (`frmCalculadora` → `FrmCalculadora`).
pub fn form_struct(form: &str) -> String {
    pascal(form)
}

/// Nomes de campo que a struct do form já usa.
const RUST_FORM_FIELDS: [&str; 2] = ["form", "data"];

fn rust(m: &Model) -> Out {
    let s = String::from(
        "//! Os componentes dos forms com as propriedades tipadas e a struct de cada form, com os\n\
         //! componentes resolvidos ao abrir (`self.edtNome.set_text(ui, ...)`).\n\
         //! Gerado pela IDE do Aylis a cada \"Gerar código\": não edite.\n\n\
         #![allow(non_snake_case, dead_code, unused_imports, clippy::too_many_arguments)]\n\n\
         use aylis::prelude::handles::{self, Handle};\n\
         use aylis::prelude::{ComponentId, PropValue, Ui};\n",
    );
    let mut s = Out::from(s);
    s.begin(Part::Types);
    s.end();
    s.begin(Part::Class);
    for (class, props) in &m.classes {
        s.item(class);
        s.push_str(&format!(
            "\n/// Um {class} de um form.\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub struct {class} {{\n    pub id: ComponentId,\n}}\n\n\
             impl Handle for {class} {{\n    fn id(&self) -> ComponentId {{\n        self.id\n    }}\n}}\n\n/// Quem disparou um handler tipado (`sender: {class}`): só um {class}.\nimpl aylis::prelude::FromSender for {class} {{\n    fn from_sender(ui: &Ui, id: ComponentId) -> Option<Self> {{\n        (ui.class_name(id) == Some(\"{class}\")).then_some(Self {{ id }})\n    }}\n}}\n\nimpl {class} {{\n"
        ));
        for p in props {
            let method = rust_ident(&p.name);
            let ty = rust_ty(&p.kind, &m.enums);
            let read = match &p.kind {
                Kind::Bool => "handles::read(ui, self.id, PROP).and_then(|v| v.to_bool().ok()).unwrap_or_default()".to_string(),
                Kind::Int => "handles::read(ui, self.id, PROP).and_then(|v| v.to_i64().ok()).unwrap_or_default()".to_string(),
                Kind::Float => "handles::read(ui, self.id, PROP).and_then(|v| v.to_f64().ok()).unwrap_or_default()".to_string(),
                Kind::Text => "handles::text(ui, handles::read(ui, self.id, PROP))".to_string(),
                Kind::Icon => "aylis::prelude::IconRef::from(handles::text(ui, handles::read(ui, self.id, PROP)))".to_string(),
                Kind::Color => "handles::read(ui, self.id, PROP).and_then(|v| v.to_color().ok()).unwrap_or_default()".to_string(),
                Kind::Bounds => "handles::read(ui, self.id, PROP).and_then(|v| v.to_bounds().ok()).unwrap_or_default()".to_string(),
                Kind::Component => "handles::read_ref(ui, self.id, PROP)".to_string(),
                Kind::Enum(_) => format!("handles::read_enum::<{ty}>(ui, self.id, PROP)"),
                k if rust_set_type(k, &m.enums) => format!("handles::read(ui, self.id, PROP).and_then(|v| <{ty} as aylis::core::prop::PropType>::from_value(v).ok()).unwrap_or_default()"),
                Kind::Set(n) => format!("handles::read_set::<{n}>(ui, self.id, PROP)"),
                Kind::Date => "handles::read_date(ui, self.id, PROP)".to_string(),
                Kind::Time => "handles::read_time(ui, self.id, PROP)".to_string(),
                Kind::DateTime => "handles::read_datetime(ui, self.id, PROP)".to_string(),
                Kind::List => "handles::read_list(ui, self.id, PROP)".to_string(),
                Kind::NumberList => "handles::read_numbers(ui, self.id, PROP)".to_string(),
                Kind::ColorList => "handles::read_colors(ui, self.id, PROP)".to_string(),
                Kind::Shadow => "handles::read_shadow(ui, self.id, PROP)".to_string(),
                Kind::Easing => "handles::read_easing(ui, self.id, PROP)".to_string(),
                Kind::PointList => "handles::read_points(ui, self.id, PROP)".to_string(),
                Kind::RecordList(n) => format!("{n}::list_from_text(&handles::text(ui, handles::read(ui, self.id, PROP)))"),
                Kind::Record(n) => format!("aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(&handles::text(ui, handles::read(ui, self.id, PROP))).ok().filter(|j| j.is_object()).map(|j| {n}::from_json(&j))"),
            };
            let prop = format!("\"{}\"", p.name);
            s.push_str(&format!("    pub fn {method}(self, ui: &Ui) -> {ty} {{\n        {}\n    }}\n", read.replace("PROP", &prop)));
            if !p.read_only {
                let (arg, val) = match &p.kind {
                    Kind::Text => ("value: impl Into<String>".to_string(), "Into::<String>::into(value)".to_string()),
                    Kind::Icon => ("value: impl Into<aylis::prelude::IconRef>".to_string(), "PropValue::String(Into::<aylis::prelude::IconRef>::into(value).into_string())".to_string()),
                    Kind::Color => ("value: impl Into<handles::ColorRef>".to_string(), "Into::<handles::ColorRef>::into(value)".to_string()),
                    Kind::Component => ("value: impl Into<handles::Ref>".to_string(), "Into::<handles::Ref>::into(value)".to_string()),
                    Kind::Enum(_) => (format!("value: {ty}"), "PropValue::enum_value(value)".to_string()),
                    k @ Kind::Set(_) if rust_set_type(k, &m.enums) => (format!("value: {ty}"), "PropValue::from(value)".to_string()),
                    Kind::Set(n) => (format!("value: &[{n}]"), "handles::set_value(value)".to_string()),
                    Kind::Date => (format!("value: {ty}"), "handles::date_value(value)".to_string()),
                    Kind::Time => (format!("value: {ty}"), "handles::time_value(value)".to_string()),
                    Kind::DateTime => (format!("value: {ty}"), "handles::datetime_value(value)".to_string()),
                    Kind::List => ("value: &[impl AsRef<str>]".to_string(), "handles::list_value(value)".to_string()),
                    Kind::NumberList => ("value: &[f64]".to_string(), "handles::numbers_value(value)".to_string()),
                    Kind::ColorList => ("value: &[aylis::prelude::Color]".to_string(), "handles::colors_value(value)".to_string()),
                    Kind::Shadow => ("value: Option<aylis::prelude::Shadow>".to_string(), "handles::shadow_value(value)".to_string()),
                    Kind::Easing => ("value: aylis::prelude::Easing".to_string(), "handles::easing_value(value)".to_string()),
                    Kind::PointList => ("value: &[aylis::prelude::PointF]".to_string(), "handles::points_value(value)".to_string()),
                    Kind::RecordList(n) => (format!("value: &[{n}]"), format!("PropValue::String({n}::list_text(value))")),
                    Kind::Record(_) => (format!("value: {ty}"), "PropValue::String(value.map(|r| r.to_json().to_string()).unwrap_or_default())".to_string()),
                    _ => (format!("value: {ty}"), "value".to_string()),
                };
                s.push_str(&format!("    pub fn set_{}(self, ui: &mut Ui, {arg}) {{\n        handles::write(ui, self.id, {prop}, {val})\n    }}\n", p.name));
            }
        }
        for mth in m.methods(class) {
            let name = rust_ident(&mth.name);
            match mth.via.as_str() {
                // Os bytes da imagem: no Rust, os bytes mesmo (pelo nome vão em base64).
                "invoke" if class == "Image" && mth.name == "set_image_bytes" => s.push_str(
                    "    /// Mostra uma imagem de bytes (PNG, JPEG...: a capa de uma música); vazio volta ao `image`.\n    pub fn set_image_bytes(self, ui: &mut Ui, bytes: &[u8]) {\n        aylis::prelude::ImageView::set_image_bytes(ui, self.id, bytes.to_vec());\n    }\n",
                ),
                "invoke" => {
                    let params: String = mth.arg_names().iter().zip(&mth.args).map(|(a, k)| format!(", {a}: {}", rust_arg(k, &m.enums))).collect();
                    let values: Vec<String> = mth.arg_names().iter().zip(&mth.args).map(|(a, k)| rust_value(a, k, &m.enums)).collect();
                    // A falha volta como `Err` com o motivo (e vai para a atividade do app).
                    let call = format!("handles::try_call(ui, self.id, \"{}\", &[{}])", mth.name, values.join(", "));
                    let (ret, body) = match &mth.returns {
                        None => ("()".to_string(), format!("{call}.map(|_| ())")),
                        Some(k) => (rust_ty(k, &m.enums), format!("let v = {call}?;\n        Ok({})", rust_from("v", k, &m.enums))),
                    };

                    s.push_str(&format!("    pub fn {name}(self, ui: &mut Ui{params}) -> Result<{ret}, String> {{\n        {body}\n    }}\n"));
                }
                "show" => s.push_str("    pub fn show(self, ui: &mut Ui) {\n        let _ = ui.show(self.id);\n    }\n"),
                "close" => s.push_str("    pub fn close(self, ui: &mut Ui) -> bool {\n        ui.close(self.id)\n    }\n"),
                // O foco: `set_focus` do controle; no form, quem tem o foco e o Tab pelo código.
                "focus" => s.push_str("    pub fn set_focus(self, ui: &mut Ui) -> bool {\n        ui.set_focus(self.id)\n    }\n"),
                "focused" => s.push_str(
                    "    /// O nome do controle com foco (vazio sem foco).\n    pub fn focused(self, ui: &Ui) -> String {\n        ui.focused(ui.root_of(self.id)).and_then(|f| ui.name(f)).unwrap_or_default().to_string()\n    }\n",
                ),
                "focus_next" | "focus_prev" => s.push_str(&format!(
                    "    pub fn {name}(self, ui: &mut Ui) -> bool {{\n        let root = ui.root_of(self.id);\n        ui.focus_next(root, {})\n    }}\n",
                    mth.via == "focus_next"
                )),
                // Diálogos e mídia: as funções das classes do aylis (o nome qualificado, porque
                // o handle daqui tem o mesmo nome da classe).
                "execute" => s.push_str(&format!("    pub fn execute(self, ui: &mut Ui) {{\n        aylis::prelude::{class}::execute(ui, self.id);\n    }}\n")),
                "media" => {
                    let (params, ret, body) = match mth.name.as_str() {
                        "seek" => (", seconds: f64", "", format!("aylis::prelude::{class}::seek(ui, self.id, seconds);")),
                        "play" => ("", "", format!("let _ = aylis::prelude::{class}::play(ui, self.id);")),
                        "position" => ("", " -> f64", format!("aylis::prelude::{class}::position(ui, self.id)")),
                        "duration" => ("", " -> f64", format!("aylis::prelude::{class}::duration(ui, self.id).unwrap_or_default()")),
                        "playing" => ("", " -> bool", format!("aylis::prelude::{class}::is_playing(ui, self.id)")),
                        "ready" => ("", " -> bool", format!("aylis::prelude::{class}::is_ready(ui, self.id)")),
                        op => ("", "", format!("aylis::prelude::{class}::{op}(ui, self.id);")),
                    };
                    s.push_str(&format!("    pub fn {name}(self, ui: &mut Ui{params}){ret} {{\n        {body}\n    }}\n"));
                }
                _ => {}
            }
        }
        s.push_str("}\n");
    }
    s.end();
    s.begin(Part::Form);
    for f in &m.forms {
        s.item(&f.name);
        let ty = form_struct(&f.name);
        let fs: Vec<&(String, String)> = f.components.iter().filter(|(n, _)| !RUST_FORM_FIELDS.contains(&n.as_str())).collect();
        let optional = |n: &str| f.optional.contains(n);
        s.push_str(&format!(
            "\n/// O form {name}: os componentes (resolvidos ao abrir; os que só existem em algumas\n\
             /// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela\n\
             /// aberta tem a sua; os handlers são métodos dela.\n\
             pub struct {ty} {{\n    pub form: Form,\n",
            name = f.name
        ));
        for (n, c) in &fs {
            let field = if optional(n) { format!("Option<{c}>") } else { c.clone() };
            s.push_str(&format!("    pub {}: {field},\n", rust_ident(n)));
        }
        s.push_str(&format!("    pub data: super::{}::Data,\n}}\n\n", f.module));
        s.push_str(&format!(
            "/// Os componentes do {name} sem o estado, para o código fora dos handlers\n\
             /// (`{ty}::components(ui)`): uma cópia, que se usa à vontade com o `ui`.\n\
             #[derive(Clone, Copy, Debug)]\n\
             pub struct {ty}Components {{\n    pub form: Form,\n",
            name = f.name
        ));
        for (n, c) in &fs {
            let field = if optional(n) { format!("Option<{c}>") } else { c.clone() };
            s.push_str(&format!("    pub {}: {field},\n", rust_ident(n)));
        }
        s.push_str("}\n\n");
        // A linha tipada de cada `VirtualList`: as cópias das peças do modelo na linha do item.
        let rows = rust_list_rows(f, &ty, &optional);
        s.push_str(&rows.types);
        if !rows.methods.is_empty() {
            s.push_str(&format!("impl {ty}Components {{\n{}}}\n\n", rows.methods));
        }
        s.push_str(&format!("impl std::ops::Deref for {ty} {{\n    type Target = Form;\n    fn deref(&self) -> &Form {{\n        &self.form\n    }}\n}}\n\nimpl {ty} {{\n"));
        s.push_str(&rows.methods);
        // A montagem: o que não bate impede o form de abrir.
        s.push_str(&format!(
            "    /// Monta a instância de um {name} recém-criado (o `register` liga). Um componente que\n\
             \x20   /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.\n\
             \x20   pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {{\n\
             \x20       #[allow(unused_mut)] // um form sem componentes não acrescenta nada\n        let mut problems: Vec<String> = Vec::new();\n\
             \x20       let instance = Self {{\n            form: Form {{ id: root }},\n",
            name = f.name
        ));
        for (n, c) in &fs {
            let value = if optional(n) {
                format!("ui.find_in(root, \"{n}\").map(|id| {c} {{ id }})")
            } else {
                format!("{c} {{ id: handles::resolve(ui, root, \"{n}\", \"{c}\", &mut problems) }}")
            };
            s.push_str(&format!("            {}: {value},\n", rust_ident(n)));
        }
        s.push_str(&format!(
            "            data: Default::default(),\n        }};\n        \
             if !problems.is_empty() {{\n            \
             return Err(format!(\"o form {name} não bate com o código: {{}}\", problems.join(\"; \")));\n        }}\n        \
             ui.set_form_components(root, Box::new({ty}Components {{\n            form: instance.form,\n",
            name = f.name
        ));
        for (n, _) in &fs {
            let field = rust_ident(n);
            s.push_str(&format!("            {field}: instance.{field},\n"));
        }
        s.push_str("        }));\n        Ok(Box::new(instance))\n    }\n\n");
        // Fora dos handlers, ou num código que um handler do próprio form chama (quando a
        // instância está emprestada e o `get` dá `None`): a cópia dos componentes.
        s.push_str(&format!(
            "    /// Os componentes do {name} aberto (o primeiro, se houver dois), sem o estado: valem\n\
             \x20   /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no\n\
             \x20   /// código que um handler do próprio {name} chama (no handler mesmo, o `self`).\n\
             \x20   pub fn components(ui: &Ui) -> Option<{ty}Components> {{\n        ui.form_components(ui.find_path(\"{name}\")?)\n    }}\n\n",
            name = f.name
        ));
        // Criar uma janela do form, sem o nome em texto
        // no código do usuário: `FrmClientes::create(ui)?` e depois `ui.show(form)`.
        s.push_str(&format!(
            "    /// Cria o {name} (ou devolve o que já está criado); mostrar é com\n\
             \x20   /// `ui.show`.\n\
             \x20   pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {{\n        ui.create_form(\"{name}\")\n    }}\n\n",
            name = f.name
        ));
        // Um frame repetido (uma linha de lista, um cartão): mais uma instância dentro de
        // `parent`, já com os componentes tipados, em vez de montar a peça em código.
        s.push_str(&format!(
            "    /// Cria mais um {name} dentro de `parent` (uma linha, um cartão: cada um com a sua\n\
             \x20   /// instância e os handlers falando com ela) e devolve os componentes dele. O nome\n\
             \x20   /// segue livre no form de `parent` (`{name}`, `{name}2`...).\n\
             \x20   pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<{ty}Components, aylis::prelude::Error> {{\n\
             \x20       let root = ui.create_form_instance(\"{name}\")?;\n\
             \x20       let name = ui.free_name_in(parent, \"{name}\");\n\
             \x20       if let Err(e) = ui.set_name(root, &name).and_then(|_| ui.set_parent(root, Some(parent))) {{\n\
             \x20           ui.free(root);\n\
             \x20           return Err(e);\n\
             \x20       }}\n\
             \x20       // Como o componente Frame: sem `fill` próprio, transparente (G05).\n\
             \x20       if matches!(ui.get_prop(root, \"fill\"), Ok(aylis::prelude::PropValue::Null)) {{\n\
             \x20           let _ = ui.set_prop(root, \"fill\", aylis::prelude::Color::TRANSPARENT);\n\
             \x20       }}\n\
             \x20       ui.form_components(root).ok_or(aylis::prelude::Error::InvalidId)\n    }}\n\n\
             \x20   /// Os componentes de uma instância do {name} (a raiz dela: o `form.id` de um\n\
             \x20   /// [`create_in`](Self::create_in)).\n\
             \x20   pub fn components_of(ui: &Ui, root: ComponentId) -> Option<{ty}Components> {{\n        ui.form_components(root)\n    }}\n\n",
            name = f.name
        ));
        // Outro form chegando neste: o primeiro aberto.
        s.push_str(&format!(
            "    /// O {name} aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.\n\
             \x20   ///\n\
             \x20   /// Dentro de um handler do próprio {name}, dá `None`: a instância está emprestada ao\n\
             \x20   /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,\n\
             \x20   /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).\n\
             \x20   pub fn get(ui: &Ui) -> Option<&{ty}> {{\n        ui.form_instance(ui.find_path(\"{name}\")?)\n    }}\n\n\
             \x20   pub fn get_mut(ui: &mut Ui) -> Option<&mut {ty}> {{\n        let form = ui.find_path(\"{name}\")?;\n        ui.form_instance_mut(form)\n    }}\n",
            name = f.name
        ));
        // Pelo nome (`self.find_button("btn7")`) e o do evento
        // (`self.sender_as_button(ui, sender)`), pela classe.
        for class in Model::classes_of(f) {
            let sn = snake(class);
            s.push_str(&format!("\n    /// O {class} deste form com o nome (`None` se não há um {class} com ele).\n    pub fn find_{sn}(&self, name: &str) -> Option<{class}> {{\n        match name {{\n"));
            for (n, _) in fs.iter().filter(|(_, c)| c == class) {
                let value = if optional(n) { format!("self.{}", rust_ident(n)) } else { format!("Some(self.{})", rust_ident(n)) };
                s.push_str(&format!("            \"{n}\" => {value},\n"));
            }
            s.push_str("            _ => None,\n        }\n    }\n");
            s.push_str(&format!(
                "\n    /// O {class} que disparou o evento (`None` se o `sender` não é um {class} deste form).\n    pub fn sender_as_{sn}(&self, ui: &Ui, sender: ComponentId) -> Option<{class}> {{\n        self.find_{sn}(ui.name(sender)?)\n    }}\n"
            ));
        }
        s.push_str("}\n");
    }
    s.end();
    s
}

/// A assinatura tipada de um handler: quem disparou e o valor que os eventos declaram.
pub(crate) fn signature_for(events: &[(String, String)]) -> Option<HandlerSig> {
    handler_signature(events)
}

/// O tipo que o evento declara no catálogo: `"event:key"` → `key`, e também o de um
/// evento-pergunta tipado (`"question:key;event:key"`, o `on_key_down`).
fn declared_event(text: &str) -> Option<&str> {
    text.strip_prefix("event:").or_else(|| text.strip_prefix("question:")?.split_once(";event:").map(|(_, t)| t))
}

/// O enum da tecla física no `KeyEvent`.
const KEY_CODE: &str = "KeyCode";

// ---------------------------------------------------------------------------
// Os registros (o resultado dos métodos com campos, em JSON no fio): um tipo com os campos e a
// leitura do JSON.

type Records = BTreeMap<String, Vec<(String, Kind)>>;

/// Os registros na ordem em que cada um vem depois dos que ele tem dentro (o `VideoMode` antes
/// do `Monitor`): o arquivo sai em ordem estável.
fn record_order(records: &Records) -> Vec<String> {
    // `seen`: os já visitados (um registro que se contém, os filhos de um nó, não volta a ele).
    fn visit(name: &str, records: &Records, seen: &mut BTreeSet<String>, out: &mut Vec<String>) {
        if !seen.insert(name.to_string()) {
            return;
        }
        if let Some(fields) = records.get(name) {
            for (_, k) in fields {
                if let Kind::Record(n) | Kind::RecordList(n) = k {
                    visit(n, records, seen, out);
                }
            }
            out.push(name.to_string());
        }
    }
    let (mut out, mut seen) = (Vec::new(), BTreeSet::new());
    for name in records.keys() {
        visit(name, records, &mut seen, &mut out);
    }
    out
}

/// O campo de um registro como o gerador lê e grava: os tipos que um campo pode ter (o resto
/// vai como texto).
fn field_kind(k: &Kind) -> Kind {
    match k {
        Kind::Bool | Kind::Int | Kind::Float | Kind::Text | Kind::Color | Kind::Date | Kind::DateTime | Kind::List | Kind::NumberList | Kind::Record(_) | Kind::RecordList(_) | Kind::Enum(_) => k.clone(),
        _ => Kind::Text,
    }
}

/// Um campo de registro que é medida (`width`, `min_width`...): o 0 é um valor, e não informar é
/// "o padrão do controle". No Rust vira `Option<f64>`, como a cor vira `Option<Color>`.
fn is_measure(field: &str) -> bool {
    matches!(field, "width" | "min_width" | "max_width" | "height" | "min_height" | "max_height")
}

fn rust_records(records: &Records, order: &[String], enums: &BTreeMap<String, EnumDef>) -> String {
    let mut s = String::new();
    for name in order {
        let fields = &records[name];
        s.push_str(&format!("\n/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).\n#[derive(Clone, Debug, PartialEq)]\npub struct {name} {{\n"));
        for (f, k) in fields {
            let ty = match field_kind(k) {
                Kind::Bool => "bool".to_string(),
                Kind::Int => "i64".into(),
                Kind::Float if is_measure(f) => "Option<f64>".into(),
                Kind::Float => "f64".into(),
                // Sem cor: a do tema (e não um `#00000000`, que some com o texto).
                Kind::Color => "Option<aylis::prelude::Color>".into(),
                Kind::Date => "Option<aylis::prelude::Date>".into(),
                Kind::DateTime => "Option<aylis::prelude::DateTime>".into(),
                Kind::List => "Vec<String>".into(),
                Kind::NumberList => "Vec<f64>".into(),
                Kind::Record(n) => format!("Option<Box<{n}>>"),
                Kind::RecordList(n) => format!("Vec<{n}>"),
                k @ Kind::Enum(_) => rust_ty(&k, enums),
                _ => "String".into(),
            };
            s.push_str(&format!("    pub {}: {ty},\n", rust_ident(f)));
        }
        s.push_str(&format!("}}\n\nimpl {name} {{\n    /// O registro lido do JSON.\n    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {{\n        Self {{\n"));
        for (f, k) in fields {
            let get = format!("v.get(\"{f}\")");
            let value = match field_kind(k) {
                Kind::Bool => format!("{get}.and_then(|x| x.as_bool()).unwrap_or_default()"),
                Kind::Int => format!("{get}.and_then(|x| x.as_i64()).unwrap_or_default()"),
                Kind::Float if is_measure(f) => format!("{get}.and_then(|x| x.as_f64())"),
                Kind::Float => format!("{get}.and_then(|x| x.as_f64()).unwrap_or_default()"),
                Kind::Color => format!("{get}.and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex)"),
                Kind::Date => format!("{get}.and_then(|x| x.as_str()).and_then(aylis::prelude::Date::parse_iso)"),
                Kind::DateTime => format!("{get}.and_then(|x| x.as_str()).and_then(aylis::prelude::DateTime::parse_iso)"),
                Kind::List => format!("{get}.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()"),
                Kind::NumberList => format!("{get}.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default()"),
                Kind::Record(n) => format!("{get}.filter(|x| x.is_object()).map(|x| Box::new({n}::from_json(x)))"),
                Kind::RecordList(n) => format!("{get}.and_then(|x| x.as_array()).map(|a| a.iter().map({n}::from_json).collect()).unwrap_or_default()"),
                k @ Kind::Enum(_) => {
                    let ty = rust_ty(&k, enums);
                    format!("{get}.and_then(|x| x.as_str()).and_then(<{ty} as aylis::prelude::PropEnum>::from_name).or_else(|| <{ty} as aylis::prelude::PropEnum>::from_index(0)).expect(\"enum\")")
                }
                _ => format!("{get}.and_then(|x| x.as_str()).unwrap_or_default().to_string()"),
            };
            s.push_str(&format!("            {}: {value},\n", rust_ident(f)));
        }
        s.push_str("        }\n    }\n\n    /// O registro em JSON.\n    pub fn to_json(&self) -> aylis::json::serde_json::Value {\n        let mut m = aylis::json::serde_json::Map::new();\n");
        for (f, k) in fields {
            let id = rust_ident(f);
            // Sem valor (a cor e a medida): o campo fica de fora, e o controle usa o padrão.
            let optional = match field_kind(k) {
                Kind::Color => Some(".to_hex()"),
                Kind::Float if is_measure(f) => Some(""),
                _ => None,
            };
            if let Some(to) = optional {
                s.push_str(&format!("        if let Some(x) = self.{id} {{\n            m.insert(\"{f}\".into(), aylis::json::serde_json::Value::from(x{to}));\n        }}\n"));
                continue;
            }
            let value = match field_kind(k) {
                // Os `Copy` vão por valor (o `.clone()` neles o clippy recusa num código que o
                // usuário não edita).
                Kind::Bool | Kind::Int | Kind::Float => format!("aylis::json::serde_json::Value::from(self.{id})"),
                Kind::Date | Kind::DateTime => format!("aylis::json::serde_json::Value::from(self.{id}.map(|d| d.to_string()).unwrap_or_default())"),
                Kind::Record(_) => format!("self.{id}.as_ref().map_or(aylis::json::serde_json::Value::Null, |r| r.to_json())"),
                Kind::RecordList(_) => format!("aylis::json::serde_json::Value::Array(self.{id}.iter().map(|r| r.to_json()).collect())"),
                Kind::Enum(_) => format!("aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.{id}))"),
                _ => format!("aylis::json::serde_json::Value::from(self.{id}.clone())"),
            };
            s.push_str(&format!("        m.insert(\"{f}\".into(), {value});\n"));
        }
        s.push_str(
            "        aylis::json::serde_json::Value::Object(m)\n    }\n\n    /// A lista em JSON, como a tela grava.\n    pub fn list_text(items: &[Self]) -> String {\n        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()\n    }\n\n\
             \x20   /// A lista do texto com o JSON (vazia se não é uma lista).\n    pub fn list_from_text(text: &str) -> Vec<Self> {\n        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()\n    }\n}\n",
        );
        s.push_str(&format!("\nimpl Default for {name} {{\n    fn default() -> Self {{\n        Self::from_json(&aylis::json::serde_json::Value::Null)\n    }}\n}}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Todo registro que um evento leva está no `aylis::prelude` ou na lista dos que vão pelo
    /// `aylis::controls`: senão o esqueleto do handler não compila (o `Chart.on_click` usava
    /// `aylis::prelude::ChartClick`).
    #[test]
    fn every_event_record_resolves_in_rust() {
        let lib = include_str!("../../aylis/src/lib.rs");
        let start = lib.find("pub mod prelude").expect("o prelude");
        let prelude = &lib[start..];
        let prelude = &prelude[..prelude.find("
}
").unwrap_or(prelude.len())];
        let has = |name: &str| prelude.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == name);
        let catalog = catalog();
        let mut missing = Vec::new();
        for (class, props) in catalog.map.iter().filter(|(c, v)| !c.starts_with('$') && v.is_object()) {
            for event in props.as_object().into_iter().flat_map(|o| o.keys()).filter(|k| k.starts_with("on_")) {
                if let Some(EventKind::Value(Kind::Record(n))) = catalog.event_kind(class, event) {
                    let listed = EVENT_RECORDS_OUTSIDE_PRELUDE.contains(&n.as_str());
                    if has(&n) == listed {
                        missing.push(format!("{class}.{event}: {n} (no prelude: {}, na lista: {listed})", has(&n)));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }

    /// Os registros tipados em Rust: a cor e a medida sem valor são `None` (e ficam fora do
    /// JSON: o controle usa o padrão do tema, e não um `#00000000` que some com o texto), e o
    /// `to_json` não faz `.clone()` nos `Copy` (o clippy recusa num código que o usuário não
    /// edita).
    #[test]
    fn typed_records_have_no_value_and_no_clone_on_copy() {
        let catalog = Catalog::load();
        let text = rust_records(&catalog.records, &record_order(&catalog.records), &catalog.enums);
        let column = text.split("pub struct ColumnSpec {").nth(1).and_then(|t| t.split("\n}").next()).expect("o ColumnSpec");
        assert!(column.contains("pub text_color: Option<aylis::prelude::Color>,"), "{column}");
        assert!(column.contains("pub width: Option<f64>,"), "{column}");
        let series = text.split("pub struct ChartSeries {").nth(1).and_then(|t| t.split("\n}").next()).expect("o ChartSeries");
        assert!(series.contains("pub color: Option<aylis::prelude::Color>,") && series.contains("pub width: Option<f64>,"), "{series}");
        assert!(text.contains("if let Some(x) = self.text_color {"), "a cor sem valor fica de fora do JSON");
        for (name, fields) in &catalog.records {
            let one = rust_records(&catalog.records, std::slice::from_ref(name), &catalog.enums);
            for (f, k) in fields {
                if matches!(field_kind(k), Kind::Bool | Kind::Int | Kind::Float) {
                    assert!(!one.contains(&format!("self.{}.clone()", rust_ident(f))), "{name}.{f}: .clone() num Copy");
                }
            }
        }
    }

    /// A tecla física é o `KeyCode` do framework, com os nomes do núcleo, e o Rust não gera
    /// outro enum com o mesmo nome.
    #[test]
    fn the_key_code_is_the_core_type() {
        let catalog = Catalog::load();
        let def = &catalog.enums[KEY_CODE];
        assert_eq!(def.values.first().map(String::as_str), Some("Unidentified"));
        assert!(def.values.iter().any(|v| v == "IntlRo") && def.values.len() == aylis_core::KeyCode::all().len());
        let enums: BTreeMap<String, EnumDef> = [(KEY_CODE.to_string(), def.clone())].into_iter().collect();
        assert!(!types(&enums, &Records::new()).contains("enum KeyCode"));
    }

    /// O `font_weight` usa o `FontWeight` do núcleo (`SemiBold`, com o `default` como `None`), e
    /// o Rust não gera outro enum com o mesmo nome (`Semibold`).
    #[test]
    fn the_font_weight_is_the_core_type() {
        let catalog = Catalog::load();
        let name = catalog.enum_of.get(&("Label".to_string(), "font_weight".to_string())).expect("o font_weight do Label");
        assert_eq!(rust_ty(&Kind::Enum(name.clone()), &catalog.enums), "Option<aylis::prelude::FontWeight>");
        assert!(!rust_types(&catalog.enums).contains("pub enum FontWeight"));
    }

    #[test]
    fn rust_names() {
        assert_eq!(pascal("font_size"), "FontSize");
        assert_eq!(rust_ident("type"), "r#type");
        assert_eq!(rust_ident("self"), "self_");
    }
}
