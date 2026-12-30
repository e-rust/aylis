//! As ferramentas do MCP que não precisam de janela: as do form aberto num [`Document`] e as do
//! catálogo de classes. A IDE e o `aylis-tool mcp` usam estas mesmas, para a chamada responder igual
//! com e sem a IDE.

use aylis_core::{ComponentId, Ui};
use aylis_project::Project;
use serde_json::{Value, json};

use crate::document::{Document, class_of};

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Roda a ferramenta `name` no form `doc` (do `project`, se houver). `None`: não é uma das daqui.
/// O `name` do `set_property` fica com quem chama: ele muda também o resto do projeto.
pub fn form_tool(doc: &mut Document, project: Option<&Project>, name: &str, args: &Value) -> Option<Result<Value, String>> {
    const TOOLS: &[&str] = &[
        "list_components", "get_component", "set_property", "add_component", "set_properties", "move_component", "delete_component",
        "get_layout", "set_layout", "patch_layout", "class_info", "list_classes", "undo", "redo",
    ];
    TOOLS.contains(&name).then(|| run(doc, project, name, args))
}

fn run(doc: &mut Document, project: Option<&Project>, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "set_property" => set_property(doc, args),
        "undo" | "redo" => {
            let done = if name == "undo" { doc.undo() } else { doc.redo() };
            Ok(Value::String(if done { format!("{name} feito") } else { "nada a fazer".into() }))
        }
        "list_components" => {
            Ok(Value::String(component_tree(&doc.ui, &doc.tree())))
        }
        "get_component" => {
            let id = component(doc, arg(args, "component"))?;
            let mut props = doc.props_json(id);
            props.insert("class".into(), Value::from(class_of(&doc.ui, id)));
            Ok(Value::Object(props))
        }
        "add_component" => {
            let class = arg(args, "class");
            let parent = arg(args, "parent");
            let parent_id = if parent.is_empty() { None } else { Some(doc.ui.find_in(doc.root, parent).ok_or_else(|| format!("não achei '{parent}'"))?) };
            // O Frame mostra outro form: o componente vai no form dele, não no Frame.
            if parent_id.is_some_and(|p| doc.ui.class_name(p) == Some("Frame")) {
                return Err(format!("{parent} é um Frame (mostra o form da propriedade `form`): abra o form dele (open_form) e ponha o componente lá"));
            }
            // O dono escolhido vira a seleção: `add` põe os não visuais nele e os visuais
            // no contêiner sob o ponto (aqui, o canto dele).
            if let Some(p) = parent_id {
                doc.select(Some(p));
            }
            let at = parent_id.and_then(|p| doc.rect_of(p)).map(|r| aylis_core::PointF::new(r.x + 8.0, r.y + 8.0));
            doc.begin_change();
            let id = doc.add_in(class, at, parent_id)?;
            let wanted = arg(args, "name");
            if !wanted.is_empty() {
                doc.rename_component(id, wanted)?;
            }
            doc.select(Some(id));
            Ok(Value::String(doc.ui.name(id).unwrap_or_default().to_string()))
        }
        // Várias propriedades em vários componentes numa chamada (M15 do Tabernáculo): cada
        // propriedade é um passo do desfazer, em todos de uma vez.
        "set_properties" => {
            let names: Vec<String> = args.get("components").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let props = args.get("properties").and_then(Value::as_object).ok_or("informe `properties`: { \"propriedade\": valor, ... }")?;
            let targets: Vec<ComponentId> = if names.is_empty() { vec![component(doc, "")?] } else { names.iter().map(|n| component(doc, n)).collect::<Result<_, _>>()? };
            let all: Vec<(String, Value)> = props
                .iter()
                .map(|(k, v)| (k.clone(), if targets.iter().all(|&t| is_event(doc, t, k)) { event_value(v.clone()) } else { v.clone() }))
                .collect();
            refuse_route_params(doc, &targets, &all)?;
            let mut done = Vec::new();
            for (property, value) in &all {
                if property == "name" {
                    return Err("o `name` muda por set_property (um componente por vez, com o resto do projeto)".into());
                }
                crate::project::register_icons_in(&mut doc.ui, &value.to_string());
                doc.set_prop_many(&targets, property, value).map_err(|e| format!("{property}: {e}"))?;
                done.push(property.clone());
            }
            Ok(json!({ "components": targets.len(), "properties": done }))
        }
        "move_component" => {
            let id = component(doc, arg(args, "component"))?;
            let parent = component(doc, arg(args, "parent"))?;
            let index = args.get("index").and_then(Value::as_u64).map(|i| i as usize);
            doc.move_component(id, parent, index)?;
            Ok(Value::String("movido".into()))
        }
        "delete_component" => {
            let id = component(doc, arg(args, "component"))?;
            if id == doc.root {
                return Err("o form não pode ser excluído".into());
            }
            doc.select(Some(id));
            doc.delete_selected();
            Ok(Value::String("excluído".into()))
        }
        "get_layout" => {
            let json = doc.to_json()?;
            Ok(serde_json::from_str(&json).map_err(|e| e.to_string())?)
        }
        "set_layout" => {
            // O layout pelo texto, ou por um arquivo (`layout_file`: um layout grande não precisa
            // ir e voltar inteiro na conversa).
            let layout = match (args.get("layout"), arg(args, "layout_file")) {
                (Some(Value::String(s)), _) => s.clone(),
                (Some(v), _) if !v.is_null() => v.to_string(),
                (_, file) if !file.is_empty() => std::fs::read_to_string(file).map_err(|e| format!("não consegui ler {file}: {e}"))?,
                _ => return Err("falta \"layout\" (ou \"layout_file\")".into()),
            };
            apply_layout(doc, project, &layout, args.get("dry_run").and_then(Value::as_bool).unwrap_or(false))
        }
        "patch_layout" => {
            // Troca só o componente `component` (e os filhos dele) pelo JSON dado, sem mandar o
            // form inteiro.
            let name = arg(args, "component");
            let node: Value = match args.get("layout") {
                Some(Value::String(s)) => serde_json::from_str(s).map_err(|e| format!("JSON inválido: {e}"))?,
                Some(v) if v.is_object() => v.clone(),
                _ => return Err("falta \"layout\" (o objeto do componente, com class, name, propriedades e children)".into()),
            };
            let mut layout: Value = serde_json::from_str(&doc.to_json()?).map_err(|e| e.to_string())?;
            if !replace_node(&mut layout["root"], name, node) {
                return Err(format!("o form aberto não tem o componente '{name}'"));
            }
            apply_layout(doc, project, &layout.to_string(), args.get("dry_run").and_then(Value::as_bool).unwrap_or(false))
        }
        "class_info" => {
            let class = arg(args, "class");
            let inherited = args.get("inherited").and_then(Value::as_bool).unwrap_or(false);
            class_info(doc, class, inherited).ok_or_else(|| format!("não há a classe '{class}' (list_classes mostra as da paleta)"))
        }
        "list_classes" => {
            let mut by_category: std::collections::BTreeMap<String, Vec<Value>> = Default::default();
            for c in doc.ui.registry().iter().filter(|c| c.name != "Form" && c.name != "DataModule" && doc.offers_class(c.name)) {
                let variants: Vec<String> = doc.ui.variants_of(c.name).into_iter().map(|v| v.name).collect();
                by_category.entry(c.category.to_string()).or_default().push(json!({ "class": c.name, "variants": variants }));
            }
            // As que só o Aylis do projeto tem: a IDE as mostra como uma caixa.
            for class in doc.aylis.iter().flat_map(|o| o.newer_classes()) {
                by_category.entry("Só no Aylis do projeto".into()).or_default().push(json!({ "class": class, "variants": [] }));
            }
            Ok(json!(by_category))
        }
        _ => Err(format!("ferramenta desconhecida: {name}")),
    }
}

