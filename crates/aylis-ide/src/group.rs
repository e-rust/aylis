//! O grupo de projetos na IDE (`.aylisgroup`): vários projetos abertos, e um deles ativo.
//!
//! O ativo é o [`State::project`] de sempre: o Executar, o Publicar, as Opções, a paleta e o servidor de
//! linguagem são os dele, e nada disso precisa saber do grupo. Os outros ficam guardados
//! ([`Parked`]), com as abas como estavam, e voltam quando ficam ativos.

use std::path::{Path, PathBuf};

use aylis_core::Ui;
use aylis_project::group::{GROUP_EXTENSION, ProjectGroup};
use aylis_project::{FileStamp, Project};

use crate::actions;
use crate::app::{Ids, refresh};
use crate::document::Document;
use crate::jobs::{OutKind, OutputLine};
use crate::state::{Shared, State};

/// As abas de form de um projeto do grupo que não é o ativo.
pub struct Desk {
    pub doc: Document,
    pub tabs: Vec<Option<Document>>,
    pub active: usize,
    pub no_form: bool,
}

impl Desk {
    pub fn tab(&self, i: usize) -> Option<&Document> {
        if i == self.active { Some(&self.doc) } else { self.tabs.get(i)?.as_ref() }
    }

    /// Os forms abertos, com a posição de cada um.
    pub fn docs(&self) -> impl Iterator<Item = (usize, &Document)> {
        let count = if self.no_form { 0 } else { self.tabs.len() };
        (0..count).filter_map(|i| Some((i, self.tab(i)?)))
    }

    fn docs_mut(&mut self) -> impl Iterator<Item = &mut Document> {
        std::iter::once(&mut self.doc).filter(|_| !self.no_form).chain(self.tabs.iter_mut().flatten())
    }
}

/// Um projeto do grupo que não é o ativo.
pub struct Parked {
    pub project: Project,
    /// A marca do `.aylisproj` lido: mudou no disco, é lido de novo.
    stamp: Option<FileStamp>,
    /// As pastas abertas na árvore dele.
    pub tree_open: std::collections::HashSet<String>,
    /// As abas (`None`: ainda não foi o ativo; só a árvore dele foi aberta).
    pub desk: Option<Desk>,
}

impl Parked {
    fn read(path: &Path) -> Result<Self, String> {
        let mut project = Project::open(path)?;
        crate::aylis_version::hold(&mut project);
        Ok(Self { stamp: FileStamp::read(path), tree_open: actions::project_tree_of(path), desk: None, project })
    }

    /// Lê o `.aylisproj` de novo, se mudou no disco (outra IDE, um agente, o git).
    fn update(&mut self) {
        let now = FileStamp::read(&self.project.path);
        if now.is_none() || now == self.stamp {
            return;
        }
        if let Ok(fresh) = Self::read(&self.project.path) {
            (self.project, self.stamp) = (fresh.project, fresh.stamp);
        }
    }

    pub fn modified(&self) -> bool {
        self.desk.as_ref().is_some_and(|d| d.docs().any(|(_, d)| d.modified))
    }
}

/// Os dois caminhos são do mesmo projeto?
fn same(a: &Path, b: &Path) -> bool {
    aylis_tools::instances::same_path(a, b)
}

fn warn(state: &Shared, text: impl std::fmt::Display) {
    state.borrow_mut().status = format!("⚠ {text}");
}

impl State {
    pub fn parked(&self, project: &Path) -> Option<&Parked> {
        self.parked.iter().find(|p| same(&p.project.path, project))
    }

    /// Os forms abertos dos projetos do grupo que não são o ativo.
    pub fn parked_docs(&self) -> impl Iterator<Item = &Document> {
        self.parked.iter().filter_map(|p| p.desk.as_ref()).flat_map(|d| d.docs().map(|(_, d)| d))
    }

    /// O projeto do grupo em que `file` está (o de pasta mais funda, se um está dentro do outro).
    pub fn group_owner(&self, file: &Path) -> Option<PathBuf> {
        let key = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
        let file = key(file);
        let group = self.group.as_ref()?;
        let dirs = group.projects.iter().filter_map(|p| Some((p, key(crate::debugger::norm(p).parent()?))));
        dirs.filter(|(_, dir)| file.starts_with(dir)).max_by_key(|(_, dir)| dir.len()).map(|(p, _)| p.clone())
    }

