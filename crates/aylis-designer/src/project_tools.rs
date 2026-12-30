//! As ferramentas do MCP que mexem no projeto (o `.aylisproj`, os forms como arquivos, o tema, as
//! traduções) sem janela: a IDE e o `aylis-tool mcp` usam estas mesmas. Leem e gravam no disco; quem
//! guarda algo aberto na memória salva antes de chamar.

use std::path::{Path, PathBuf};

use aylis_project::{Project, codegen};
use serde_json::{Value, json};

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Os forms do projeto, como o `project_info` mostra.
pub fn forms(project: &Project) -> Vec<Value> {
    project
        .forms
        .iter()
        .map(|f| {
            json!({
                "name": f.name, "file": f.file, "main": f.name == project.main_form, "auto_create": f.auto_create,
                "data_module": project.is_data_module(&f.name), "variants": project.variants_of(&f.name), "uses": project.uses_of(&f.name),
            })
        })
        .collect()
}

/// `sources`: os fontes do projeto, relativos à pasta do código.
pub fn sources(project: &Project) -> Value {
    let dir = project.code_dir();
    let list: Vec<String> = aylis_project::symbols::sources(project).iter().map(|f| f.strip_prefix(&dir).unwrap_or(f).to_string_lossy().replace('\\', "/")).collect();
    json!({ "dir": dir.display().to_string(), "files": list })
}