/// O [`aylis_json::class_info`] do Aylis do projeto: sem o que ele não tem e com o que só ele tem.
fn class_info(doc: &Document, class: &str, inherited: bool) -> Option<Value> {
    let info = aylis_json::class_info(&doc.ui, class, inherited);
    let Some(other) = &doc.aylis else { return info };
    let mut info = info.unwrap_or_else(|| json!({ "class": class, "category": "Só no Aylis do projeto", "properties": {}, "events": [] }));
    let class = info["class"].as_str().unwrap_or(class).to_string();
    let theirs = other.class(&class)?;
    if let Some(props) = info["properties"].as_object_mut() {
        props.retain(|name, _| !other.lacks_prop(&class, name));
    }
    if let Some(events) = info["events"].as_array_mut() {
        events.retain(|e| e.as_str().is_none_or(|name| !other.lacks_prop(&class, name)));
    }
    // Numa classe que só ele tem, o que todo controle tem fica de fora, como nas outras.
    let common = other.class("Layout").filter(|_| !inherited && other.newer_class(&class));
    for (name, kind) in theirs.iter().filter(|(name, _)| other.newer_prop(&class, name) && !common.is_some_and(|c| c.contains_key(*name))) {
        let event = kind.as_str().is_some_and(|k| k.starts_with("event:") || k.starts_with("question:"));
        if name.contains('(') {
            let mut methods = info["methods"].as_array().cloned().unwrap_or_default();
            methods.push(json!(name));
            info["methods"] = Value::Array(methods);
        } else if event {
            info["events"].as_array_mut()?.push(json!(name));
        } else {
            info["properties"][name] = kind.clone();
        }
    }
    Some(info)
}

