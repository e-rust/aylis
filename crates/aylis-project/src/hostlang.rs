//! O código dos projetos em TypeScript, C#, Java, Go, C++ e Free Pascal: o backend roda
//! pelo `aylis-host` (como o Python), com o cliente do protocolo de `clients/` copiado para
//! o projeto.
//!
//! Para cada form, um arquivo de eventos com o bloco de registro (refeito pela IDE a cada
//! "Gerar código") e as funções dos handlers (do usuário: a IDE só acrescenta as novas).
//! Mais o arquivo que registra todos os forms, o ponto de entrada e o arquivo de projeto da
//! linguagem (`.csproj`, `go.mod`).
//!
//! A subpasta do form se repete no código (`forms/painel/x.json`): no TypeScript, no C++ e no
//! Pascal ela é caminho (`src/forms/painel/x.ts`, `x.cpp`, a unit `painel_x.pas`); no C# vira o
//! namespace (`App.Forms.Painel`, em `src/Forms/Painel/`) e no Java o pacote (`forms.painel`).
//! O Go fica com o nome único na pasta de sempre (`src/forms/painel_x.go`): no Go cada pasta é
//! um pacote separado, e os forms de um projeto precisam estar no mesmo.

use std::path::{Path, PathBuf};

use crate::Language;
use crate::codegen::{read, write};

const BEGIN: &str = "aylis-ide:register-begin";
const END: &str = "aylis-ide:register-end";
const DECL_BEGIN: &str = "aylis-ide:declarations-begin";
const DECL_END: &str = "aylis-ide:declarations-end";

/// `frmClientes` → `FrmClientes` (nome de classe/tipo).
pub(crate) fn class_name(form: &str) -> String {
    let mut c = form.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).filter(|c| c.is_alphanumeric() || *c == '_').collect(),
        None => "Form".into(),
    }
}

/// Troca o trecho entre os marcadores `begin`/`end` (das linhas deles inteiras).
fn replace_named(text: &str, begin: &str, end: &str, block: &str) -> String {
    match (text.find(begin), text.find(end)) {
        (Some(b), Some(e)) if b < e => {
            let start = text[..b].rfind('\n').map_or(0, |i| i + 1);
            let stop = text[e..].find('\n').map_or(text.len(), |i| e + i + 1);
            format!("{}{}{}", &text[..start], block, &text[stop..])
        }
        _ => text.to_string(),
    }
}

/// Põe `insert` antes da última linha que começa com `marker` (o fim da classe, `end.`).
fn insert_before_last(text: &str, marker: &str, insert: &str) -> String {
    match text.rfind(&format!("\n{marker}")) {
        Some(i) => format!("{}{}{}", &text[..i + 1], insert.trim_start_matches('\n'), &text[i + 1..]),
        None => format!("{text}{insert}"),
    }
}

/// Onde fica o fonte de um form: o nome único do módulo (`painel_x`, o mesmo do acesso tipado),
/// o caminho dentro de `src/forms` sem a extensão (`painel/x`) e as subpastas (`["painel"]`).
struct Place {
    module: String,
    path: String,
    folders: Vec<String>,
}

impl Place {
    /// O lugar do form de arquivo `file` (`forms/painel/x.json`).
    fn of(file: &str) -> Self {
        Place { module: crate::codegen::module_name(file), path: crate::codegen::module_path(file), folders: crate::codegen::code_folders(file) }
    }

    /// Um form da raiz de `forms/` (quem só precisa dos nomes: o marcador de um handler).
    fn root(module: &str) -> Self {
        Place { module: module.to_string(), path: module.to_string(), folders: Vec::new() }
    }

    /// `../` uma vez por subpasta: de onde o fonte está até `src/forms`.
    fn up(&self) -> String {
        "../".repeat(self.folders.len())
    }

    /// As subpastas como caminho, com a barra no fim (`painel/`; vazio na raiz).
    fn dir(&self) -> String {
        self.folders.iter().map(|f| format!("{f}/")).collect()
    }

    /// As subpastas como as pastas e o namespace do C# (`Painel`).
    fn csharp_folders(&self) -> Vec<String> {
        self.folders.iter().map(|f| identifier(&f.split('_').filter(|p| !p.is_empty()).map(|p| p[..1].to_uppercase() + &p[1..]).collect::<String>())).collect()
    }

    /// As subpastas como o pacote do Java (`painel`).
    fn java_folders(&self) -> Vec<String> {
        self.folders.iter().map(|f| identifier(f)).collect()
    }

    /// O namespace do C# (`App.Forms.Painel`).
    fn csharp_namespace(&self) -> String {
        std::iter::once("App.Forms".to_string()).chain(self.csharp_folders()).collect::<Vec<_>>().join(".")
    }

    /// O pacote do Java (`forms.painel`).
    fn java_package(&self) -> String {
        std::iter::once("forms".to_string()).chain(self.java_folders()).collect::<Vec<_>>().join(".")
    }
}

/// Uma parte de namespace ou de pacote: não começa com algarismo (`2024` → `_2024`).
fn identifier(part: &str) -> String {
    if part.starts_with(|c: char| c.is_ascii_digit()) || part.is_empty() { format!("_{part}") } else { part.to_string() }
}

/// Um caminho relativo (`../aylis.ts`, `./components.ts`) escrito num fonte na subpasta `from`
/// de `src/forms`, refeito para um fonte na subpasta `to`: aponta para o mesmo arquivo.
/// `dot`: o resultado que fica na mesma pasta começa com `./` (o TypeScript exige; o
/// `#include` não).
fn rebase_path(spec: &str, from: &[String], to: &[String], dot: bool) -> String {
    // O alvo a partir de `src/forms` (os `..` do começo sobem acima dela).
    let mut target: Vec<&str> = from.iter().map(String::as_str).collect();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." if target.last().is_some_and(|t| *t != "..") => {
                target.pop();
            }
            other => target.push(other),
        }
    }
    let common = to.iter().zip(&target).take_while(|(a, b)| a.as_str() == **b).count();
    let up = "../".repeat(to.len() - common);
    let rest = target[common..].join("/");
    if up.is_empty() && dot && !rest.starts_with("../") { format!("./{rest}") } else { format!("{up}{rest}") }
}