/// `usages`: onde um componente (`form` e `component`) ou um `handler` é usado. `open`: o texto dos
/// forms alterados na memória, que vale no lugar do disco.
pub fn usages(project: &Project, args: &Value, open: &std::collections::HashMap<PathBuf, String>) -> Result<Value, String> {
    let target = match (arg(args, "handler"), arg(args, "form"), arg(args, "component")) {
        (h, _, _) if !h.is_empty() => crate::usages::Target::Handler { name: h.to_string() },
        (_, form, component) if !form.is_empty() && !component.is_empty() => {
            let entry = project.form(form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
            let file = project.file(&entry.file);
            let text = open.get(&file).cloned().or_else(|| std::fs::read_to_string(&file).ok());
            let layout: Value = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            crate::usages::target_of(&layout, form, component)
        }
        _ => return Err("informe `form` e `component`, ou `handler`".into()),
    };
    let results = crate::usages::find(project, &target, open)?;
    let dir = project.dir();
    let code: Vec<Value> = results.text.iter().map(|h| json!({ "file": h.file.strip_prefix(&dir).unwrap_or(&h.file).to_string_lossy().replace('\\', "/"), "line": h.line + 1, "text": h.text.trim() })).collect();
    let forms: Vec<Value> = results.forms.iter().map(|h| json!({ "form": h.form, "component": h.component, "property": h.property, "value": h.value })).collect();
    Ok(json!({ "target": target.label(), "code": code, "forms": forms }))
}

/// `project_settings`: a configuração do `.aylisproj` (sem as opções da IDE, que ela acrescenta).
pub fn settings(project: &Project) -> Result<Value, String> {
    let mut v = serde_json::to_value(project).map_err(|e| e.to_string())?;
    v["path"] = Value::from(project.path.display().to_string());
    // A lista dos ícones montados em execução aparece vazia também (o `.aylisproj` não grava
    // a vazia): o agente vê a chave que o `set_project_setting` muda.
    if v.get("icons").is_none() {
        v["icons"] = json!([]);
    }
    Ok(v)
}

/// `set_project_setting`: o projeto com a chave `key` (com pontos para as de dentro) mudada, já salvo.
pub fn with_setting(project: &Project, key: &str, value: &Value) -> Result<Project, String> {
    if key.is_empty() {
        return Err("falta `key`".into());
    }
    let with = |value: Value| -> Result<Project, String> {
        let mut v = serde_json::to_value(project).map_err(|e| e.to_string())?;
        let mut slot = &mut v;
        for part in key.split('.') {
            if !slot.is_object() {
                *slot = json!({});
            }
            slot = &mut slot[part];
        }
        *slot = value;
        serde_json::from_value(v).map_err(|e| format!("valor inválido para {key}: {e}"))
    };
    // O valor como veio; um texto que é JSON (`"\"Meu App\""`, `"[1,2]"`), também lido como
    // JSON: o agente manda das duas formas (conferência de 08/11).
    let parsed = value.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
    let mut updated = match parsed {
        Some(parsed) if value.as_str().is_some_and(|t| t.trim_start().starts_with(['"', '[', '{'])) => with(parsed).or_else(|_| with(value.clone()))?,
        Some(parsed) => with(value.clone()).or_else(|_| with(parsed))?,
        None => with(value.clone())?,
    };
    updated.path = project.path.clone();
    updated.save()?;
    Ok(updated)
}

/// O arquivo de um form novo na subpasta `folder` de `forms/` (`cadastros`, `painel/inicio`;
/// vazio: a raiz de `forms/`), com o nome do arquivo saído do nome do form, como o
/// `Project::add_form`. A pasta é relativa, sem `..` (pode vir com `forms/` na frente).
pub fn form_file_in(folder: &str, name: &str) -> Result<String, String> {
    let folder = folder.trim().replace('\\', "/");
    let folder = folder.trim_end_matches('/');
    let folder = folder.strip_prefix("forms/").or_else(|| (folder == "forms").then_some("")).unwrap_or(folder);
    let stem = aylis_project::file_stem_for(name);
    if folder.is_empty() {
        return Ok(format!("forms/{stem}.json"));
    }
    let path = Path::new(folder);
    let bad = path.is_absolute() || folder.contains(':') || path.components().any(|c| !matches!(c, std::path::Component::Normal(_)));
    if bad || folder.split('/').any(|p| p.trim().is_empty() || p.ends_with('.')) {
        return Err(format!("'{folder}': a pasta é uma subpasta de forms/, sem caminho absoluto nem .. (ex.: cadastros)"));
    }
    Ok(format!("forms/{folder}/{stem}.json"))
}

/// Põe no projeto um form (ou, com `data_module`, um DataModule), na subpasta `folder` de `forms/`
/// ([`form_file_in`]), e salva. Devolve o arquivo (relativo ao projeto).
pub fn create_form(project: &mut Project, name: &str, data_module: bool, folder: &str) -> Result<String, String> {
    if !aylis_project::is_identifier(name) {
        return Err("use letras, números e _ (começando com letra)".into());
    }
    let file = form_file_in(folder, name)?;
    if project.form(name).is_some() {
        return Err(format!("o projeto já tem um form '{name}'"));
    }
    if project.file(&file).exists() {
        return Err(format!("{file} já existe"));
    }
    if data_module { project.add_data_module(name) } else { project.add_form(name, name) }.and_then(|_| project.save())?;
    let created = project.form(name).map(|f| f.file.clone()).unwrap_or_default();
    if created != file {
        // Na pasta pedida (o `add_form` cria na raiz). Não deu: o form não fica pela metade.
        if let Err(e) = move_form(project, name, &file) {
            let _ = std::fs::remove_file(project.file(&created));
            let _ = project.remove_form(name).and_then(|_| project.save());
            return Err(e);
        }
    }
    Ok(file)
}

/// Move ou renomeia o arquivo de um form ([`Project::move_form`]) e gera o código de novo (o módulo
/// pode mudar). Devolve o caminho novo.
pub fn move_form(project: &mut Project, name: &str, new_file: &str) -> Result<PathBuf, String> {
    project.move_form(name, new_file)?;
    codegen::generate(project)?;
    Ok(project.file(&project.form(name).map(|f| f.file.clone()).unwrap_or_default()))
}

/// O form principal (o que abre primeiro), que é sempre criado no início.
pub fn set_main_form(project: &mut Project, form: &str) -> Result<(), String> {
    let entry = project.forms.iter_mut().find(|f| f.name == form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
    entry.auto_create = true;
    project.main_form = form.to_string();
    Ok(project.save()?)
}

/// O caminho de um fonte novo dentro da pasta do código (`src/nucleo.rs`): relativo, sem `..`,
/// fora do `generated/`, e que ainda não existe.
pub fn new_source_path(project: &Project, relative: &str) -> Result<PathBuf, String> {
    let relative = relative.trim().replace('\\', "/");
    let path = Path::new(&relative);
    if relative.is_empty() || path.is_absolute() || path.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return Err("use um caminho dentro da pasta do código, sem .. (ex.: src/nucleo.rs)".into());
    }
    if relative.split('/').next() == Some("generated") {
        return Err("generated/ é do gerador (somente leitura)".into());
    }
    let full = project.code_dir().join(path);
    if full.exists() {
        return Err(format!("{relative} já existe"));
    }
    Ok(full)
}

/// Cria um fonte novo na pasta do código, com `text` (relatório do RTSPlayer, 10/11: não havia
/// como criar um arquivo por assunto). O `mod` dele no `lib.rs` fica com o usuário: o código dele não
/// é mexido pela IDE.
pub fn new_source(project: &Project, relative: &str, text: &str) -> Result<PathBuf, String> {
    let full = new_source_path(project, relative)?;
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
    }
    std::fs::write(&full, text).map_err(|e| format!("não consegui gravar {}: {e}", full.display()))?;
    Ok(full)
}