/// Muda uma propriedade de um componente (menos o `name`).
fn set_property(doc: &mut Document, args: &Value) -> Result<Value, String> {
    let id = component(doc, arg(args, "component"))?;
    let property = arg(args, "property");
    let value = args.get("value").cloned().unwrap_or(Value::Null);
    // Um lado das bordas (`margins.left`) com o número em texto ("4"; M09 do Tabernáculo).
    let value = match value.as_str().map(str::trim).and_then(|t| t.parse::<f64>().ok()) {
        Some(n) if property.contains('.') => json!(n),
        _ => value,
    };
    // Um evento vazio (`""` ou `null`, que o agente às vezes manda como texto) desliga o
    // handler, como apagar no Object Inspector: antes dava erro ou ligava a um "null".
    // Uma propriedade com nome de evento (o `on_error_response` do `ApiServer`) é texto comum:
    // o vazio a limpa, e o `null` era recusado (relatado por um app, 22/12).
    let value = if is_event(doc, id, property) { event_value(value) } else { value };
    refuse_route_params(doc, &[id], &[(property.to_string(), value.clone())])?;
    if let Some(text) = value.as_str() {
        crate::project::register_icons_in(&mut doc.ui, &format!("\"{text}\""));
    }
    doc.begin_change();
    doc.set_prop(id, property, &value)?;
    Ok(Value::String(format!("{property} alterado")))
}

/// Roda uma ferramenta que só lê a documentação ou os pacotes de ícones. `None`: não é uma delas.
pub fn catalog_tool(name: &str, args: &Value) -> Option<Result<Value, String>> {
    match name {
        "component_docs" => Some(component_docs(args)),
        "search_icons" => Some(search_icons(args)),
        _ => None,
    }
}

fn component_docs(args: &Value) -> Result<Value, String> {
    // A página do componente na documentação (a mesma do site), sob demanda; com
    // `property`, só o que é dela: a linha da tabela e a seção escrita à mão, se houver
    // (decidido com o autor em 11/11: a explicação fica na documentação, e só o essencial
    // vai para o contexto).
    let class = arg(args, "class");
    if !aylis_project::is_identifier(class) {
        return Err("informe a classe (Button, Panel, Chart...)".into());
    }
    // Instalado, em `aylis\docs\referencia` (o instalador não leva os exemplos); no
    // repositório, nas páginas da Landing.
    let root = std::path::PathBuf::from(aylis_project::codegen::aylis_root());
    let dir = [root.join("docs/referencia"), root.join("examples/Landing/assets/docs/componentes")].into_iter().find(|d| d.is_dir()).unwrap_or_default();
    let page = std::fs::read_to_string(dir.join(format!("{class}.md"))).map_err(|_| format!("não achei a documentação do {class} (aylis-tool docs refaz)"))?;
    let property = arg(args, "property");
    if property.is_empty() {
        return Ok(Value::String(page));
    }
    let row = |text: &str| text.lines().find(|l| l.starts_with(&format!("| `{property}` |"))).map(str::to_string);
    // As comuns a todo controle estão na página delas.
    let found = row(&page).or_else(|| std::fs::read_to_string(dir.join("controles.md")).ok().and_then(|t| row(&t)));
    let Some(line) = found else { return Err(format!("o {class} não tem a propriedade '{property}' (class_info lista as que tem)")) };
    let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
    let mut out = format!("{property} ({}; {}): {}", cells.get(1).unwrap_or(&""), cells.get(2).unwrap_or(&""), cells.get(3).filter(|c| !c.is_empty()).unwrap_or(&"(sem explicação ainda)"));
    // A seção `### propriedade` do texto escrito à mão.
    let lines: Vec<&str> = page.lines().collect();
    if let Some(start) = lines.iter().position(|l| l.trim_start_matches('#').trim().trim_matches('`') == property && l.starts_with("###")) {
        let end = lines[start + 1..].iter().position(|l| l.starts_with("##")).map_or(lines.len(), |e| start + 1 + e);
        out.push_str("\n\n");
        out.push_str(lines[start + 1..end].join("\n").trim());
    }
    Ok(Value::String(out))
}