    /// Guarda o projeto ativo e as abas dele. Fica sem projeto, com um form vazio.
    fn park(&mut self) {
        let dark = self.doc.dark;
        let doc = std::mem::replace(&mut self.doc, Document::new());
        self.doc.set_dark(dark);
        let desk = Desk { doc, tabs: std::mem::replace(&mut self.tabs, vec![None]), active: std::mem::take(&mut self.active), no_form: std::mem::take(&mut self.no_form) };
        self.pending = None;
        let tree_open = std::mem::take(&mut self.project_tree_open);
        if let Some(project) = self.project.take() {
            let stamp = FileStamp::read(&project.path);
            self.parked.push(Parked { project, stamp, tree_open, desk: Some(desk) });
        }
    }

    /// Fecha a aba `i` de um projeto guardado, sem o tornar ativo.
    fn close_parked_tab(&mut self, project: &Path, i: usize) -> Option<Document> {
        let k = self.parked.iter().position(|p| same(&p.project.path, project))?;
        // As mesmas regras das abas do ativo: elas entram no lugar das dele por um instante.
        let mut desk = self.parked[k].desk.take()?;
        self.swap_desk(&mut desk);
        let closed = self.close_tab(i);
        self.swap_desk(&mut desk);
        self.parked[k].desk = Some(desk);
        closed
    }

    fn swap_desk(&mut self, desk: &mut Desk) {
        std::mem::swap(&mut self.doc, &mut desk.doc);
        std::mem::swap(&mut self.tabs, &mut desk.tabs);
        std::mem::swap(&mut self.active, &mut desk.active);
        std::mem::swap(&mut self.no_form, &mut desk.no_form);
    }

    /// Esquece o grupo e os projetos guardados (o ativo fica).
    pub fn forget_group(&mut self) {
        self.group = None;
        self.parked.clear();
        self.group_open.clear();
    }
}

/// O nó da árvore de um projeto, no [`State::group_open`].
pub fn project_key(project: &Path) -> String {
    format!("project:{}", project.display())
}

/// Abre um grupo: fecha o que está aberto e ativa o projeto que estava ativo da última vez.
pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids, path: &Path) {
    let group = match ProjectGroup::open(path) {
        Ok(g) => g,
        Err(e) => return warn(state, e),
    };
    // O mesmo grupo de novo: só a lista, que pode ter mudado no disco.
    if state.borrow().group.as_ref().is_some_and(|g| same(&g.path, &group.path)) {
        state.borrow_mut().group = Some(group);
        return;
    }
    if (state.borrow().project.is_some() || state.borrow().group.is_some()) && !actions::leave_project(ui, state) {
        return;
    }
    let last = actions::config_value("group_active")[group.path.display().to_string()].as_str().map(PathBuf::from);
    {
        let mut st = state.borrow_mut();
        st.forget_group();
        st.project = None;
        st.close_all();
        st.restricted = false;
        st.group_open = actions::project_tree_of(&group.path);
        st.remember(group.path.clone());
        st.group = Some(group.clone());
    }
    actions::save_config(state);
    let first = last.filter(|p| group.index_of(p).is_some());
    let order = first.iter().chain(group.projects.iter().filter(|p| Some(*p) != first.as_ref()));
    // Um projeto que saiu do lugar não impede de abrir o resto.
    let first_time = state.borrow().group_open.is_empty();
    let active = order.into_iter().find(|p| activate(ui, state, ids, p));
    let mut st = state.borrow_mut();
    // Na primeira vez, o ativo já vem aberto; depois, a árvore fica como o usuário deixou.
    if let Some(path) = active.filter(|_| first_time) {
        st.group_open.insert(project_key(path));
    }
    if active.is_some() || group.projects.is_empty() {
        st.status = format!("Grupo {} aberto: {} projeto(s)", group.name(), group.projects.len());
    }
}