/// O `generate_code` respondido: os arquivos e, havendo, o que a conferência do projeto achou (a
/// mesma do `check` e do Executar: o erro de uma rota, por exemplo, aparecia só ao executar) e as
/// classes com nome errado.
pub fn generated(project: &Project, files: &[PathBuf], web: bool) -> Value {
    let files: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
    let suspicious = aylis_project::bindings::suspicious_classes(project);
    let issues = issues(project, web);
    if suspicious.is_empty() && issues.is_empty() {
        return json!(files);
    }
    let errors = issues.iter().filter(|i| i["level"] == "error").count();
    let mut out = json!({"files": files, "errors": errors, "issues": issues});
    if !suspicious.is_empty() {
        out["warnings"] = json!(suspicious);
    }
    out
}

/// `check`: a verificação do Executar e do Publicar (`aylis_project::check`, o `aylis-tool
/// check`): handlers, referências, assets, fontes, campos e o que muda de uma plataforma para
/// outra.
pub fn check(project: &Project, web: bool) -> Value {
    let list = issues(project, web);
    let errors = list.iter().filter(|i| i["level"] == "error").count();
    json!({ "project": project.name, "errors": errors, "warnings": list.len() - errors, "issues": list })
}

fn issues(project: &Project, web: bool) -> Vec<Value> {
    let mut ui = crate::document::new_document_ui(false);
    ui.set_design_mode(false);
    aylis_project::check::project(project, Some(&mut ui), web)
        .iter()
        .map(|i| json!({ "level": if i.error { "error" } else { "warning" }, "form": i.form, "component": i.component, "message": i.message }))
        .collect()
}

/// As seções de um tema que o `set_theme` muda (as do arquivo de tema, `aylis_json::theme`).
const THEME_SECTIONS: [&str; 8] = ["colors", "fonts", "radius", "spacing", "durations", "shadows", "styles", "components"];

/// O nome do tema da biblioteca que o `theme` do projeto escolhe ("" e "light" são o Aylis Light).
fn builtin_theme_name(theme: &str) -> String {
    match theme {
        "" | "light" => aylis_core::Theme::light().name,
        "dark" => aylis_core::Theme::dark().name,
        name => aylis_core::themes::builtin(name).map_or_else(|| name.to_string(), |t| t.name.clone()),
    }
}