fn search_icons(args: &Value) -> Result<Value, String> {
    // Os nomes dos pacotes de ícones (`pacote:nome`, como vão no `icon`), pela palavra;
    // lidos uma vez (os arquivos somam ~13 MB). Relatório do InsightDB, 11/11: não havia
    // como achar um ícone pelo MCP.
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let dir = aylis_project::codegen::resources_dir().join("icons");
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "txt") {
                continue;
            }
            let Some(pack) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            out.extend(text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(name, _)| format!("{pack}:{name}")));
        }
        out
    });
    let words: Vec<String> = arg(args, "query").to_lowercase().split_whitespace().map(str::to_string).collect();
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(40) as usize;
    let found: Vec<&String> = names.iter().filter(|n| words.iter().all(|w| n.to_lowercase().contains(w))).take(limit).collect();
    let mut result = json!({ "icons": found, "note": "use no `icon` do componente como está (pacote:nome); no código Rust, a constante (aylis::icons::material::ADD)" });
    // Os nomes antigos do Material Icons (`expand_more`) que a busca acha: o nome atual
    // (o app usa os atuais, sem apelidos).
    let renamed: serde_json::Map<String, Value> = aylis_icons::renamed_names()
        .filter(|(old, _)| !words.is_empty() && words.iter().all(|w| old.contains(w.trim_start_matches("material:"))))
        .take(limit)
        .map(|(old, new)| (format!("material:{old}"), if new.is_empty() { Value::Null } else { Value::from(format!("material:{new}")) }))
        .collect();
    if !renamed.is_empty() {
        result["renamed"] = Value::Object(renamed);
        result["renamed_note"] = Value::from("nomes antigos do Material Icons que o pacote não tem, com o nome atual (null: sem equivalente); vale igual para material-rounded e material-sharp");
    }
    Ok(result)
}

/// O componente pelo nome no form (vazio: o form).
fn component(doc: &Document, name: &str) -> Result<ComponentId, String> {
    if name.is_empty() {
        return Ok(doc.root);
    }
    doc.ui.find_in(doc.root, name).ok_or_else(|| format!("o form aberto não tem o componente '{name}'"))
}

/// A árvore do `list_components`: uma linha por componente, `nome Classe`, recuada dois espaços
/// por nível (o recuo diz o pai). Um objeto por componente custava três vezes mais, e o pai pelo
/// nome saía vazio debaixo de um componente sem nome (o mesmo vazio do form).
pub fn component_tree(ui: &Ui, tree: &[(ComponentId, usize)]) -> String {
    let mut out = String::new();
    for &(id, depth) in tree {
        let name = ui.name(id).filter(|n| !n.is_empty()).unwrap_or("(sem nome)");
        out.push_str(&"  ".repeat(depth));
        out.push_str(name);
        out.push(' ');
        out.push_str(class_of(ui, id));
        out.push('\n');
    }
    out
}