/// Os `import` relativos do TypeScript (`from "./x.ts"`, `import("../aylis.ts")`) de um fonte
/// na subpasta `from` de `src/forms`, refeitos para um na subpasta `to`.
fn rebase_imports(text: &str, from: &[String], to: &[String]) -> String {
    if from == to {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find(['"', '\'', '`']) {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        let quote = &after[..1];
        let tail = &after[1..];
        let head = out.trim_end();
        let import = head.ends_with("from") || head.ends_with("import") || head.ends_with("import(") || head.ends_with("require(");
        out.push_str(quote);
        rest = tail;
        if import
            && (tail.starts_with("./") || tail.starts_with("../"))
            && let Some(end) = tail.find(quote)
        {
            out.push_str(&rebase_path(&tail[..end], from, to, true));
            out.push_str(quote);
            rest = &tail[end + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Os `#include "..."` de um fonte em C++ na subpasta `from` de `src/forms`, refeitos para um
/// na subpasta `to` (os `<...>` e os absolutos ficam).
fn rebase_includes(text: &str, from: &[String], to: &[String]) -> String {
    if from == to {
        return text.to_string();
    }
    text.split_inclusive('\n')
        .map(|line| {
            let t = line.trim_start();
            let Some(after) = t.strip_prefix("#include") else { return line.to_string() };
            let Some(spec) = after.trim_start().strip_prefix('"') else { return line.to_string() };
            let Some(end) = spec.find('"') else { return line.to_string() };
            let path = &spec[..end];
            if path.starts_with('/') || path.get(1..2) == Some(":") {
                return line.to_string();
            }
            let indent = &line[..line.len() - t.len()];
            format!("{indent}#include \"{}\"{}", rebase_path(path, from, to, false), &spec[end + 1..])
        })
        .collect()
}

/// Troca o nome `old` por `new` onde ele aparece inteiro (sem letra, algarismo ou `_` dos lados).
fn replace_word(text: &str, old: &str, new: &str) -> String {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(old) {
        let before = if i > 0 { rest[..i].chars().last() } else { out.chars().last() };
        let after = rest[i + old.len()..].chars().next();
        out.push_str(&rest[..i]);
        if before.is_some_and(ident) || after.is_some_and(ident) {
            out.push_str(old);
        } else {
            out.push_str(new);
        }
        rest = &rest[i + old.len()..];
    }
    out.push_str(rest);
    out
}

/// O fonte de um form que mudou de lugar (`from` → `to`), com o que depende do lugar refeito: os
/// caminhos relativos do TypeScript e do C++, o namespace do C# e o pacote do Java (que passa a
/// importar o de `forms`, onde estão o acesso tipado e o que o usuário escreveu ao lado), e o
/// nome do módulo onde o fonte o escreve (o `namespace frm_x` do C++, o `unit x;` do Pascal). O
/// resto do texto, o código do usuário, fica como está.
fn moved(lang: Language, text: &str, from: &Place, to: &Place) -> String {
    let (old, new) = (&from.module, &to.module);
    let renamed = !old.is_empty() && old != new;
    match lang {
        Language::TypeScript => rebase_imports(text, &from.folders, &to.folders),
        Language::Cpp => {
            let text = rebase_includes(text, &from.folders, &to.folders);
            if renamed { replace_word(&text, &format!("frm_{old}"), &format!("frm_{new}")) } else { text }
        }
        Language::Pascal if renamed => text
            .split_inclusive('\n')
            .map(|line| match line.trim_start().strip_prefix("unit ").map(str::trim_start) {
                Some(rest) if rest.len() > old.len() && rest[..old.len()].eq_ignore_ascii_case(old) && rest[old.len()..].trim_start().starts_with(';') => {
                    format!("unit {new}{}", &rest[old.len()..])
                }
                _ => line.to_string(),
            })
            .collect(),
        Language::CSharp => {
            let namespace = to.csharp_namespace();
            text.split_inclusive('\n')
                .map(|line| {
                    let t = line.trim_start();
                    let Some(rest) = t.strip_prefix("namespace App.Forms") else { return line.to_string() };
                    // `App.Forms`, `App.Forms.Painel`: até o `;`, o `{` ou o fim da linha.
                    let end = rest.find([';', '{', ' ', '\r', '\n']).unwrap_or(rest.len());
                    if rest[..end].chars().any(|c| !(c.is_alphanumeric() || c == '_' || c == '.')) || (end > 0 && !rest.starts_with('.')) {
                        return line.to_string();
                    }
                    let indent = &line[..line.len() - t.len()];
                    format!("{indent}namespace {namespace}{}", &rest[end..])
                })
                .collect()
        }
        Language::Java => {
            let package = to.java_package();
            let Some(start) = text.find("package forms") else { return text.to_string() };
            let Some(end) = text[start..].find(';').map(|i| start + i) else { return text.to_string() };
            let current = text[start + "package ".len()..end].trim();
            if current != "forms" && !current.strip_prefix("forms.").is_some_and(|p| p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')) {
                return text.to_string();
            }
            // Numa subpasta, o pacote de cima (o acesso tipado e o resto do código) é importado.
            let import = if to.folders.is_empty() || text.contains("import forms.*;") { String::new() } else { "\n\nimport forms.*;".to_string() };
            format!("{}package {package};{import}{}", &text[..start], &text[end + 1..])
        }
        _ => text.to_string(),
    }
}

/// O fonte de um form que o [`crate::Project::move_form`] levou de `old_file` para `new_file`
/// (os arquivos do form, `forms/painel/x.json`), com o que depende do lugar refeito.
pub(crate) fn moved_source(lang: Language, text: &str, old_file: &str, new_file: &str) -> String {
    moved(lang, text, &Place::of(old_file), &Place::of(new_file))
}

/// O fonte de um form de antes (no lugar de sempre, com o nome único) levado para a subpasta.
fn relocated(lang: Language, text: &str, place: &Place) -> String {
    moved(lang, text, &Place::root(&place.module), place)
}

/// Onde o fonte de um form ficava antes de a subpasta se repetir no código (relativo à pasta
/// da linguagem): no lugar de sempre, com o nome único.
fn flat_file(lang: Language, place: &Place, form: &str) -> Option<String> {
    let class = class_name(form);
    let module = &place.module;
    Some(match lang {
        Language::TypeScript => format!("src/forms/{module}.ts"),
        Language::CSharp => format!("src/Forms/{class}.cs"),
        Language::Java => format!("src/forms/{class}.java"),
        Language::Cpp => format!("src/forms/{module}.cpp"),
        Language::Pascal => format!("src/forms/{module}.pas"),
        _ => return None,
    })
}

/// Leva o fonte de um form numa subpasta do lugar de antes para o de agora, uma vez (se o de
/// agora ainda não existe), sem perder nada do que o usuário escreveu. Devolve o caminho novo.
fn relocate(dir: &Path, lang: Language, place: &Place, form: &str, file: &str) -> Result<Option<PathBuf>, String> {
    if place.folders.is_empty() {
        return Ok(None);
    }
    let Some(old) = flat_file(lang, place, form).map(|f| dir.join(f)) else { return Ok(None) };
    let new = dir.join(file);
    if old == new || new.exists() || !old.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    write(&new, &relocated(lang, &text, place))?;
    std::fs::remove_file(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    Ok(Some(new))
}

/// Como cada linguagem escreve o arquivo de eventos de um form.
struct FormCode {
    /// O arquivo (relativo à pasta do projeto).
    file: String,
    /// O arquivo novo (com `{block}` e, onde houver, `{decl}`).
    new: String,
    /// O bloco de registro.
    block: String,
    /// As declarações (C++, Pascal), num bloco próprio.
    decl: Option<String>,
    /// A função de um handler, se ainda não existe (`(texto que acusa que existe, função)`).
    stubs: Vec<(String, String)>,
    /// Onde entram as funções novas: no fim do arquivo (vazio) ou antes da última linha
    /// que começa com isto.
    insert_before: &'static str,
}

/// O esqueleto tipado de um handler (o evento declara o que leva): quem disparou e o valor.
fn typed_stub(lang: Language, class: &str, h: &str, sig: &crate::bindings::HandlerSig) -> String {
    let params = crate::bindings::typed_params(lang, sig);
    let value = sig.arg != crate::bindings::EventKind::None;
    match lang {
        Language::TypeScript => format!("\nexport function {h}({params}) {{\n    void aylis, sender{};\n}}\n", if value { ", value" } else { "" }),
        Language::CSharp => format!("\n    public static void {h}({params})\n    {{\n    }}\n"),
        Language::Java => format!("\n    public static void {h}({params}) {{\n    }}\n"),
        Language::Go => format!("\nfunc (f {class}) {h}({params}) {{\n}}\n"),
        Language::Cpp => format!("\nvoid {h}({params}) {{\n    (void)app;\n    (void)sender;\n{}}}\n", if value { "    (void)value;\n" } else { "" }),
        _ => String::new(),
    }
}

/// O esqueleto de cada handler: o tipado quando o evento declara o que leva, senão o de sempre.
fn stubs(lang: Language, form: &str, handlers: &[String], plain: impl Fn(&str) -> (String, String)) -> Vec<(String, String)> {
    let class = class_name(form);
    handlers
        .iter()
        .map(|h| match crate::codegen::handler_sig_for(lang, form, h) {
            Some(sig) => {
                let marker = match lang {
                    Language::TypeScript => format!("function {h}("),
                    Language::Go => format!(") {h}("),
                    _ => format!("void {h}("),
                };
                (marker, typed_stub(lang, &class, h, &sig))
            }
            None => plain(h),
        })
        .collect()
}

fn form_code(lang: Language, place: &Place, form: &str, handlers: &[String]) -> FormCode {
    let class = class_name(form);
    let module = place.module.as_str();
    let (up, path) = (place.up(), place.path.as_str());
    match lang {
        Language::TypeScript => FormCode {
            file: format!("src/forms/{path}.ts"),
            // O arquivo é do usuário: os handlers exportados (o registro fica no index.ts
            // gerado); dentro deles, {form} é a janela do evento.
            new: format!(
                "// Eventos do form {form}: o código é seu (o registro dos handlers fica no index.ts\n\
                 // gerado; a IDE só acrescenta os handlers novos). Dentro de um handler, {form} é a\n\
                 // janela do evento.\n\n\
                 import type {{ Aylis, AylisEvent }} from \"{up}../aylis.ts\";\n"
            ),
            block: String::new(),
            decl: None,
            // Os tipos dos handlers tipados citam `./components.ts` e `../aylis.ts`: a partir da subpasta.
            stubs: stubs(lang, form, handlers, |h| (format!("function {h}("), format!("\nexport function {h}(aylis: Aylis, ev: AylisEvent) {{\n    void aylis, ev;\n}}\n")))
                .into_iter()
                .map(|(marker, stub)| (marker, rebase_imports(&stub, &[], &place.folders)))
                .collect(),
            insert_before: "",
        },
        Language::CSharp => FormCode {
            file: format!("src/Forms/{}{class}.cs", place.csharp_folders().iter().map(|f| format!("{f}/")).collect::<String>()),
            // A unit é do usuário (o registro fica no AllForms.cs gerado); dentro de um
            // handler, {form} é a janela do evento.
            new: format!(
                "// Eventos do form {form}: o código é seu (o registro dos handlers fica no AllForms.cs\n\
                 // gerado; a IDE só acrescenta os handlers novos). Dentro de um handler, {form} é a\n\
                 // janela do evento.\n\n\
                 using AylisClient;\n\n\
                 namespace {namespace};\n\n\
                 public static class {class}\n{{\n}}\n",
                namespace = place.csharp_namespace()
            ),
            block: String::new(),
            decl: None,
            stubs: stubs(lang, form, handlers, |h| (format!("void {h}("), format!("\n    public static void {h}(Aylis aylis, AylisEvent ev)\n    {{\n    }}\n"))),
            insert_before: "}",
        },
        Language::Java => FormCode {
            file: format!("src/forms/{}{class}.java", place.java_folders().iter().map(|f| format!("{f}/")).collect::<String>()),
            // A unit é do usuário (o registro fica no Forms.java gerado); dentro de um handler,
            // {form} é a janela do evento.
            new: format!(
                "// Eventos do form {form}: o código é seu (o registro dos handlers fica no Forms.java\n\
                 // gerado; a IDE só acrescenta os handlers novos). Dentro de um handler, {form} é a\n\
                 // janela do evento.\n\n\
                 package {package};\n\n\
                 import dev.aylis.Aylis;\n{components}\n\
                 public final class {class} {{\n}}\n",
                package = place.java_package(),
                // Numa subpasta, o acesso tipado (`Components.Button`) vem do pacote de cima.
                components = if place.folders.is_empty() { "" } else { "import forms.Components;\n" }
            ),
            block: String::new(),
            decl: None,
            stubs: stubs(lang, form, handlers, |h| (format!("void {h}("), format!("\n    public static void {h}(Aylis aylis, Aylis.Event ev) {{\n    }}\n"))),
            insert_before: "}",
        },
        Language::Go => FormCode {
            file: format!("src/forms/{module}.go"),
            // A unit é do usuário (o registro fica no forms.go gerado); dentro de um handler,
            // {form} é a janela do evento.
            new: format!(
                "// Eventos do form {form}: o código é seu (o registro dos handlers fica no forms.go\n\
                 // gerado; a IDE só acrescenta os handlers novos). Dentro de um handler, {form} é a\n\
                 // janela do evento.\n\n\
                 package forms\n\n\
                 import \"aylis.dev/cliente/aylis\"\n\n\
                 var _ = aylis.Log\n\n\
                 // {class} reúne os handlers do form {form}.\n\
                 type {class} struct{{}}\n"
            ),
            block: String::new(),
            decl: None,
            stubs: stubs(lang, form, handlers, |h| (format!(") {h}("), format!("\nfunc (f {class}) {h}(app *aylis.Aylis, ev aylis.Event) {{\n}}\n"))),
            insert_before: "",
        },
        Language::Cpp => {
            let ns = format!("frm_{module}");
            FormCode {
                file: format!("src/forms/{path}.cpp"),
                new: format!(
                    "// Eventos do form {form}: o código é seu (as declarações e o registro dos handlers\n\
                     // ficam no forms.hpp gerado; a IDE só acrescenta os handlers novos). Dentro de um\n\
                     // handler, {form} é a janela do evento.\n\n\
                     #include \"{up}../aylis.hpp\"\n\
                     #include \"{up}forms.hpp\"\n\n\
                     namespace {ns} {{\n\n}}  // namespace {ns}\n"
                ),
                block: String::new(),
                decl: None,
                stubs: stubs(lang, form, handlers, |h| {
                    (format!("void {h}(aylis::Aylis& app, const aylis::Event& ev) {{"), format!("\nvoid {h}(aylis::Aylis& app, const aylis::Event& ev) {{\n    (void)app;\n    (void)ev;\n}}\n"))
                }),
                insert_before: "}  // namespace",
            }
        }
        // A unit do form é do usuário (sem bloco marcado): a classe dele herda a base gerada
        // (os componentes), os handlers são métodos published (a tela os acha pelo nome) e o
        // RegisterForm fica na initialization. A geração só acrescenta os handlers novos
        // (`update_pascal_unit`).
        // A unit tem o nome único (`painel_x`: o Free Pascal acha a unit pelo nome do arquivo),
        // na subpasta do form.
        Language::Pascal => FormCode {
            file: format!("src/forms/{}{module}.pas", place.dir()),
            new: format!(
                "{{ O form {form}: os handlers são métodos published (achados pelo nome usado no\n  \
                 layout) e o estado fica em campos private, um por janela aberta. Os componentes e a\n  \
                 classe base vêm da unit gerada (ayliscomponents); a IDE só acrescenta os handlers\n  \
                 novos. }}\n\
                 unit {module};\n\n{{$mode objfpc}}{{$H+}}\n\n\
                 interface\n\nuses\n  fpjson, aylis, ayliscomponents;\n\n\
                 type\n  T{class} = class(T{class}Base)\n  published\n  end;\n\n\
                 var\n  {form}: T{class};\n\n\
                 implementation\n\n\
                 initialization\n  RegisterForm(T{class}, '{form}', @{form});\nend.\n"
            ),
            decl: None,
            block: String::new(),
            stubs: handlers.iter().map(|h| (format!("T{class}.{h}("), format!("\nprocedure T{class}.{h}({});\nbegin\nend;\n", pascal_params(form, h)))).collect(),
            insert_before: "initialization",
        },
        Language::Rust | Language::Python => unreachable!("Rust e Python têm o próprio gerador"),
    }
}

/// O arquivo de eventos do form: novo, ou o de antes com os blocos refeitos e as funções
/// novas acrescentadas.
/// A unit de um form em Pascal: nova, a do modelo; existente, só ganha os handlers que o
/// form cita e ela não tem (a declaração na seção published da classe e o corpo antes da
/// initialization).
fn update_pascal_unit(existing: Option<String>, code: &FormCode, form: &str, handlers: &[String]) -> String {
    let class = class_name(form);
    let mut text = existing.unwrap_or_else(|| code.new.clone());
    for h in handlers {
        // O evento declara o que leva: o handler novo nasce tipado (quem disparou e o valor).
        let typed = crate::codegen::handler_sig_for(Language::Pascal, form, h).map(|sig| crate::bindings::typed_params(Language::Pascal, &sig));
        // Um evento que pergunta ligado a um handler com a assinatura comum (o form mudou, ou
        // um projeto de antes): a assinatura passa a ser a do evento, nos dois lugares.
        let params = pascal_params(form, h);
        let plain = "Sender: TAylisComponent; Event: TJSONObject";
        if params != plain {
            text = text.replace(&format!("procedure {h}({plain});"), &format!("procedure {h}({params});"));
            text = text.replace(&format!("procedure T{class}.{h}({plain});"), &format!("procedure T{class}.{h}({params});"));
        }
        if text.contains(&format!("T{class}.{h}(")) {
            continue;
        }
        let params = typed.as_deref().unwrap_or(params);
        // A declaração: no fim da primeira seção published da classe.
        let head = format!("T{class} = class(");
        if let Some(start) = text.find(&head) {
            let published = text[start..].find("\n  published\n").map(|i| start + i + "\n  published\n".len());
            let end = text[start..].find("\n  end;").map(|i| start + i + 1);
            let at = match (published, end) {
                // Depois dos métodos já declarados nela (até a próxima seção ou o fim).
                (Some(p), Some(e)) => {
                    let next = ["\n  private", "\n  protected", "\n  public", "\n  strict"].iter().filter_map(|s| text[p - 1..e].find(s).map(|i| p - 1 + i + 1)).min();
                    next.unwrap_or(e)
                }
                (None, Some(e)) => e,
                _ => text.len(),
            };
            text.insert_str(at, &format!("    procedure {h}({params});\n"));
        }
        let body = format!("\nprocedure T{class}.{h}({params});\nbegin\nend;\n");
        text = insert_before_last(&text, "initialization", &body);
    }
    text
}

fn update_form(existing: Option<String>, code: &FormCode) -> String {
    let mut text = match existing {
        Some(text) => {
            let mut t = replace_named(&text, BEGIN, END, &code.block);
            if let Some(decl) = &code.decl {
                t = replace_named(&t, DECL_BEGIN, DECL_END, decl);
            }
            t
        }
        None => code.new.replace("{block}", &code.block).replace("{decl}", code.decl.as_deref().unwrap_or("")),
    };
    for (exists, stub) in &code.stubs {
        if !text.contains(exists.as_str()) {
            text = if code.insert_before.is_empty() { format!("{text}{stub}") } else { insert_before_last(&text, code.insert_before, stub) };
        }
    }
    text
}

/// O handler vazio que a geração acrescenta (`stub`) e o texto que marca a definição dele
/// no arquivo (`marker`), como `function salvar_click(`.
pub(crate) fn stub(lang: Language, module: &str, form: &str, handler: &str) -> (String, String) {
    let code = form_code(lang, &Place::root(module), form, &[handler.to_string()]);
    let (marker, stub) = code.stubs.into_iter().next().unwrap_or_default();
    (marker, stub)
}

/// O arquivo de eventos de um form (para a IDE abrir), relativo à pasta da linguagem; `file` é o
/// do form (`forms/painel/x.json`).
pub fn form_file(lang: Language, file: &str, form: &str) -> String {
    form_code(lang, &Place::of(file), form, &[]).file
}

/// Gera o código de um projeto: os arquivos dos forms (`forms`: o arquivo do form, o form e os
/// handlers),
/// o registro de todos, o ponto de entrada, o cliente e o arquivo de projeto. A unit de um form
/// só é aberta se ele está em `changed` (`None`: todos) ou se ainda não existe: os handlers só
/// mudam quando o form muda.
pub fn generate(dir: &Path, project_name: &str, lang: Language, forms: &[(String, String, Vec<String>)], changed: Option<&[String]>, api: bool) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    let places: Vec<Place> = forms.iter().map(|(file, _, _)| Place::of(file)).collect();
    // Os fontes de antes (no lugar de sempre, com o nome único) vão uma vez para a subpasta do
    // form, antes de qualquer consulta à pasta.
    for ((_, form, _), place) in forms.iter().zip(&places) {
        let file = form_code(lang, place, form, &[]).file;
        if let Some(moved) = relocate(dir, lang, place, form, &file)? {
            written.push(moved);
        }
    }
    let mut put = |rel: &str, text: &str, always: bool| -> Result<(), String> {
        let path = dir.join(rel);
        if always || !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            write(&path, text)?;
            written.push(path);
        }
        Ok(())
    };
    // Se a unit existe: pela listagem da pasta (uma por pasta, não uma consulta por form).
    let mut files = crate::FormFiles::default();
    // Os handlers que o usuário já escreveu com a assinatura tipada: o registro chama esses com
    // quem disparou e o valor; os outros, com o evento inteiro.
    let mut typed: std::collections::HashSet<(String, String)> = Default::default();
    for ((_, form, handlers), place) in forms.iter().zip(&places) {
        let code = form_code(lang, place, form, handlers);
        let unit = dir.join(&code.file);
        let has_typed = handlers.iter().any(|h| crate::codegen::handler_sig_for(lang, form, h).is_some());
        if changed.is_some_and(|c| !c.iter().any(|n| n.eq_ignore_ascii_case(form))) && files.exists(&unit) {
            // A unit só é lida se algum handler pode ser tipado.
            if has_typed {
                let text = read(&unit).unwrap_or_default();
                typed.extend(handlers.iter().filter(|h| crate::bindings::is_typed_handler(lang, &text, h)).map(|h| (form.clone(), h.clone())));
            }
            continue;
        }
        let existing = read(&unit);
        let text = if lang == Language::Pascal { update_pascal_unit(existing.clone(), &code, form, handlers) } else { update_form(existing.clone(), &code) };
        if existing.as_deref() != Some(text.as_str()) {
            put(&code.file, &text, true)?;
        }
        if has_typed {
            typed.extend(handlers.iter().filter(|h| crate::bindings::is_typed_handler(lang, &text, h)).map(|h| (form.clone(), h.clone())));
        }
    }
    // O handler tipado que o usuário escreveu: a assinatura dele e a chamada do registro.
    let sig_of = |form: &str, h: &str| crate::codegen::handler_sig_for(lang, form, h).filter(|_| typed.contains(&(form.to_string(), h.to_string())));
    let classes: Vec<(String, String)> = forms.iter().zip(&places).map(|((_, f, _), p)| (p.module.clone(), class_name(f))).collect();
    // O form com o módulo (`painel_x`) no lugar do arquivo, como os registros abaixo usam.
    let forms: Vec<(String, String, Vec<String>)> = forms.iter().zip(&places).map(|((_, f, h), p)| (p.module.clone(), f.clone(), h.clone())).collect();
    let forms = &forms;
    let header = "Forms do projeto. Gerado pela IDE do Aylis a cada \"Gerar código\": não edite.";
    match lang {
        Language::TypeScript => {
            // O cliente vem do aylis (o `src/aylis.ts` só reexporta o da instalação).
            let from = import_specifier(&client_path(&dir.join("src"), "typescript/aylis.ts"));
            put("src/aylis.ts", &format!("// {BRIDGE_MARK} (a instalação, ou o repositório): este arquivo só aponta para ele.\n// {GENERATED}\n\nexport * from \"{from}\";\n"), true)?;
            // As classes dos forms se registram ao carregar o components.ts; aqui, os handlers.
            let mut t = format!("// {header}\n\nimport type {{ Aylis }} from \"../aylis.ts\";\nimport {{ AylisComponent, Color, Shadow, Easing }} from \"../aylis.ts\";\nimport * as components from \"./components.ts\";\nvoid AylisComponent, Color, Shadow, Easing, components;\n");
            if api {
                t.push_str("import { registerApi } from \"../api/index.ts\";\n");
            }
            for p in &places {
                t.push_str(&format!("import * as {} from \"./{}.ts\";\n", p.module, p.path));
            }
            t.push_str("\n/** Registra os handlers de todos os forms. */\nexport function registerForms(aylis: Aylis) {\n");
            for (m, form, handlers) in forms {
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => {
                            let call = crate::bindings::typed_call(lang, &format!("{m}.{h}"), form, "ev", &sig);
                            t.push_str(&format!("    aylis.on(\"{form}.{h}\", (ev) => {call});\n"));
                        }
                        None => t.push_str(&format!("    aylis.on(\"{form}.{h}\", (ev) => {m}.{h}(aylis, ev));\n")),
                    }
                }
            }
            if forms.iter().all(|(_, _, h)| h.is_empty()) {
                t.push_str("    void aylis;\n");
            }
            if api {
                t.push_str("    registerApi(aylis);\n");
            }
            t.push_str("}\n");
            put("src/forms/index.ts", &t, true)?;
            put(
                "src/main.ts",
                &format!(
                    "// {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar).\n// aylis-host --project ../{project_name}.aylisproj -- bun src/main.ts\n\n\
                     import {{ Aylis }} from \"./aylis.ts\";\nimport {{ registerForms }} from \"./forms/index.ts\";\n\n\
                     const aylis = new Aylis();\nregisterForms(aylis);\nawait aylis.run(); // abre o form principal do projeto\n"
                ),
                false,
            )?;
        }
        Language::CSharp => {
            // O cliente vem do aylis: o `App.csproj` compila o da instalação (a cópia antiga sai).
            remove_client_copy(dir, "src/Aylis.cs", "protocolo do aylis");
            // As classes dos forms e os handlers (as units do usuário só têm os métodos).
            let mut t = format!("// {header}\n\nusing AylisClient;\n\nnamespace App.Forms;\n\npublic static class AllForms\n{{\n    /// <summary>Registra as classes dos forms e os handlers de todos.</summary>\n    public static void Register(Aylis aylis)\n    {{\n        Components.RegisterClasses();\n");
            for ((_, form, handlers), place) in forms.iter().zip(&places) {
                // Numa subpasta, a classe está no namespace dela.
                let c = if place.folders.is_empty() { class_name(form) } else { format!("global::{}.{}", place.csharp_namespace(), class_name(form)) };
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => {
                            let call = crate::bindings::typed_call(lang, &format!("{c}.{h}"), form, "ev", &sig);
                            t.push_str(&format!("        aylis.On(\"{form}.{h}\", ev => {call});\n"));
                        }
                        None => t.push_str(&format!("        aylis.On(\"{form}.{h}\", ev => {c}.{h}(aylis, ev));\n")),
                    }
                }
            }
            if api {
                t.push_str("        App.Api.AllRoutes.Register(aylis);\n");
            }
            t.push_str("    }\n}\n");
            put("src/Forms/AllForms.cs", &t, true)?;
            put(
                "src/Program.cs",
                &format!("// {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar).\n\nusing App.Forms;\nusing AylisClient;\n\nvar aylis = new Aylis();\nAllForms.Register(aylis);\naylis.Run(); // abre o form principal do projeto\n"),
                false,
            )?;
            put(
                "App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n\n  <!-- O backend do projeto (C#), executado pelo aylis-host. Gerado pela IDE do Aylis. -->\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net8.0</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n    <AssemblyName>App</AssemblyName>\n    <InvariantGlobalization>true</InvariantGlobalization>\n  </PropertyGroup>\n\n  <ItemGroup>\n    <Compile Remove=\".aylis/**\" />\n  </ItemGroup>\n\n</Project>\n",
                false,
            )?;
            // O cliente da instalação no `App.csproj` (o de antes ganha a linha; o caminho é refeito).
            if let Ok(text) = std::fs::read_to_string(dir.join("App.csproj")) {
                let updated = csproj_with_client(&text, &client_path(dir, "csharp/Aylis.cs"));
                if updated != text {
                    put("App.csproj", &updated, true)?;
                }
            }
        }
        Language::Java => {
            // O cliente vem do aylis: a compilação junta o `dev.aylis` da instalação (as cópias
            // antigas saem).
            for rel in ["src/dev/aylis/Aylis.java", "src/dev/aylis/Session.java", "src/dev/aylis/User.java", "src/dev/aylis/Server.java"] {
                remove_client_copy(dir, rel, "package dev.aylis;");
            }
            let _ = std::fs::remove_dir(dir.join("src/dev/aylis"));
            let _ = std::fs::remove_dir(dir.join("src/dev"));
            // As classes dos forms e os handlers (as units do usuário só têm os métodos).
            let mut t = format!("// {header}\n\npackage forms;\n\nimport dev.aylis.Aylis;\n\npublic final class Forms {{\n    /** Registra as classes dos forms e os handlers de todos. */\n    public static void register(Aylis aylis) {{\n        Components.registerClasses();\n");
            for ((_, form, handlers), place) in forms.iter().zip(&places) {
                // Numa subpasta, a classe está no pacote dela.
                let c = if place.folders.is_empty() { class_name(form) } else { format!("{}.{}", place.java_package(), class_name(form)) };
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => {
                            let call = crate::bindings::typed_call(lang, &format!("{c}.{h}"), form, "ev", &sig);
                            t.push_str(&format!("        aylis.on(\"{form}.{h}\", ev -> {call});\n"));
                        }
                        None => t.push_str(&format!("        aylis.on(\"{form}.{h}\", ev -> {c}.{h}(aylis, ev));\n")),
                    }
                }
            }
            if api {
                t.push_str("        api.Routes.register(aylis);\n");
            }
            t.push_str("    }\n}\n");
            put("src/forms/Forms.java", &t, true)?;
            put(
                "src/Main.java",
                &format!("// {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar).\n\nimport dev.aylis.Aylis;\n\npublic class Main {{\n    public static void main(String[] args) {{\n        Aylis aylis = new Aylis();\n        forms.Forms.register(aylis);\n        aylis.run(null); // abre o form principal do projeto\n    }}\n}}\n"),
                false,
            )?;
        }
        Language::Go => {
            // O cliente vem do aylis: o `go.mod` aponta o módulo dele para a instalação (as cópias
            // antigas saem, e o código que importava a cópia passa a importar o módulo).
            remove_client_copy(dir, "src/aylis/aylis.go", "protocolo do aylis");
            remove_client_copy(dir, "src/aylis/sessions.go", "package aylis");
            let _ = std::fs::remove_dir(dir.join("src/aylis"));
            retarget_go_imports(dir);
            // Os handlers de todos os forms (os tipos dos forms se registram no init do
            // components.go).
            let mut t = format!("// {header}\n\npackage forms\n\nimport (\n{}\t\"aylis.dev/cliente/aylis\"\n)\n\n// Register registra os handlers de todos os forms.\nfunc Register(app *aylis.Aylis) {{\n", if api { "\t\"app/src/api\"\n" } else { "" });
            if api {
                t.push_str("\tapi.Register(app)\n");
            }
            for (_, form, handlers) in forms {
                let c = class_name(form);
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => {
                            let call = crate::bindings::typed_call(lang, &format!("{c}{{}}.{h}"), form, "ev", &sig);
                            t.push_str(&format!("\tapp.On(\"{form}.{h}\", func(ev aylis.Event) {{ {call} }})\n"));
                        }
                        None => t.push_str(&format!("\tapp.On(\"{form}.{h}\", func(ev aylis.Event) {{ {c}{{}}.{h}(app, ev) }})\n")),
                    }
                }
            }
            if forms.iter().all(|(_, _, h)| h.is_empty()) {
                t.push_str("\t_ = app\n");
            }
            t.push_str("}\n");
            put("src/forms/forms.go", &t, true)?;
            put(
                "main.go",
                &format!("// {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar).\npackage main\n\nimport (\n\t\"app/src/forms\"\n\t\"aylis.dev/cliente/aylis\"\n)\n\nfunc main() {{\n\tapp := aylis.New()\n\tforms.Register(app)\n\tapp.Run(\"\") // abre o form principal do projeto\n}}\n"),
                false,
            )?;
            // O módulo do cliente aponta para o do aylis (gerado a cada vez: o caminho é desta
            // máquina, ou relativo dentro do aylis).
            let module = client_path(dir, "go");
            put("go.mod", &format!("module app\n\ngo 1.21\n\n// {BRIDGE_MARK}: {GENERATED}\nrequire aylis.dev/cliente v0.0.0\n\nreplace aylis.dev/cliente => {module}\n"), true)?;
        }
        Language::Cpp => {
            // O cliente vem do aylis (o `src/aylis.hpp` só inclui o da instalação).
            let from = client_path(&dir.join("src"), "cpp/aylis.hpp");
            put("src/aylis.hpp", &format!("// {BRIDGE_MARK} (a instalação, ou o repositório): este arquivo só aponta para ele.\n// {GENERATED}\n\n#pragma once\n\n#include \"{from}\"\n"), true)?;
            // As declarações dos handlers (as units do usuário só têm as funções), as classes dos
            // forms e o registro de todos.
            let mut t = format!("// {header}\n\n#pragma once\n\n#include \"../aylis.hpp\"\n#include \"components.hpp\"\n{}\n", if api { "#include \"../api/routes.hpp\"\n" } else { "" });
            for (m, form, handlers) in forms {
                t.push_str(&format!("namespace frm_{m} {{\n"));
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => t.push_str(&format!("void {h}({});\n", crate::bindings::typed_params(lang, &sig))),
                        None => t.push_str(&format!("void {h}(aylis::Aylis& app, const aylis::Event& ev);\n")),
                    }
                }
                t.push_str(&format!("}}  // namespace frm_{m}\n\n"));
            }
            t.push_str("// Registra as classes dos forms e os handlers de todos.\ninline void register_forms(aylis::Aylis& app) {\n    aylis_components::register_classes();\n");
            for (m, form, handlers) in forms {
                for h in handlers {
                    match sig_of(form, h) {
                        Some(sig) => {
                            let call = crate::bindings::typed_call(lang, &format!("frm_{m}::{h}"), form, "ev", &sig);
                            t.push_str(&format!("    app.on(\"{form}.{h}\", [&app](const aylis::Event& ev) {{\n        using namespace aylis_components;\n        {call};\n    }});\n"));
                        }
                        None => t.push_str(&format!("    app.on(\"{form}.{h}\", [&app](const aylis::Event& ev) {{ frm_{m}::{h}(app, ev); }});\n")),
                    }
                }
            }
            if forms.iter().all(|(_, _, h)| h.is_empty()) {
                t.push_str("    (void)app;\n");
            }
            if api {
                t.push_str("    register_api(app);\n");
            }
            t.push_str("}\n");
            put("src/forms/forms.hpp", &t, true)?;
            put(
                "src/main.cpp",
                &format!("// {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar).\n\n#include \"aylis.hpp\"\n#include \"forms/forms.hpp\"\n\nint main() {{\n    aylis::Aylis app;\n    register_forms(app);\n    app.run();  // abre o form principal do projeto\n    return 0;\n}}\n"),
                false,
            )?;
        }
        Language::Pascal => {
            // O cliente vem do aylis (o `src/aylis.pas` só inclui o da instalação).
            let from = client_path(&dir.join("src"), "pascal/aylis.pas");
            put("src/aylis.pas", &format!("{{ {BRIDGE_MARK} (a instalação, ou o repositório): este arquivo só aponta para ele.\n  {GENERATED} }}\n{{$I {from}}}\n"), true)?;
            let units: Vec<&str> = classes.iter().map(|(m, _)| m.as_str()).collect();
            // As units dos forms registram as classes deles na initialization (RegisterForm):
            // aqui elas só entram no programa.
            let mut t = format!("{{ {header} }}\nunit aylisforms;\n\n{{$mode objfpc}}{{$H+}}\n\ninterface\n\nuses\n  aylis;\n\n{{ Os forms do projeto (cada unit registra a classe do form dela ao carregar). }}\nprocedure RegisterForms(Aylis: TAylis);\n\nimplementation\n\n");
            let mut used = vec!["fpjson", "ayliscomponents"];
            if api {
                used.push("apiroutes");
            }
            used.extend(units.iter().copied());
            t.push_str(&format!("uses\n  {};\n\n", used.join(", ")));
            // Os handlers tipados de cada form: quem disparou e o valor do evento no tipo (os
            // outros vão pelo nome, com o evento inteiro).
            let mut registers = String::new();
            for (_, form, handlers) in forms {
                let c = class_name(form);
                let calls: Vec<String> = handlers
                    .iter()
                    .filter_map(|h| sig_of(form, h).map(|sig| (h, sig)))
                    .map(|(h, sig)| format!("  if Handler = '{h}' then\n    {}\n  else", crate::bindings::typed_call(lang, &format!("T{c}(Instance).{h}"), form, "Msg", &sig)))
                    .collect();
                if calls.is_empty() {
                    continue;
                }
                t.push_str(&format!(
                    "function Dispatch{c}(Instance: TAylisForm; const Handler: string; Sender: TAylisComponent; Msg: TJSONObject): Boolean;\nbegin\n  Result := True;\n{}\n    Result := False;\nend;\n\n",
                    calls.join("\n")
                ));
                registers.push_str(&format!("  RegisterTypedHandlers('{form}', @Dispatch{c});\n"));
            }
            t.push_str(&format!("procedure RegisterForms(Aylis: TAylis);\nbegin\n{registers}{}end;\n\nend.\n", if api { "  RegisterApi(Aylis);\n" } else { "" }));
            put("src/forms/aylisforms.pas", &t, true)?;
            put(
                "src/app.lpr",
                &format!("{{ {project_name}: o ponto de entrada. Gerado pela IDE do Aylis (pode editar). }}\nprogram app;\n\n{{$mode objfpc}}{{$H+}}\n\nuses\n  aylis, aylisforms;\n\nvar\n  Tela: TAylis;\nbegin\n  Tela := TAylis.Create;\n  RegisterForms(Tela);\n  Tela.Run('');  {{ abre o form principal do projeto }}\n  Tela.Free;\nend.\n"),
                false,
            )?;
        }
        Language::Rust | Language::Python => unreachable!(),
    }
    Ok(written)
}