/// `get_theme`: o tema do projeto como fica (o da biblioteca e o que o arquivo do projeto muda).
/// Sem `section`, tudo menos os estilos por extenso (só os nomes deles, que são muitos).
pub fn get_theme(project: &Project, args: &Value) -> Result<Value, String> {
    let theme = aylis_project::resolve_theme(project, &aylis_project::Files::Dir(project.dir()))?;
    let mut value = aylis_json::theme_to_value(&theme);
    let file = project.theme.ends_with(".json").then(|| project.theme.clone());
    let own: Option<Value> = file.as_ref().and_then(|f| std::fs::read_to_string(project.file(f)).ok()).and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok());
    let (section, key) = (arg(args, "section"), arg(args, "key"));
    let pick = |v: &Value| -> Option<Value> {
        let part = v.get(section)?;
        if key.is_empty() { Some(part.clone()) } else { part.get(key).cloned() }
    };
    let (body, own) = if section.is_empty() {
        if let Some(styles) = value.get_mut("styles") {
            let names: Vec<String> = styles.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
            *styles = json!(names);
        }
        (value, own)
    } else {
        if !THEME_SECTIONS.contains(&section) {
            return Err(format!("seção desconhecida: {section} (use {})", THEME_SECTIONS.join(", ")));
        }
        let body = pick(&value).ok_or_else(|| format!("o tema não tem {section}{}", if key.is_empty() { String::new() } else { format!(".{key}") }))?;
        (body, own.as_ref().and_then(pick))
    };
    Ok(json!({
        "theme": if project.theme.is_empty() { builtin_theme_name("") } else { project.theme.clone() },
        "file": file,
        // A herança do arquivo (`"base"`), do mais próximo à biblioteca: ["marca", "Aylis Dark"].
        "inherits": file.as_deref().and_then(|f| aylis_project::theme_inheritance(&aylis_project::Files::Dir(project.dir()), f).ok())
            .map(|chain| chain.iter().map(|b| b.label().to_string()).collect::<Vec<_>>()),
        "value": body,
        "own": own,
        "project_colors": project.colors,
        "note": "`value` é o tema como fica; `own`, o que o arquivo do projeto muda. set_theme muda um token ou um estilo (o tema da biblioteca vira a base de um arquivo em themes/)."
    }))
}

/// Um nome de arquivo a partir do nome do projeto (letras, números, `_` e `-`).
fn file_stem(name: &str) -> String {
    let stem: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '_' }).collect();
    if stem.trim_matches('_').is_empty() { "tema".into() } else { stem }
}

/// Um tema gravado pelo [`set_theme`].
pub struct ThemeChange {
    /// O arquivo (relativo ao projeto) e se nasceu agora.
    pub file: String,
    pub created: bool,
    /// O tema do projeto como fica.
    pub theme: aylis_core::Theme,
}