/// Confere o layout inteiro e devolve **todos** os erros de uma vez; sem erro, troca o form
/// aberto (com `dry_run`, só confere). Antes parava no primeiro erro, e um layout de 24 KB com
/// cinco erros ia e voltava cinco vezes (relatório do RTSPlayer, 10/11).
fn apply_layout(doc: &mut Document, project: Option<&Project>, layout: &str, dry_run: bool) -> Result<Value, String> {
    // A raiz com o nome de outro form do projeto (um layout copiado do principal): trocar o form
    // aberto por ele renomearia este para o nome daquele, e o salvar seguinte iria para o form
    // errado (relatório do InsightDB, 11/11).
    if let Some(root_name) = serde_json::from_str::<Value>(layout).ok().and_then(|v| v["root"]["name"].as_str().map(str::to_string)) {
        let open = doc.form_name();
        if !root_name.eq_ignore_ascii_case(&open) && project.is_some_and(|p| p.form(&root_name).is_some()) {
            return Err(format!(
                "a raiz do layout é o form {root_name}, mas o aberto é o {open}: para mudar o {root_name}, abra ele (open_form); para este, use \"name\": \"{open}\" na raiz"
            ));
        }
    }
    let mut errors = aylis_json::validate(&mut doc.ui, layout);
    if !errors.is_empty() {
        // O que só o Aylis do projeto tem, e o que o form já tinha e fica guardado, não é erro.
        let value: Value = serde_json::from_str(layout).unwrap_or_default();
        if let Some(other) = &doc.aylis {
            errors.retain(|e| !aylis_project::check::only_newer(other, &value, e));
        }
        let current = doc.to_json()?;
        let before: Vec<String> = aylis_json::validate(&mut doc.ui, &current).iter().map(ToString::to_string).collect();
        errors.retain(|e| !before.contains(&e.to_string()));
    }
    if !errors.is_empty() {
        let list: Vec<String> = errors.iter().map(ToString::to_string).collect();
        return Err(format!("{} erro(s) no layout (nada foi trocado):\n- {}", list.len(), list.join("\n- ")));
    }
    if let Ok(after) = serde_json::from_str::<Value>(layout) {
        new_param_problems(doc, &after)?;
    }
    if dry_run {
        return Ok(Value::String("o layout carrega sem erros (dry_run: nada foi trocado)".into()));
    }
    crate::project::register_icons_in(&mut doc.ui, layout);
    doc.replace_json(layout)?;
    Ok(Value::String("layout trocado".into()))
}

/// Recusa a mudança que deixa uma rota da API com um parâmetro inválido (o nome, o tipo, o lugar):
/// a rota sairia do código gerado, e o erro só aparecia ao executar (relatado por um app, 18/12).
/// Só o erro novo: um form que já tinha um continua aceitando as outras mudanças.
fn new_param_problems(doc: &Document, after: &Value) -> Result<(), String> {
    let before: Value = serde_json::from_str(&doc.to_json()?).map_err(|e| e.to_string())?;
    let old = aylis_api::model::param_problems(&before);
    let new: Vec<String> = aylis_api::model::param_problems(after).into_iter().filter(|p| !old.contains(p)).collect();
    if new.is_empty() {
        return Ok(());
    }
    Err(format!("{} erro(s) nas rotas da API (nada foi trocado):\n- {}", new.len(), new.join("\n- ")))
}

/// O mesmo para mudar propriedades: as das rotas (onde ficam os parâmetros), conferidas no JSON do
/// form com elas.
pub fn refuse_route_params(doc: &Document, targets: &[ComponentId], props: &[(String, Value)]) -> Result<(), String> {
    let names: Vec<String> = {
        targets.iter().filter(|&&id| doc.ui.class_name(id).is_some_and(|c| c == "ApiRoute")).filter_map(|&id| doc.ui.name(id).map(str::to_string)).collect()
    };
    if names.is_empty() {
        return Ok(());
    }
    let mut after: Value = serde_json::from_str(&doc.to_json()?).map_err(|e| e.to_string())?;
    fn set(node: &mut Value, names: &[String], props: &[(String, Value)]) {
        if node["name"].as_str().is_some_and(|n| names.iter().any(|w| w == n)) {
            for (key, value) in props {
                node[key.as_str()] = value.clone();
            }
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            children.iter_mut().for_each(|c| set(c, names, props));
        }
    }
    set(&mut after["root"], &names, props);
    new_param_problems(doc, &after)
}

/// Troca o nó com o nome `name` (na árvore do JSON do layout) por `node`.
fn replace_node(at: &mut Value, name: &str, node: Value) -> bool {
    if at.get("name").and_then(Value::as_str) == Some(name) {
        *at = node;
        return true;
    }
    let Some(children) = at.get_mut("children").and_then(Value::as_array_mut) else { return false };
    let mut node = Some(node);
    for child in children {
        if let Some(n) = node.take() {
            if replace_node(child, name, n.clone()) {
                return true;
            }
            node = Some(n);
        }
    }
    false
}