/// Torna `path` o projeto ativo do grupo. `false`: não deu (o motivo fica na barra de status), e o
/// ativo continua o mesmo.
pub fn activate(ui: &mut Ui, state: &Shared, ids: &Ids, path: &Path) -> bool {
    let path = crate::debugger::norm(path);
    if state.borrow().project.as_ref().is_some_and(|p| same(&p.path, &path)) {
        return true;
    }
    if state.borrow().debugger.active() {
        warn(state, "pare a depuração antes de trocar o projeto ativo");
        return false;
    }
    crate::inspector::commit_pending(ui);
    let found = state.borrow().parked.iter().position(|p| same(&p.project.path, &path));
    let mut next = match found {
        Some(i) => state.borrow_mut().parked.remove(i),
        None => match Parked::read(&path) {
            Ok(p) => p,
            Err(e) => {
                warn(state, e);
                return false;
            }
        },
    };
    next.update();
    crate::intel::stop(state);
    crate::host::prefetch_gpu_adapters();
    let first_time = next.desk.is_none();
    let dir = next.project.dir();
    {
        let mut st = state.borrow_mut();
        st.park();
        match next.desk {
            Some(mut desk) => st.swap_desk(&mut desk),
            None => match actions::main_document(&next.project) {
                Ok(doc) => st.doc = doc,
                Err(e) => st.status = format!("⚠ {e}"),
            },
        }
        st.status = format!("Projeto ativo: {}", next.project.name);
        st.project_tree_open = next.tree_open;
        st.project = Some(next.project);
        st.code_view = false;
        st.routes_view = false;
        st.group_open.insert("group:".into());
        st.restricted = !aylis_tools::trust::is_trusted(&dir);
    }
    actions::install_edit_guard(state);
    if let Some(group) = state.borrow().group.as_ref() {
        let mut all = actions::config_value("group_active");
        if !all.is_object() {
            all = serde_json::json!({});
        }
        all[group.path.display().to_string()] = serde_json::json!(path.display().to_string());
        actions::update_config("group_active", all);
    }
    if first_time {
        let api = crate::apiview::is_api_project(state);
        state.borrow_mut().routes_view = api;
        if api {
            crate::apiview::show_tab(ui, state, ids);
        }
        crate::trust::check(ui, state, ids, &dir);
    } else if crate::lite::can(crate::lite::Capability::Disk) {
        // O que mudou no disco enquanto ele estava guardado.
        let (_, conflicts) = crate::disk::check(ui, state);
        if !conflicts.is_empty() {
            crate::disk::ask(ui, state, ids, conflicts);
        }
    }
    true
}

/// O código à vista no editor é de outro projeto do grupo: ele fica ativo, e o código continua à
/// vista (a aba, o clique num erro, o "ir para a definição").
pub fn follow_code(ui: &mut Ui, state: &Shared, ids: &Ids) {
    if state.borrow().group.is_none() || !state.borrow().code_view {
        return;
    }
    let Some(file) = crate::codewindow::embedded_active(ui) else { return };
    let owner = state.borrow().group_owner(&file);
    let Some(owner) = owner.filter(|o| state.borrow().project.as_ref().is_some_and(|p| !same(&p.path, o))) else { return };
    if activate(ui, state, ids, &owner) {
        state.borrow_mut().code_view = true;
    } else {
        // Depurando: o editor volta ao designer do ativo, em vez de tentar a cada atualização.
        state.borrow_mut().code_view = false;
    }
}

/// O form `path` está num projeto do grupo que não é o ativo: torna ele o ativo antes de abrir.
pub fn activate_owner(ui: &mut Ui, state: &Shared, ids: &Ids, path: &Path) -> bool {
    let owner = state.borrow().group_owner(path);
    owner.is_none_or(|o| activate(ui, state, ids, &o))
}

/// Fecha a aba de um projeto que não é o ativo. Com alterações por salvar, ele fica ativo e a
/// pergunta de sempre aparece.
pub fn close_tab(ui: &mut Ui, state: &Shared, ids: &Ids, project: &Path, i: usize) {
    let (modified, code) = {
        let st = state.borrow();
        let Some(p) = st.parked(project) else { return };
        let Some(doc) = p.desk.as_ref().and_then(|d| d.tab(i)) else { return };
        (doc.modified, aylis_project::codegen::form_source(&p.project, &doc.form_name()).map(|f| crate::debugger::norm(&f)))
    };
    if modified {
        if activate(ui, state, ids, project) {
            actions::close_tab(ui, state, ids, i);
        }
        return;
    }
    let closed = state.borrow_mut().close_parked_tab(project, i);
    if let Some(path) = closed.and_then(|d| d.path.clone()) {
        crate::closedtabs::push(crate::closedtabs::Closed::Form(path));
    }
    if let Some(file) = code.filter(|f| crate::codewindow::embedded_tabs(ui).iter().any(|(t, m)| t == f && !m)) {
        crate::closedtabs::quietly(|| crate::codewindow::close_embedded(ui, &file));
    }
}