/// `set_theme`: muda um token (`colors.primary`, `radius.md`...) ou um estilo
/// (`styles.Button.danger`) no arquivo de tema do projeto. Com um tema da biblioteca, o arquivo
/// nasce em `themes/` partindo dele (`"base"`), e o projeto passa a usá-lo. `value` nulo tira a
/// chave (volta a valer a da base). Confere o tema inteiro antes de gravar.
pub fn set_theme(project: &mut Project, args: &Value) -> Result<ThemeChange, String> {
    let (section, key) = (arg(args, "section"), arg(args, "key"));
    if !THEME_SECTIONS.contains(&section) {
        return Err(format!("`section` é uma de: {}", THEME_SECTIONS.join(", ")));
    }
    if key.trim().is_empty() {
        return Err("falta `key` (o token, como primary, ou a classe do estilo, como Button.danger)".into());
    }
    let value = args.get("value").cloned().unwrap_or(Value::Null);
    // O valor mandado como texto JSON (`"\"#1DB954\""`, `"{...}"`) vale o que ele diz: a
    // descrição pede "o valor JSON", e o cliente às vezes o manda já em texto (o relatório do
    // player de música, 21/11). Uma cor crua (`#1DB954`) não é JSON e fica como está.
    let value = match &value {
        Value::String(s) => serde_json::from_str::<Value>(s.trim()).ok().unwrap_or(value),
        _ => value,
    };
    let (file, mut doc, created) = if project.theme.ends_with(".json") {
        let text = std::fs::read_to_string(project.file(&project.theme)).map_err(|e| format!("{}: {e}", project.theme))?;
        let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", project.theme))?;
        (project.theme.clone(), doc, false)
    } else {
        let stem = file_stem(&project.name);
        let file = std::iter::once(format!("themes/{stem}.json")).chain((2..).map(|n| format!("themes/{stem}{n}.json"))).find(|f| !project.file(f).exists()).unwrap_or_default();
        (file, json!({ "name": project.name, "base": builtin_theme_name(&project.theme) }), true)
    };
    let root = doc.as_object_mut().ok_or("o arquivo de tema não é um objeto JSON")?;
    let part = root.entry(section).or_insert_with(|| json!({}));
    let part = part.as_object_mut().ok_or_else(|| format!("`{section}` do arquivo de tema não é um objeto"))?;
    if value.is_null() {
        part.remove(key);
    } else {
        part.insert(key.to_string(), value);
    }
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())? + "\n";
    // Com o projeto: o `base` pode ser outro tema de `themes/`.
    aylis_project::load_project_theme(&aylis_project::Files::Dir(project.dir()), &file, &text)
        .map_err(|e| format!("o tema não carrega com essa mudança (nada foi gravado): {e}"))?;
    let path = project.file(&file);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
    if project.theme != file {
        project.theme = file.clone();
        project.save()?;
    }
    let theme = aylis_project::resolve_theme(project, &aylis_project::Files::Dir(project.dir()))?;
    Ok(ThemeChange { file, created, theme })
}

/// O código de um idioma (`en-US`, `es`, `pt_BR`): vira o nome do arquivo em `locales/`.
fn language_arg(args: &Value) -> Result<String, String> {
    let language = arg(args, "language").trim();
    if language.is_empty() || language.len() > 20 || !language.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("`language` é o código do idioma (en-US, es, fr...)".into());
    }
    Ok(language.to_string())
}

/// `translations`: sem `language`, os idiomas do projeto com quanto falta em cada; com ele, os
/// textos (o original e a tradução; `missing_only`: só os sem tradução), como a aba Traduções.
pub fn translations(project: &Project, args: &Value) -> Result<Value, String> {
    if arg(args, "language").is_empty() {
        let languages: Vec<Value> = aylis_project::i18n::languages(project)
            .into_iter()
            .map(|l| match aylis_project::i18n::merge_locale(project, &l) {
                Ok(m) => json!({ "language": l, "texts": m.map.len(), "missing": m.missing, "to_review": m.to_review }),
                Err(e) => json!({ "language": l, "error": e }),
            })
            .collect();
        let app = if project.locale.is_empty() { "pt-BR" } else { project.locale.as_str() };
        return Ok(json!({ "app_language": app, "languages": languages, "note": "o texto escrito no designer (e o do tr(\"...\") no código) é a chave; set_translations grava as traduções de um idioma (um idioma novo nasce assim). Um tr_plural traz as formas do idioma ({\"one\": ..., \"other\": ...}); \"@frmX.comp.prop\" é a tradução só daquele componente; review: o original mudou depois de traduzido" }));
    }
    let language = language_arg(args)?;
    let merged = aylis_project::i18n::merge_locale(project, &language)?;
    let missing_only = args.get("missing_only").and_then(Value::as_bool).unwrap_or(false);
    let texts: serde_json::Map<String, Value> = merged.map.iter().filter(|(_, v)| !missing_only || !v.is_translated()).map(|(k, v)| (k.clone(), entry_json(v))).collect();
    Ok(json!({
        "language": language,
        "file": aylis_project::i18n::locale_file(&language),
        "exists": merged.path.exists(),
        "missing": merged.missing,
        "to_review": merged.to_review,
        "texts": texts,
    }))
}