/// Os parâmetros do método de um handler em Pascal: os eventos que perguntam com `var`
/// (o cliente lê o que o handler mudou e responde à tela); os outros, o comum.
fn pascal_params(form: &str, handler: &str) -> &'static str {
    match crate::codegen::question_event(form, handler).as_deref() {
        Some("on_close_query") => "Sender: TAylisComponent; var CanClose: Boolean",
        Some("on_back") => "Sender: TAylisComponent; var Handled: Boolean",
        Some("on_key_down") => "Sender: TAylisComponent; var Key: string; Event: TJSONObject",
        Some("on_key_press") => "Sender: TAylisComponent; var Key: string",
        Some("on_drag_start") => "Sender: TAylisComponent; var Data, Caption: string",
        Some("on_drag_over") => "Sender: TAylisComponent; const Data: string; var Accept: Boolean",
        Some("on_intercept") => "Sender: TAylisComponent; Info: TJSONObject; var Cancel: Boolean",
        _ => "Sender: TAylisComponent; Event: TJSONObject",
    }
}

/// O caminho de `from` (uma pasta do projeto) até `clients/<sub>` do aylis: relativo quando o
/// projeto está dentro do aylis (os exemplos funcionam em qualquer clone), absoluto fora (a
/// instalação). O cliente do protocolo não é mais copiado para o projeto (item 12): o projeto
/// aponta para o da instalação, e um aylis novo vale para todos os projetos.
fn client_path(from: &Path, sub: &str) -> String {
    format!("{}/clients/{sub}", crate::codegen::aylis_path_for(from))
}