/// Lê a árvore de um projeto do grupo que ainda não foi aberto.
pub fn load(state: &Shared, project: &Path) {
    let known = {
        let st = state.borrow();
        st.parked(project).is_some() || st.project.as_ref().is_some_and(|p| same(&p.path, project))
    };
    if known {
        return;
    }
    match Parked::read(&crate::debugger::norm(project)) {
        Ok(p) => state.borrow_mut().parked.push(p),
        Err(e) => {
            state.borrow_mut().group_open.remove(&project_key(project));
            warn(state, e);
        }
    }
}

/// Relê a lista do grupo e os projetos guardados que mudaram no disco (ao voltar para a IDE).
pub fn reload(state: &Shared) {
    let mut st = state.borrow_mut();
    let Some(path) = st.group.as_ref().map(|g| g.path.clone()) else { return };
    if let Ok(group) = ProjectGroup::open(&path) {
        // O tirado por fora sai daqui também, menos o que tem alteração por salvar.
        st.parked.retain(|p| group.index_of(&p.project.path).is_some() || p.modified());
        st.group = Some(group);
    }
    st.parked.iter_mut().for_each(Parked::update);
}

/// Salva os forms dos projetos guardados. Devolve quantos não têm arquivo ainda.
pub fn save_parked(st: &mut State, errors: &mut Vec<String>) -> usize {
    let mut unsaved = 0;
    for p in st.parked.iter_mut().filter(|p| p.modified()) {
        let Some(desk) = p.desk.as_mut() else { continue };
        for doc in desk.docs_mut().filter(|d| d.modified) {
            let Some(path) = doc.path.clone() else {
                unsaved += 1;
                continue;
            };
            if let Err(e) = doc.save_to(&path) {
                errors.push(e);
                continue;
            }
            p.project.refresh_form(&doc.form_name());
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            errors.extend(aylis_project::codegen::add_assets_cited_in(&p.project, &text).err());
        }
        errors.extend(p.project.save().err());
        p.stamp = FileStamp::read(&p.project.path);
    }
    unsaved
}

// ===========================================================================
// O grupo
// ===========================================================================

/// Grava o grupo, com o erro na barra de status.
fn store(state: &Shared) -> bool {
    let result = state.borrow().group.as_ref().map(ProjectGroup::save);
    match result {
        Some(Err(e)) => {
            warn(state, e);
            false
        }
        other => other.is_some(),
    }
}

/// Pergunta o arquivo do grupo (para criar ou para o "Salvar como").
fn ask_file(state: &Shared, name: String, then: impl FnOnce(&mut Ui, PathBuf) + 'static) {
    let state2 = state.clone();
    let start = {
        let st = state.borrow();
        st.group.as_ref().map(ProjectGroup::dir).or_else(|| st.project.as_ref().and_then(|p| p.dir().parent().map(Path::to_path_buf)))
    };
    actions::spawn(state, async move {
        let mut dialog = crate::files::AsyncFileDialog::new().add_filter("Grupo de projetos do Aylis", &[GROUP_EXTENSION]).set_file_name(format!("{name}.{GROUP_EXTENSION}"));
        if let Some(dir) = start {
            dialog = dialog.set_directory(dir);
        }
        if let Some(file) = dialog.save_file().await {
            let path = file.path().to_path_buf();
            state2.borrow_mut().after_task = Some(Box::new(move |ui: &mut Ui| then(ui, path)));
        }
    });
}

/// Arquivo → Novo grupo de projetos: o projeto aberto já entra nele.
pub fn new_dialog(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let name = ui.tr("Grupo");
    let (state2, ids) = (state.clone(), *ids);
    ask_file(state, name, move |ui, path| {
        create(ui, &state2, &path);
        refresh(ui, &state2, &ids);
    });
}