/// Uma tradução para o MCP: o texto, ou o objeto com as formas de plural, a nota e a revisão.
fn entry_json(entry: &aylis_project::i18n::LocaleEntry) -> Value {
    if !entry.is_plural() && entry.note.is_empty() && entry.review.is_empty() {
        return Value::String(entry.text.clone());
    }
    let mut obj = serde_json::Map::new();
    if !entry.is_plural() {
        obj.insert("text".into(), Value::String(entry.text.clone()));
    }
    for (category, text) in &entry.plural {
        obj.insert(category.clone(), Value::String(text.clone()));
    }
    if !entry.note.is_empty() {
        obj.insert("note".into(), Value::String(entry.note.clone()));
    }
    if !entry.review.is_empty() {
        obj.insert("review".into(), Value::String(entry.review.clone()));
    }
    Value::Object(obj)
}

/// `set_translations`: grava `texts` (`{"original": "tradução"}`) no idioma, com os textos novos
/// do projeto juntados, como o OK da aba Traduções. Tradução vazia: sem tradução (mostra o
/// original). Um plural vai como objeto (`{"one": "...", "other": "..."}`), e `note` também;
/// gravar uma tradução tira a marca de revisão dela.
pub fn set_translations(project: &Project, args: &Value) -> Result<Value, String> {
    let language = language_arg(args)?;
    let texts = args.get("texts").and_then(Value::as_object).ok_or("falta `texts`: { \"texto original\": \"tradução\", ... }")?;
    let mut merged = aylis_project::i18n::merge_locale(project, &language)?;
    let mut unknown = Vec::new();
    for (source, translated) in texts {
        // `@frmX.comp.prop` não está nos forms como texto: é a tradução só de um componente.
        if !merged.map.contains_key(source) && !source.starts_with('@') {
            unknown.push(source.clone());
        }
        let entry = merged.map.entry(source.clone()).or_default();
        match translated {
            Value::String(t) if entry.is_plural() => {
                entry.plural.insert("other".into(), t.clone());
            }
            Value::String(t) => entry.text = t.clone(),
            Value::Object(obj) => {
                for (key, value) in obj {
                    let value = value.as_str().ok_or_else(|| format!("'{source}': '{key}' tem de ser texto"))?.to_string();
                    match key.as_str() {
                        "text" => entry.text = value,
                        "note" => entry.note = value,
                        "review" => entry.review = value,
                        category if aylis_core::i18n::PluralCategory::from_name(category).is_some() => {
                            entry.plural.insert(category.to_string(), value);
                        }
                        other => return Err(format!("'{source}': '{other}' não é text, note, review nem uma forma de plural (zero, one, two, few, many, other)")),
                    }
                }
            }
            _ => return Err(format!("a tradução de '{source}' tem de ser texto ou objeto")),
        }
        // Gravada de novo: revisada (a não ser que o próprio pedido mande a marca).
        if !translated.get("review").is_some_and(Value::is_string) {
            entry.review.clear();
        }
    }
    aylis_project::i18n::save_locale(project, &language, &merged.map)?;
    let missing = merged.map.values().filter(|v| !v.is_translated()).count();
    let mut out = json!({ "file": aylis_project::i18n::locale_file(&language), "set": texts.len(), "missing": missing });
    if !unknown.is_empty() {
        out["not_in_project"] = json!(unknown);
        out["note"] = json!("esses textos não aparecem nos forms nem num tr(\"...\") do código (gravados assim mesmo): confira se o original está igual");
    }
    Ok(out)
}

/// A imagem do `set_app_icon`: relativa ao projeto, ou um caminho completo (copiada para o projeto).
pub fn icon_file(project: &Project, image: &str) -> Result<std::path::PathBuf, String> {
    let image = image.trim().replace('\\', "/");
    if image.is_empty() {
        return Err("falta `image` (o PNG de 256 px ou mais, ou um SVG)".into());
    }
    let given = std::path::PathBuf::from(&image);
    if given.is_absolute() {
        Ok(given)
    } else {
        if given.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir)) {
            return Err("use um caminho dentro do projeto (sem ..) ou um caminho completo".into());
        }
        Ok(project.file(&image))
    }
}