/// O mesmo caminho como especificador de `import` do JavaScript (relativo começa com `./` ou
/// `../`; absoluto vira `file:///`).
fn import_specifier(path: &str) -> String {
    if path.starts_with("..") || path.starts_with("./") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

/// Apaga a cópia antiga do cliente que a geração punha no projeto (o arquivo é do aylis se tem
/// a marca dele). Devolve se apagou.
fn remove_client_copy(dir: &Path, rel: &str, mark: &str) -> bool {
    let path = dir.join(rel);
    let ours = std::fs::read_to_string(&path).is_ok_and(|t| t.contains(mark));
    ours && std::fs::remove_file(&path).is_ok()
}

/// O texto que marca os arquivos-ponte (gerados, apontando para o cliente da instalação).
const BRIDGE_MARK: &str = "O cliente do protocolo vem do aylis";

/// A frase dos arquivos que a geração refaz.
const GENERATED: &str = "Gerado pela IDE do Aylis a cada \"Gerar código\": não edite.";

/// O código em Go que importava a cópia antiga do cliente (`app/src/aylis`) passa a importar o
/// módulo do aylis (`aylis.dev/cliente/aylis`).
fn retarget_go_imports(dir: &Path) {
    let mut files = Vec::new();
    let mut stack = vec![dir.join("src")];
    stack.push(dir.to_path_buf());
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && d != dir {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "go") {
                files.push(p);
            }
        }
    }
    for path in files {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if text.contains("\"app/src/aylis\"") {
                let _ = write(&path, &text.replace("\"app/src/aylis\"", "\"aylis.dev/cliente/aylis\""));
            }
        }
    }
}