/// Cria o grupo `path`, com o projeto aberto. Um grupo aberto é fechado antes.
pub fn create(ui: &mut Ui, state: &Shared, path: &Path) -> bool {
    if state.borrow().group.is_some() && !actions::close_project(ui, state) {
        return false;
    }
    let mut group = ProjectGroup::new(path);
    if let Some(p) = state.borrow().project.as_ref() {
        let _ = group.add(&p.path);
    }
    if let Err(e) = group.save() {
        warn(state, e);
        return false;
    }
    {
        let mut st = state.borrow_mut();
        st.status = format!("Grupo criado: {}", group.path.display());
        st.remember(group.path.clone());
        st.group_open = ["group:".to_string()].into();
        if let Some(p) = &st.project {
            let key = project_key(&p.path);
            st.group_open.insert(key);
        }
        st.group = Some(group);
    }
    actions::save_config(state);
    true
}

/// Acrescenta um projeto ao grupo e o torna ativo. Sem grupo aberto, pergunta onde criar um.
pub fn add_dialog(ui: &mut Ui, state: &Shared, ids: &Ids) {
    if state.borrow().group.is_none() {
        state.borrow_mut().status = "Crie um grupo antes (Arquivo → Novo grupo de projetos…)".into();
        return new_dialog(ui, state, ids);
    }
    let (state2, ids) = (state.clone(), *ids);
    actions::spawn(state, async move {
        let picked = crate::files::AsyncFileDialog::new().add_filter("Projeto do Aylis", &[aylis_project::EXTENSION]).pick_file().await;
        if let Some(file) = picked {
            let path = file.path().to_path_buf();
            let state3 = state2.clone();
            state2.borrow_mut().after_task = Some(Box::new(move |ui: &mut Ui| {
                add(ui, &state3, &ids, &path);
                refresh(ui, &state3, &ids);
            }));
        }
    });
}

pub fn add(ui: &mut Ui, state: &Shared, ids: &Ids, path: &Path) -> bool {
    let added = state.borrow_mut().group.as_mut().map(|g| g.add(path));
    match added {
        Some(Ok(_)) => {}
        Some(Err(e)) => {
            warn(state, e);
            return false;
        }
        None => return false,
    }
    state.borrow_mut().group_open.insert(project_key(path));
    // Um projeto que não abre não fica no grupo.
    if !activate(ui, state, ids, path) {
        if let Some(g) = state.borrow_mut().group.as_mut() {
            g.remove(path);
        }
        return false;
    }
    store(state)
}

/// "Adicionar projeto novo…": o assistente de sempre, e o criado entra no grupo.
pub fn add_new(ui: &mut Ui, state: &Shared, ids: &Ids) {
    actions::new_project_in(ui, state, ids, true);
}

/// Tira o projeto do grupo; os arquivos dele ficam onde estão.
pub fn remove(ui: &mut Ui, state: &Shared, ids: &Ids, project: &Path) {
    let active = state.borrow().project.as_ref().is_some_and(|p| same(&p.path, project));
    let dir = crate::debugger::norm(project).parent().map(Path::to_path_buf).unwrap_or_default();
    let code: Vec<(PathBuf, bool)> = crate::codewindow::embedded_tabs(ui).into_iter().filter(|(f, _)| f.starts_with(&dir)).collect();
    let modified = {
        let st = state.borrow();
        let forms = if active { (0..st.tab_count()).any(|i| st.tab(i).is_some_and(|d| d.modified)) } else { st.parked(project).is_some_and(Parked::modified) };
        forms || code.iter().any(|(_, m)| *m)
    };
    if modified {
        return warn(state, "o projeto tem alterações sem salvar: salve antes de tirar do grupo");
    }
    if active {
        // O vizinho assume; o último deixa o grupo vazio.
        let neighbors: Vec<PathBuf> = {
            let st = state.borrow();
            let Some(group) = st.group.as_ref() else { return };
            let at = group.index_of(project).unwrap_or(0);
            group.projects[(at + 1).min(group.projects.len())..].iter().chain(group.projects[..at].iter().rev()).cloned().collect()
        };
        if !neighbors.iter().any(|p| activate(ui, state, ids, p)) {
            if state.borrow().debugger.active() {
                return;
            }
            crate::intel::stop(state);
            let mut st = state.borrow_mut();
            st.project = None;
            st.close_all();
            st.no_form = true;
        }
    }
    crate::closedtabs::quietly(|| {
        for (file, _) in code {
            crate::codewindow::close_embedded(ui, &file);
        }
    });
    {
        let mut st = state.borrow_mut();
        st.parked.retain(|p| !same(&p.project.path, project));
        st.group_open.remove(&project_key(project));
        if let Some(g) = st.group.as_mut() {
            g.remove(project);
        }
        let name = project.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        st.status = format!("{name} saiu do grupo (os arquivos dele continuam na pasta)");
    }
    store(state);
}

