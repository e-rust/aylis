//! Os forms de um projeto no designer: o documento com o tema, os frames, as fontes, os ícones e as
//! imagens do projeto.

use aylis_core::Ui;
use aylis_project::Project;
use aylis_project::assets;
use serde_json::Value;

use crate::document::Document;

/// Os temas próprios do projeto (`themes/*.json`, com a mistura por classe dele): o claro e
/// o escuro de uma família que não é do aylis, para o "Form claro / Form escuro".
/// O tema já guardado igual a `theme`, ou ele mesmo guardado: as abas do mesmo projeto ficam com
/// um tema só (cada um tem ~0,2 MB; com os 1009 forms do ERP abertos, eram 200 MB de cópias).
/// Um tema mudado (o editor de temas) é outro, e entra no lugar do mais antigo.
fn shared_theme(theme: aylis_core::Theme) -> std::sync::Arc<aylis_core::Theme> {
    thread_local! {
        static THEMES: std::cell::RefCell<Vec<std::sync::Arc<aylis_core::Theme>>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    THEMES.with(|themes| {
        let mut themes = themes.borrow_mut();
        if let Some(t) = themes.iter().find(|t| ***t == theme) {
            return t.clone();
        }
        if themes.len() >= 4 {
            themes.remove(0);
        }
        let shared = std::sync::Arc::new(theme);
        themes.push(shared.clone());
        shared
    })
}

pub fn project_themes(project: &Project) -> Vec<aylis_core::Theme> {
    let files = aylis_project::Files::Dir(project.dir());
    files
        .list("themes/")
        .into_iter()
        .filter(|f| f.ends_with(".json"))
        .filter_map(|file| {
            let mut p = project.clone();
            p.theme = file;
            aylis_project::resolve_theme(&p, &files).ok()
        })
        .collect()
}

/// Documento de um form do projeto (com acesso às imagens de `assets/`).
pub fn project_document(project: &Project, form: &str, variant: Option<&str>) -> Result<Document, String> {
    let entry = project.form(form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
    let path = project.file(&variant.map_or_else(|| entry.file.clone(), |v| aylis_project::variant_file(&entry.file, v)));
    let theme = aylis_project::resolve_theme(project, &aylis_project::Files::Dir(project.dir())).ok().map(shared_theme);
    // Os frames mostram o form deles, lido do arquivo do projeto.
    let dir = project.clone();
    let frames: crate::document::FrameSource = std::rc::Rc::new(move |name: &str| {
        // Um pacote: o form dele e o manifesto (o designer aplica os valores expostos).
        if let Some(package) = aylis_project::packages::package_of(name) {
            let files = aylis_project::Files::Dir(dir.dir());
            let manifest = aylis_project::packages::manifest(&files, package)?;
            let mut layout = aylis_project::packages::form_layout(&files, package, package).ok()?;
            layout["manifest"] = serde_json::to_value(manifest).ok()?;
            return Some(layout);
        }
        let entry = dir.form(name)?;
        serde_json::from_str(&std::fs::read_to_string(dir.file(&entry.file)).ok()?).ok()
    });
    let mut doc = Document::open_with_modules(&path, theme.clone(), Some(frames), |uses| module_layouts(project, uses))?;
    doc.palette = project.palette();
    doc.project_themes = project_themes(project);
    doc.aylis = aylis_project::catalog::other(project);
    doc.ui.services_mut().resources = Some(Box::new(IdeResources(project.dir())));
    // Fontes de assets/fonts e os ícones de pacote que o projeto cita.
    aylis_project::install_assets(&mut doc.ui, &aylis_project::Files::Dir(project.dir()));
    aylis_project::install_font_names(&mut doc.ui, project);
    register_used_icons(&mut doc.ui, project, Some(&path));
    // O designer mostra o form com a aparência do projeto.
    if let Some(theme) = theme {
        doc.set_shared_theme(theme);
    }
    // O aparelho do projeto (o modelo Smartphone vem com um): o form já abre nele, com a
    // moldura; deitado ou em pé como o form roda (a `orientation` dele, ou a do app), e só
    // quando ela gira com o aparelho, como o projeto guardou (14/11).
    if let Some((device, landscape)) = aylis_core::devices::parse(&project.device) {
        let landscape = forced_landscape(&doc, project).unwrap_or(landscape);
        doc.show_device(Some((device, landscape)));
    }
    // O designer precisa mostrar as imagens: recarrega o layout já com o acesso aos arquivos.
    doc.ui.request_repaint();
    Ok(doc)
}

/// O form roda só deitado (`Some(true)`) ou só em pé (`Some(false)`): a `orientation` dele ou,
/// com `project` nela, a do app. `None`: gira com o aparelho (o designer mostra como o usuário
/// deixou).
pub fn forced_landscape(doc: &Document, project: &Project) -> Option<bool> {
    let own = doc.ui.get::<aylis_controls::Form>(doc.root).and_then(|f| f.orientation.own());
    let orientation = own.unwrap_or_else(|| project.orientation());
    if orientation.is_landscape() {
        Some(true)
    } else if orientation.is_portrait() {
        Some(false)
    } else {
        None
    }
}

/// Os layouts dos DataModules `uses` do projeto (os que não existem ficam de fora).
pub fn module_layouts(project: &Project, uses: &[String]) -> Vec<Value> {
    uses.iter()
        .filter_map(|name| project.form(name))
        .filter_map(|entry| std::fs::read_to_string(project.file(&entry.file)).ok())
        .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(|v| v["root"]["class"] == "DataModule")
        .collect()
}

/// Os ícones de pacote citados no form `form` (o arquivo dele) e nos forms que ele cita pelo
/// nome (frames e DataModules) ficam disponíveis no `ui` do designer (só eles; o pacote inteiro
/// tem milhares), e o pacote do app (`assets/icons/app.txt`) inteiro. Antes eram os citados no
/// projeto todo, lido a cada form aberto: 320 ms por form no ERP de 1009 forms (07/11).
pub fn register_used_icons(ui: &mut Ui, project: &Project, form: Option<&std::path::Path>) {
    let mut used: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    if let Some(text) = form.and_then(|f| std::fs::read_to_string(f).ok()) {
        let cited = project.forms.iter().filter(|e| text.contains(&format!("\"{}\"", e.name))).map(|e| project.file(&e.file));
        let texts = std::iter::once(text.clone()).chain(cited.filter(|p| Some(p.as_path()) != form).filter_map(|p| std::fs::read_to_string(p).ok()));
        for t in texts {
            for (pack, names) in aylis_project::codegen::icons_cited_in(&t) {
                used.entry(pack).or_default().extend(names);
            }
        }
    }
    register_icons(ui, used);
    if let Ok(text) = std::fs::read_to_string(project.dir().join("assets/icons/app.txt")) {
        let _ = ui.register_icon_pack("app", &text);
    }
}

/// Os ícones de pacote citados num texto (um layout, um valor de propriedade) ficam disponíveis
/// no `ui` do designer, vindos dos pacotes da IDE. O `set_layout` e o `set_property` do MCP
/// chamam: antes só os do form salvo apareciam, e os botões ficavam vazios até o primeiro
/// "Gerar código" (o relatório do player de música, 21/11).
pub fn register_icons_in(ui: &mut Ui, text: &str) {
    register_icons(ui, aylis_project::codegen::icons_cited_in(text));
}

fn register_icons(ui: &mut Ui, used: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>) {
    for (pack, names) in used {
        if names.iter().all(|n| ui.icon(&format!("{pack}:{n}")).is_some()) {
            continue;
        }
        let Some(parsed) = assets::icon_pack_text(&pack).and_then(|t| aylis_core::icons::parse_pack(&t).ok()) else { continue };
        for name in &names {
            if let Some(icon) = parsed.icon(name) {
                ui.register_icon(&format!("{pack}:{name}"), icon);
            }
        }
    }
}

/// Os arquivos do projeto para o designer; o que ainda não foi copiado para
/// `assets/lottie/<pacote>/` vem dos recursos da IDE (a cópia acontece ao salvar).
pub struct IdeResources(pub std::path::PathBuf);

impl aylis_core::platform::ResourceService for IdeResources {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(data) = aylis_project::DirResources(self.0.clone()).read(path) {
            return Some(data);
        }
        let rest = path.strip_prefix("assets/lottie/")?;
        aylis_project::DirResources(aylis_project::codegen::resources_dir().join("lottie")).read(rest)
    }
}