/// O `App.csproj` compilando o cliente do aylis (`clients/csharp/Aylis.cs`, da instalação ou do
/// repositório): troca o caminho de uma linha que já existe, ou acrescenta a linha.
fn csproj_with_client(text: &str, client: &str) -> String {
    let line = format!("    <Compile Include=\"{client}\" Link=\"Aylis.cs\" />");
    let mut out: Vec<String> = Vec::new();
    let mut found = false;
    for l in text.lines() {
        if l.contains("clients/csharp/Aylis.cs") {
            out.push(line.clone());
            found = true;
        } else {
            out.push(l.to_string());
        }
    }
    if !found {
        let block = format!("  <!-- {BRIDGE_MARK}: {GENERATED} -->\n  <ItemGroup>\n{line}\n  </ItemGroup>\n");
        if let Some(at) = out.iter().rposition(|l| l.trim() == "</Project>") {
            out.insert(at, block);
        } else {
            out.push(block);
        }
    }
    let mut s = out.join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Os arquivos que a geração refaz em cada linguagem (o registro dos forms; o acesso tipado é
/// o [`crate::bindings::file`]), relativos à pasta da linguagem: a IDE os mostra à parte, com
/// cadeado, e abre somente leitura.
pub fn generated_files(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Rust => &[],
        Language::Python => &["src/forms/__init__.py"],
        Language::TypeScript => &["src/forms/index.ts"],
        Language::CSharp => &["src/Forms/AllForms.cs"],
        Language::Java => &["src/forms/Forms.java"],
        Language::Go => &["src/forms/forms.go", "go.mod"],
        Language::Cpp => &["src/forms/forms.hpp"],
        Language::Pascal => &["src/forms/aylisforms.pas"],
    }
}

/// O programa (o ponto de entrada, criado uma vez e do usuário), relativo à pasta da linguagem.
pub fn program_files(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Rust => &["src/main.rs", "src/lib.rs", "build.rs"],
        Language::Python => &["src/main.py"],
        Language::TypeScript => &["src/main.ts"],
        Language::CSharp => &["src/Program.cs"],
        Language::Java => &["src/Main.java"],
        Language::Go => &["main.go"],
        Language::Cpp => &["src/main.cpp"],
        Language::Pascal => &["src/app.lpr"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// O caminho relativo aponta para o mesmo arquivo depois de o fonte mudar de pasta.
    #[test]
    fn a_relative_path_follows_the_source() {
        let (root, painel, sub) = (folders(&[]), folders(&["painel"]), folders(&["painel", "sub"]));
        assert_eq!(rebase_path("../aylis.ts", &root, &painel, true), "../../aylis.ts");
        assert_eq!(rebase_path("./components.ts", &root, &painel, true), "../components.ts");
        assert_eq!(rebase_path("components.hpp", &root, &sub, false), "../../components.hpp");
        assert_eq!(rebase_path("../components.ts", &painel, &root, true), "./components.ts");
        assert_eq!(rebase_path("./ajuda.ts", &painel, &folders(&["vendas"]), true), "../painel/ajuda.ts", "o vizinho de antes");
        assert_eq!(rebase_path("../../aylis.ts", &painel, &painel, true), "../../aylis.ts");
    }

    /// Mudar de pasta refaz o que depende do lugar e deixa o código do usuário como está.
    #[test]
    fn a_moved_source_keeps_the_user_code() {
        let ts = "import type { Aylis } from \"../aylis.ts\";\nimport { frmInicio } from './components.ts';\nconst s = \"./nao-e-import.ts\";\nexport function ok(a: import(\"./components.ts\").Button) {}\n";
        let moved = moved_source(Language::TypeScript, ts, "forms/inicio.json", "forms/painel/inicio.json");
        assert_eq!(
            moved,
            "import type { Aylis } from \"../../aylis.ts\";\nimport { frmInicio } from '../components.ts';\nconst s = \"./nao-e-import.ts\";\nexport function ok(a: import(\"../components.ts\").Button) {}\n"
        );
        assert_eq!(moved_source(Language::TypeScript, &moved, "forms/painel/inicio.json", "forms/inicio.json"), ts, "e volta");

        let cpp = "#include \"../aylis.hpp\"\n#include <vector>\n#include \"forms.hpp\"\n\nnamespace frm_inicio {\nint frm_inicio_x;\n}  // namespace frm_inicio\n";
        assert_eq!(
            moved_source(Language::Cpp, cpp, "forms/inicio.json", "forms/painel/inicio.json"),
            "#include \"../../aylis.hpp\"\n#include <vector>\n#include \"../forms.hpp\"\n\nnamespace frm_painel_inicio {\nint frm_inicio_x;\n}  // namespace frm_painel_inicio\n"
        );

        let pas = "unit inicio;\n\n{ unit inicio; no comentário fica }\ninterface\nend.\n";
        assert_eq!(moved_source(Language::Pascal, pas, "forms/inicio.json", "forms/painel/inicio.json"), "unit painel_inicio;\n\n{ unit inicio; no comentário fica }\ninterface\nend.\n");

        let cs = "using AylisClient;\n\nnamespace App.Forms;\n\npublic static class FrmInicio\n{\n}\n";
        let moved = moved_source(Language::CSharp, cs, "forms/inicio.json", "forms/painel_geral/inicio.json");
        assert!(moved.contains("namespace App.Forms.PainelGeral;\n"), "{moved}");
        assert_eq!(moved_source(Language::CSharp, &moved, "forms/painel_geral/inicio.json", "forms/inicio.json"), cs);
        let block = "namespace App.Forms.Painel\n{\n}\nnamespace App.FormsExtra;\n";
        assert_eq!(moved_source(Language::CSharp, block, "forms/painel/x.json", "forms/vendas/x.json"), "namespace App.Forms.Vendas\n{\n}\nnamespace App.FormsExtra;\n");

        let java = "// meu\npackage forms;\n\nimport dev.aylis.Aylis;\n";
        let moved = moved_source(Language::Java, java, "forms/inicio.json", "forms/painel/inicio.json");
        assert_eq!(moved, "// meu\npackage forms.painel;\n\nimport forms.*;\n\nimport dev.aylis.Aylis;\n");
        assert_eq!(moved_source(Language::Java, &moved, "forms/painel/inicio.json", "forms/vendas/inicio.json"), moved.replace("forms.painel;", "forms.vendas;"), "sem importar duas vezes");
    }

    /// O nome de uma subpasta que começa com algarismo vira um namespace e um pacote válidos.
    #[test]
    fn a_numeric_folder_is_a_valid_namespace() {
        let place = Place::of("forms/2024/x.json");
        assert_eq!(place.csharp_namespace(), "App.Forms._2024");
        assert_eq!(place.java_package(), "forms._2024");
        assert_eq!(form_file(Language::Pascal, "forms/2024/x.json", "frmX"), format!("src/forms/2024/{}.pas", place.module));
    }
}