/// Sobe (`-1`) ou desce (`1`) o projeto na lista.
pub fn shift(state: &Shared, project: &Path, by: isize) {
    let moved = state.borrow_mut().group.as_mut().is_some_and(|g| g.shift(project, by));
    if moved {
        store(state);
    }
}

pub fn save(state: &Shared) {
    if store(state) {
        let text = state.borrow().group.as_ref().map(|g| format!("Salvo: {}", g.path.display())).unwrap_or_default();
        state.borrow_mut().status = text;
    }
}

/// "Salvar grupo como…": outro arquivo com a mesma lista; o de antes fica.
pub fn save_as(state: &Shared, ids: &Ids) {
    let Some(name) = state.borrow().group.as_ref().map(ProjectGroup::name) else { return };
    let (state2, ids) = (state.clone(), *ids);
    ask_file(state, name, move |ui, path| {
        {
            let mut st = state2.borrow_mut();
            if let Some(g) = st.group.as_mut() {
                g.path = ProjectGroup::new(path).path;
                let path = g.path.clone();
                st.remember(path);
            }
        }
        save(&state2);
        actions::save_config(&state2);
        refresh(ui, &state2, &ids);
    });
}

pub fn rename_dialog(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(name) = state.borrow().group.as_ref().map(ProjectGroup::name) else { return };
    let (state2, ids) = (state.clone(), *ids);
    aylis_controls::prompt(ui, "Renomear o grupo", "Nome", &name, move |ui, name| {
        let Some(name) = name else { return };
        let result = state2.borrow_mut().group.as_mut().map(|g| g.rename(&name).map(|()| g.path.clone()));
        match result {
            Some(Ok(path)) => {
                let mut st = state2.borrow_mut();
                st.status = format!("Grupo renomeado: {}", path.display());
                st.remember(path);
            }
            Some(Err(e)) => warn(&state2, e),
            None => {}
        }
        refresh(ui, &state2, &ids);
    });
}

/// Compila (ou só verifica) os projetos do grupo, na ordem da lista. Um com erro não impede os
/// outros; o resultado diz quais falharam.
pub fn build_all(ui: &mut Ui, state: &Shared, check: bool) {
    if state.borrow().job.is_some() {
        state.borrow_mut().status = "Já há um trabalho em andamento (Parar: Ctrl+F2)".into();
        return;
    }
    crate::codewindow::save_all(ui);
    if actions::save_all(state) > 0 {
        return warn(state, "salve os forms novos antes (Salvar)");
    }
    let Some(group) = state.borrow().group.clone() else { return };
    let (mut projects, mut skipped) = (Vec::new(), Vec::new());
    for path in &group.projects {
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        load(state, path);
        let project = {
            let st = state.borrow();
            st.project.as_ref().filter(|p| same(&p.path, path)).or_else(|| st.parked(path).map(|p| &p.project)).cloned()
        };
        match project {
            None => skipped.push((name, "não consegui abrir o projeto")),
            // Verificar só lê os forms; compilar roda código do projeto.
            Some(p) if !check && !aylis_tools::trust::is_trusted(&p.dir()) => skipped.push((name, "modo restrito: torne o projeto ativo e confie nele antes")),
            Some(p) => projects.push(p),
        }
    }
    if projects.is_empty() && skipped.is_empty() {
        state.borrow_mut().status = "O grupo não tem projetos".into();
        return;
    }
    if !projects.is_empty() && !crate::jobs::build_projects(state, &group.name(), projects, check) {
        return;
    }
    let mut st = state.borrow_mut();
    st.show_messages = true;
    for (name, why) in skipped {
        st.push(OutputLine::new(format!("⚠ {name}: {why}"), OutKind::Warning));
    }
}