/// O nome do handler que o agente manda no `set_property` de um evento: o texto puro
/// (`btn_click`) ou o nome em JSON, como a descrição da ferramenta diz (`"\"btn_click\""`, que
/// era recusado como nome inválido). Vazio ou `null` desliga o handler, como apagar no Object
/// Inspector.
pub fn event_value(value: Value) -> Value {
    let Some(text) = value.as_str().map(str::trim) else { return value };
    let text = match serde_json::from_str::<Value>(text) {
        Ok(Value::String(inner)) => inner.trim().to_string(),
        _ => text.to_string(),
    };
    if text.is_empty() || text == "null" { Value::Null } else { Value::String(text) }
}

/// `property` é um evento de `id`: um dos comuns (`on_click`) ou um declarado pela classe (o
/// `on_change` do Edit), que também aparece entre as propriedades dela. O `null` deste ligava um
/// handler chamado "null" (relatado por um app, 24/12).
pub fn is_event(doc: &Document, id: ComponentId, property: &str) -> bool {
    aylis_project::codegen::is_event_key(property) && doc.ui.prop_info(id, property).is_none_or(|i| i.kind == aylis_core::PropKind::Event)
}

/// O tamanho pedido ao `new_frame` (`width` e `height`).
fn size_of(args: &Value) -> Vec<(&'static str, Value)> {
    ["width", "height"].into_iter().filter_map(|k| args.get(k).filter(|v| v.is_number()).map(|v| (k, v.clone()))).collect()
}

/// `new_frame`: prepara o form do frame, com o fundo transparente (o `Frame` e o `create_in` mostram o
/// fundo de quem o põe, G05) e o tamanho pedido.
pub fn frame_form(doc: &mut Document, args: &Value) -> Result<(), String> {
    let root = doc.root;
    doc.begin_change();
    doc.set_prop(root, "fill", &json!("transparent"))?;
    for (key, value) in size_of(args) {
        doc.set_prop(root, key, &value)?;
    }
    Ok(())
}

/// `new_frame` com `host`: põe no form `doc` um `Frame` mostrando o form `form` (`parent`,
/// `frame_name`, `align` e o tamanho em `args`). Devolve o nome dele.
pub fn add_frame(doc: &mut Document, form: &str, args: &Value) -> Result<String, String> {
    let parent = arg(args, "parent");
    let parent_id = if parent.is_empty() { None } else { Some(doc.ui.find_in(doc.root, parent).ok_or_else(|| format!("o form {} não tem '{parent}'", doc.form_name()))?) };
    if parent_id.is_some_and(|p| doc.ui.class_name(p) == Some("Frame")) {
        return Err(format!("{parent} é um Frame: escolha o contêiner onde o Frame novo vai"));
    }
    if let Some(p) = parent_id {
        doc.select(Some(p));
    }
    let at = parent_id.and_then(|p| doc.rect_of(p)).map(|r| aylis_core::PointF::new(r.x + 8.0, r.y + 8.0));
    doc.begin_change();
    let id = doc.add_in("Frame", at, parent_id)?;
    let wanted = arg(args, "frame_name");
    if !wanted.is_empty() {
        doc.rename_component(id, wanted)?;
    }
    doc.set_prop(id, "form", &json!(form))?;
    for (key, value) in size_of(args) {
        doc.set_prop(id, key, &value)?;
    }
    let align = arg(args, "align");
    if !align.is_empty() {
        doc.set_prop(id, "align", &json!(align))?;
    }
    doc.select(Some(id));
    Ok(doc.ui.name(id).unwrap_or_default().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `set_property` de um evento aceita o nome em JSON (`"\"btn_click\""`, como a descrição
    /// da ferramenta diz) e o texto puro; vazio e `null` desligam.
    #[test]
    fn the_event_handler_comes_as_json_or_as_plain_text() {
        use serde_json::json;
        assert_eq!(event_value(json!("\"btn_click\"")), json!("btn_click"));
        assert_eq!(event_value(json!(" \"btn_click\" ")), json!("btn_click"));
        assert_eq!(event_value(json!("btn_click")), json!("btn_click"));
        for off in [json!(""), json!("null"), json!("\"\""), json!("\"null\""), Value::Null] {
            assert_eq!(event_value(off.clone()), Value::Null, "{off}");
        }
        // O que não é texto segue para o set_prop, que recusa com a mensagem dele.
        assert_eq!(event_value(json!(3)), json!(3));
    }
}
