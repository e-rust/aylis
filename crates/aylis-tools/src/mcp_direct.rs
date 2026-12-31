//! O MCP sem a IDE: o `aylis-tool mcp` trabalha num projeto direto no disco, com as mesmas ferramentas de
//! form, código e projeto da IDE (`aylis-designer`). Vale quando nenhuma IDE tem o projeto aberto; com
//! uma aberta nele, as chamadas vão para ela (veja [`crate::mcp`]), e dois programas não gravam o mesmo
//! arquivo.
//!
//! Cada mudança é gravada na hora: se a IDE abrir o projeto no meio da conversa, ela já lê tudo, e nada
//! se perde. O que mudou por fora (a IDE, o git, outra conversa) é relido antes de cada chamada. Só o que
//! é da janela da IDE (menus, diálogos, editor, depurador) fica de fora, e a recusa diz como abri-la.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use aylis_designer::document::Document;
use aylis_designer::{agent, code, project_tools};
use aylis_project::{FileStamp, Project, codegen};
use serde_json::{Value, json};

use crate::build::{self, BuildEvent};
use crate::dev_server::{self, DevServer};
use crate::process::{Event, Level, LineKind};
use crate::project_tests::{self, TestReport};
use crate::run::starts_program as run_starts;
use crate::{Control, Target, env, mcp_image, publish, run};

/// As linhas guardadas por projeto (a compilação e o programa).
const MAX_LINES: usize = 4000;
/// O máximo de `max_wait`: passando do prazo do cliente (~60 s), a resposta se perde.
const MAX_WAIT: u64 = 50;

/// As ferramentas que só existem na janela da IDE.
const WINDOW_TOOLS: &[&str] = &[
    "open_code", "menu", "ide_menus", "debug", "debug_command", "debug_state", "debug_variables", "debug_frame", "breakpoint", "breakpoint_condition",
];

/// As que respondem sem projeto aberto.
const FREE_TOOLS: &[&str] = &["class_info", "list_classes", "component_docs", "search_icons", "targets", "status", "task_status"];

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Uma resposta de texto do MCP.
pub fn text(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}

/// O valor de uma ferramenta como resposta do MCP (o JSON vai compacto, como o da IDE).
fn answer(result: Result<Value, String>) -> Value {
    match result {
        Ok(Value::String(s)) => text(s, false),
        Ok(v) => text(v.to_string(), false),
        Err(e) => text(e, true),
    }
}

/// A ferramenta precisa da janela da IDE.
pub fn needs_window(name: &str) -> bool {
    WINDOW_TOOLS.contains(&name) || name.starts_with("editor_") || name.starts_with("dialog_")
}

// ---------------------------------------------------------------------------
// Compilar, executar, publicar e testar, cada um numa thread

/// Uma linha das mensagens.
struct Line {
    run: u32,
    /// `build` ou `program`, e `info`, `warning` ou `error`, como o `output` da IDE.
    source: &'static str,
    level: &'static str,
    text: String,
}

/// O que terminou.
enum Outcome {
    Message(Result<String, String>),
    Tests(Result<TestReport, String>),
}

#[derive(Default)]
struct Progress {
    /// O app abriu: a compilação acabou.
    running: bool,
    outcome: Option<Outcome>,
}

/// Um trabalho em andamento (ou o último).
struct Work {
    tool: String,
    title: String,
    control: Arc<Control>,
    progress: Arc<Mutex<Progress>>,
}

impl Work {
    fn finished(&self) -> bool {
        self.progress.lock().is_ok_and(|p| p.outcome.is_some())
    }

    fn running(&self) -> bool {
        self.progress.lock().is_ok_and(|p| p.running && p.outcome.is_none())
    }
}

/// Os trabalhos vivos deste processo, para parar todos quando a ponte sai.
static ALIVE: Mutex<Vec<Weak<Control>>> = Mutex::new(Vec::new());

/// Para as compilações e os apps que esta ponte abriu (o cliente fechou a conversa).
pub fn stop_all() {
    if let Ok(mut alive) = ALIVE.lock() {
        alive.drain(..).filter_map(|c| c.upgrade()).for_each(|c| c.cancel());
    }
}

type Lines = Arc<Mutex<VecDeque<Line>>>;

/// Guarda o andamento nas mensagens; o passo que já é o programa abrindo marca `running`.
fn log(lines: &Lines, progress: &Mutex<Progress>, run: u32, event: Event) {
    let (source, level, text) = match event {
        Event::Progress { .. } => return,
        Event::Step(step) => {
            if run_starts(&step) {
                if let Ok(mut p) = progress.lock() {
                    p.running = true;
                }
            }
            ("build", "info", format!("▶ {step}"))
        }
        Event::Line(text, LineKind::Tool) => {
            let lower = text.to_lowercase();
            ("build", if lower.starts_with("error") || lower.contains("erro:") { "error" } else { "info" }, text)
        }
        Event::Line(text, LineKind::Program) => ("program", "info", text),
        Event::Line(text, LineKind::ProgramError) => {
            let above = lines.lock().ok().and_then(|l| l.back().filter(|l| l.level == "error").map(|l| l.text.clone()));
            ("program", if crate::crash::is_crash_line(text.trim_start(), above.as_deref()) { "error" } else { "info" }, text)
        }
        Event::Diagnostic(d) => {
            let level = match d.level {
                Level::Error => "error",
                Level::Warning => "warning",
                Level::Note => "info",
            };
            // O texto inteiro do compilador, com o trecho do código e o lugar.
            ("build", level, if d.rendered.is_empty() { d.message } else { d.rendered })
        }
    };
    push(lines, Line { run, source, level, text });
}

fn push(lines: &Lines, line: Line) {
    if let Ok(mut l) = lines.lock() {
        l.push_back(line);
        while l.len() > MAX_LINES {
            l.pop_front();
        }
    }
}

/// O [`build::build`] com os eventos nas mensagens (com as classes do designer, para a conferência).
fn compile(project: &Project, options: &build::Options, control: &Control, sink: &mut dyn FnMut(Event)) -> Result<String, String> {
    let mut ui = aylis_designer::document::new_document_ui(false);
    ui.set_design_mode(false);
    build::build(project, options, Some(&mut ui), control, &mut |e| match e {
        BuildEvent::Event(e) => sink(e),
        BuildEvent::Issues(issues) => {
            for i in issues {
                let place = [i.form.as_str(), i.component.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(".");
                let message = if place.is_empty() { i.message } else { format!("{place}: {}", i.message) };
                sink(Event::Diagnostic(crate::process::Diagnostic { level: if i.error { Level::Error } else { Level::Warning }, message, code: None, location: None, rendered: String::new() }));
            }
        }
        BuildEvent::Generated | BuildEvent::Built(_) => {}
    })
}

/// O ambiente da plataforma, antes de compilar para ela.
fn require(target: Target) -> Result<(), String> {
    let targets = [target];
    let mut request = env::Request::new(&targets);
    request.live = false;
    request.recheck_missing = true;
    let checks = env::check_with(&request, &|_, _| {});
    if env::ready(&checks, target) {
        return Ok(());
    }
    let missing: Vec<String> = env::missing(&checks, target).iter().map(|c| c.name.clone()).collect();
    Err(format!("o ambiente não está pronto para {}: falta {} (aylis-tool check mostra como instalar)", target.name(), missing.join(", ")))
}

// ---------------------------------------------------------------------------
// O projeto aberto sem a IDE

/// Um projeto em que a conversa trabalha direto no disco.
struct Session {
    project: Project,
    /// A marca do `.aylisproj` lido: mudou, relê.
    stamp: Option<FileStamp>,
    /// Os forms já abertos (cada um com o seu desfazer) e o ativo (pelo arquivo).
    docs: Vec<Document>,
    active: Option<PathBuf>,
    target: Target,
    work: Option<Work>,
    lines: Lines,
    run: u32,
    dev: Option<Arc<DevServer>>,
    /// A janela da pergunta "Confiar neste projeto?", aberta uma vez.
    trust_window: Option<std::process::Child>,
}

impl Session {
    fn open(path: &Path) -> Result<Session, String> {
        let path = std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let project = Project::open(&path)?;
        Ok(Session {
            stamp: FileStamp::read(&path),
            project,
            docs: Vec::new(),
            active: None,
            target: Target::Desktop,
            work: None,
            lines: Lines::default(),
            run: 0,
            dev: None,
            trust_window: None,
        })
    }

    /// Relê o que mudou no disco desde a última chamada: o projeto e os forms abertos.
    fn refresh(&mut self) -> Result<(), String> {
        let now = FileStamp::read(&self.project.path);
        if now.is_some() && now != self.stamp {
            self.project = Project::open(&self.project.path)?;
            self.stamp = now;
        }
        // O form mudado por fora abre de novo na próxima vez que for usado (o desfazer dele não vale
        // mais: voltaria por cima do que o outro programa fez).
        self.docs.retain(|d| d.path.as_ref().is_some_and(|p| FileStamp::read(p).is_some_and(|s| Some(s) == d.disk)));
        Ok(())
    }

    fn save_project(&mut self) -> Result<(), String> {
        self.project.save()?;
        self.stamp = FileStamp::read(&self.project.path);
        Ok(())
    }

    /// Abre o form `name` (ou a `variant` dele) e o deixa ativo.
    fn open_form(&mut self, name: &str, variant: Option<&str>) -> Result<&mut Document, String> {
        let entry = self.project.form(name).ok_or_else(|| format!("o projeto não tem o form '{name}'"))?;
        let path = self.project.file(&variant.map_or_else(|| entry.file.clone(), |v| aylis_project::variant_file(&entry.file, v)));
        let i = match self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
            Some(i) => i,
            None => {
                let name = entry.name.clone();
                self.docs.push(aylis_designer::project::project_document(&self.project, &name, variant)?);
                self.docs.len() - 1
            }
        };
        self.active = Some(path);
        Ok(&mut self.docs[i])
    }

    /// O índice do form ativo; sem um, abre o principal.
    fn active(&mut self) -> Result<usize, String> {
        if let Some(path) = self.active.clone() {
            if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
                return Ok(i);
            }
            // Mudou no disco: abre de novo o mesmo.
            let found = self.project.forms.iter().find_map(|f| {
                if self.project.file(&f.file) == path {
                    return Some((f.name.clone(), None));
                }
                self.project.variants_of(&f.name).into_iter().find(|v| self.project.file(&aylis_project::variant_file(&f.file, v)) == path).map(|v| (f.name.clone(), Some(v)))
            });
            self.active = None;
            if let Some((name, variant)) = found {
                self.open_form(&name, variant.as_deref())?;
                return self.active();
            }
        }
        let main = self.project.main_form.clone();
        if main.is_empty() {
            return Err("o projeto não tem forms: crie um com new_form".into());
        }
        self.open_form(&main, None)?;
        self.docs.iter().position(|d| d.path == self.active).ok_or_else(|| "não consegui abrir o form principal".to_string())
    }

    /// Grava o form `i` se mudou, com o que o Salvar da IDE faz junto: o nome dele no projeto, os
    /// ícones e as animações que ele cita, e o conteúdo novo nos frames dos outros.
    fn save_form(&mut self, i: usize) -> Result<(), String> {
        if !self.docs[i].modified {
            return Ok(());
        }
        let path = self.docs[i].path.clone().ok_or("o form não tem arquivo")?;
        self.docs[i].save_to(&path)?;
        self.docs[i].disk = FileStamp::read(&path);
        let name = self.docs[i].form_name();
        let old = self.project.forms.iter().find(|f| self.project.file(&f.file) == path).map(|f| f.name.clone());
        if let Some(old) = old.filter(|old| *old != name) {
            self.project.rename_form(&old, &name);
        }
        self.project.refresh_form(&name);
        self.save_project()?;
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        codegen::add_assets_cited_in(&self.project, &written)?;
        if self.docs[i].is_data_module() {
            // Quem usa este DataModule tem uma cópia dele: abre de novo quando for usado.
            self.docs.retain(|d| d.path.as_ref() == Some(&path));
        } else {
            self.docs.iter_mut().for_each(Document::refresh_frames);
        }
        self.reload("form", &name, &path);
        Ok(())
    }

    /// Hot reload no app aberto fora do desktop (no desktop ele lê o disco sozinho).
    fn reload(&self, kind: &str, name: &str, path: &Path) {
        if matches!(self.target, Target::Desktop | Target::Linux | Target::WindowsArm64) {
            return;
        }
        if let (Some(dev), Ok(text)) = (self.dev.as_ref().filter(|d| d.connected()), std::fs::read_to_string(path)) {
            let _ = dev.reload(kind, name, &text);
        }
    }

    /// Uma ferramenta do form ativo: roda e grava.
    fn form_tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let i = self.active()?;
        let result = agent::form_tool(&mut self.docs[i], Some(&self.project), name, args).unwrap_or_else(|| Err(format!("ferramenta desconhecida: {name}")));
        // Também com erro no meio (duas propriedades, a segunda recusada): a memória e o disco iguais.
        self.save_form(i)?;
        result
    }

    /// O nome de um componente ou do form: muda no form, nas referências dos outros forms e no projeto.
    /// As do código voltam para o agente trocar: sem o servidor de linguagem da IDE, a mesma palavra
    /// noutro escopo ou num comentário iria junto.
    fn rename(&mut self, args: &Value) -> Result<Value, String> {
        use aylis_designer::rename::{Renamed, options, plan};
        let i = self.active()?;
        let doc = &mut self.docs[i];
        let wanted = arg(args, "component");
        let id = if wanted.is_empty() { doc.root } else { doc.ui.find_in(doc.root, wanted).ok_or_else(|| format!("o form aberto não tem o componente '{wanted}'"))? };
        let kind = if id == doc.root { Renamed::Form } else { Renamed::Component };
        let old = doc.ui.name(id).unwrap_or_default().to_string();
        let new = arg(args, "value").to_string();
        if old == new {
            return Ok(Value::String("name alterado".into()));
        }
        doc.begin_change();
        if let Err(e) = doc.rename_component(id, &new) {
            doc.undo();
            doc.modified = false;
            return Err(e);
        }
        let form = doc.form_name();
        let active = self.active.clone();
        self.save_form(i)?;
        let found = plan(&self.project, &form, kind, &old)?;
        let mut changed = 0;
        for hit in &found.forms {
            let (value, _) = options(kind, &old).replace_all(&hit.value, &new)?;
            self.open_form(&hit.form, None)?;
            let i = self.active()?;
            let doc = &mut self.docs[i];
            let id = if doc.ui.name(doc.root) == Some(hit.component.as_str()) { Some(doc.root) } else { doc.ui.find_in(doc.root, &hit.component) };
            if let Some(id) = id {
                doc.set_prop(id, &hit.property, &Value::String(value))?;
                changed += 1;
                self.save_form(i)?;
            }
        }
        self.active = active;
        let dir = self.project.dir();
        let places: Vec<Value> = found.text.iter().map(|h| json!({ "file": h.file.strip_prefix(&dir).unwrap_or(&h.file).to_string_lossy().replace('\\', "/"), "line": h.line + 1, "text": h.text.trim() })).collect();
        let mut out = json!({ "name": new, "other_forms": changed, "code": places });
        if !places.is_empty() {
            out["note"] = json!(format!("troque {old} por {new} nestes lugares do código com edit_code (confira cada um: a busca é por texto)"));
        }
        Ok(out)
    }

    /// O fonte de `read_code`/`edit_code`: `file`, ou o código do form `form` (vazio: o ativo).
    fn code_target(&mut self, args: &Value) -> Result<PathBuf, String> {
        if !arg(args, "file").is_empty() {
            return code::source_file(Some(&self.project), arg(args, "file"));
        }
        let form = match arg(args, "form") {
            "" => {
                let i = self.active()?;
                self.docs[i].form_name()
            }
            form => form.to_string(),
        };
        codegen::form_source(&self.project, &form).ok_or_else(|| format!("o form {form} não tem código"))
    }

    fn edit_code(&mut self, args: &Value) -> Result<Value, String> {
        let wanted = arg(args, "file");
        if arg(args, "old").is_empty() && !wanted.is_empty() && code::source_file(Some(&self.project), wanted).is_err() {
            let file = project_tools::new_source(&self.project, wanted, arg(args, "new"))?;
            return Ok(json!({ "file": file.display().to_string(), "created": true, "note": "criado; declare o mod dele (no lib.rs ou no módulo pai) com edit_code" }));
        }
        let file = self.code_target(args)?;
        code::refuse_form_file(&file)?;
        if code::is_generated(&file) {
            return Err(code::generated_refusal(&file));
        }
        let whole = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let (edits, line) = code::plan_edit(&whole, arg(args, "old"), arg(args, "new"), flag(args, "all"))?;
        std::fs::write(&file, code::apply_edits(&whole, &edits)).map_err(|e| format!("não consegui gravar {}: {e}", file.display()))?;
        Ok(json!({ "file": file.display().to_string(), "replaced": edits.len(), "line": line, "saved": true }))
    }

    fn new_form(&mut self, args: &Value) -> Result<Value, String> {
        let form = arg(args, "name");
        let (folder, file) = (arg(args, "folder"), arg(args, "file"));
        if !folder.is_empty() && !file.is_empty() {
            return Err("use `folder` (a subpasta de forms/) ou `file` (o arquivo inteiro), não os dois".into());
        }
        let mut created = project_tools::create_form(&mut self.project, form, flag(args, "data_module"), folder)?;
        if !file.is_empty() {
            project_tools::move_form(&mut self.project, form, file)?;
            created = self.project.form(form).map(|f| f.file.clone()).unwrap_or_default();
        }
        self.stamp = FileStamp::read(&self.project.path);
        self.open_form(form, None)?;
        Ok(Value::String(format!("form {form} criado e aberto ({created})")))
    }

    fn new_frame(&mut self, args: &Value) -> Result<Value, String> {
        let (name, host) = (arg(args, "name"), arg(args, "host"));
        if !host.is_empty() && self.project.form(host).is_none() {
            return Err(format!("o projeto não tem o form '{host}' (o `host`, onde o Frame vai)"));
        }
        let file = project_tools::create_form(&mut self.project, name, false, arg(args, "folder"))?;
        self.stamp = FileStamp::read(&self.project.path);
        agent::frame_form(self.open_form(name, None)?, args)?;
        let i = self.active()?;
        self.save_form(i)?;
        if host.is_empty() {
            return Ok(json!({ "form": name, "file": file, "note": "o form do frame está aberto: ponha os componentes nele. Para mostrar num form, um Frame com `form` igual a este nome (ou `host` no new_frame)." }));
        }
        let frame = agent::add_frame(self.open_form(host, None)?, name, args);
        let i = self.active()?;
        self.save_form(i)?;
        let frame = frame?;
        Ok(json!({ "form": name, "file": file, "host": host, "frame": frame, "note": format!("os dois forms foram gravados; o {host} está aberto com o Frame {frame}") }))
    }

    fn set_theme(&mut self, args: &Value) -> Result<Value, String> {
        let change = project_tools::set_theme(&mut self.project, args)?;
        self.stamp = FileStamp::read(&self.project.path);
        // Os forms abertos foram lidos com o tema de antes.
        self.docs.clear();
        self.reload("theme", "", &self.project.file(&change.file));
        Ok(json!({ "file": change.file, "created": change.created, "changed": format!("{}.{}", arg(args, "section"), arg(args, "key")) }))
    }

    fn set_app_icon(&mut self, args: &Value) -> Result<Value, String> {
        let file = project_tools::icon_file(&self.project, arg(args, "image"))?;
        let warnings = crate::icons::set_app_icon(&mut self.project, &file, arg(args, "background"))?;
        self.stamp = FileStamp::read(&self.project.path);
        Ok(json!({ "icon": self.project.publish.icon, "warnings": warnings, "note": "o .ico do Windows já foi gerado; as outras plataformas saem ao publicar" }))
    }

    /// O alvo pedido (vazio: o escolhido).
    fn target_of(&self, name: &str) -> Result<Target, String> {
        if name.is_empty() {
            return Ok(self.target);
        }
        Target::parse(name)
    }

    /// As ferramentas que respondem na hora.
    fn tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "project_info" => {
                let i = self.active();
                let open = i.ok().map(|i| &self.docs[i]).map(|d| json!({ "form": d.form_name(), "file": d.path.as_ref().map(|p| p.display().to_string()), "modified": false }));
                Ok(json!({ "project": self.project.name, "dir": self.project.dir().display().to_string(), "forms": project_tools::forms(&self.project), "open": open, "ide": false }))
            }
            "open_form" => {
                let doc = self.open_form(arg(args, "name"), Some(arg(args, "variant")).filter(|v| !v.is_empty()))?;
                let warnings = if doc.load_warnings.is_empty() { String::new() } else { format!("; avisos: {}", doc.load_warnings.join("; ")) };
                Ok(Value::String(format!("aberto: {}{warnings}", doc.title())))
            }
            "set_property" if arg(args, "property") == "name" => self.rename(args),
            "select" => {
                let i = self.active()?;
                let doc = &mut self.docs[i];
                let names: Vec<&str> = args.get("components").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                let found = names.iter().map(|n| if n.is_empty() { Ok(doc.root) } else { doc.ui.find_in(doc.root, n).ok_or_else(|| format!("o form aberto não tem o componente '{n}'")) }).collect::<Result<Vec<_>, _>>()?;
                doc.select_many(found);
                Ok(Value::String(format!("{} selecionado(s)", names.len())))
            }
            "save" => Ok(Value::String("nada a salvar: sem a IDE, cada mudança já é gravada".into())),
            "resolve_conflict" => Ok(Value::String("sem conflito: sem a IDE, nada fica na memória sem gravar".into())),
            "generate_code" => {
                let files = codegen::generate(&self.project)?;
                Ok(project_tools::generated(&self.project, &files, self.target == Target::Web))
            }
            "check" => {
                let web = self.target_of(arg(args, "target"))? == Target::Web;
                Ok(project_tools::check(&self.project, web))
            }
            "read_code" => {
                let file = self.code_target(args)?;
                let source = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                Ok(code::read_reply(&file, source, false, args))
            }
            "edit_code" => self.edit_code(args),
            "sources" => Ok(project_tools::sources(&self.project)),
            "usages" => project_tools::usages(&self.project, args, &Default::default()),
            "new_form" => self.new_form(args),
            "new_frame" => self.new_frame(args),
            "move_form" => {
                let form = arg(args, "name");
                let path = project_tools::move_form(&mut self.project, form, arg(args, "file"))?;
                self.stamp = FileStamp::read(&self.project.path);
                self.docs.clear();
                self.active = Some(path.clone());
                Ok(Value::String(format!("{form} agora em {}", path.display())))
            }
            "remove_form" => {
                let form = arg(args, "name");
                self.project.remove_form(form)?;
                self.save_project()?;
                self.docs.retain(|d| !d.form_name().eq_ignore_ascii_case(form));
                self.active = None;
                Ok(Value::String(format!("form {form} removido do projeto")))
            }
            "set_main_form" => {
                project_tools::set_main_form(&mut self.project, arg(args, "name"))?;
                self.stamp = FileStamp::read(&self.project.path);
                Ok(Value::String(format!("{} é o form principal", arg(args, "name"))))
            }
            "project_settings" => project_tools::settings(&self.project),
            "set_project_setting" => {
                let key = arg(args, "key");
                if key.starts_with("ide.") {
                    return Err(format!("{key} é uma opção da IDE, e esta conversa trabalha sem ela (open_project com `ide: true` a abre)"));
                }
                self.project = project_tools::with_setting(&self.project, key, args.get("value").unwrap_or(&Value::Null))?;
                self.stamp = FileStamp::read(&self.project.path);
                // O tema, o aparelho e as cores do projeto valem nos forms abertos.
                self.docs.clear();
                Ok(Value::String(format!("{key} alterado e salvo")))
            }
            "get_theme" => project_tools::get_theme(&self.project, args),
            "set_theme" => self.set_theme(args),
            "translations" => project_tools::translations(&self.project, args),
            "set_translations" => project_tools::set_translations(&self.project, args),
            "set_app_icon" => self.set_app_icon(args),
            "targets" => Ok(targets(self.target)),
            "set_target" => {
                self.target = self.target_of(arg(args, "target"))?;
                Ok(Value::String(format!("alvo: {}", self.target.name())))
            }
            "output" => self.output(args),
            "status" => Ok(json!({ "status": self.status(), "version": env!("CARGO_PKG_VERSION"), "ide": false })),
            "recording" => aylis_designer::recordings::tool(args, Some(&self.project)),
            "profile" => {
                let dev = self.app()?;
                crate::profile_data::tool(args, |app, command| dev.call_app(app, command))
            }
            "coverage" => {
                self.collect_coverage()?;
                crate::line_coverage::tool(&self.project, args)
            }
            _ => match agent::catalog_tool(name, args) {
                Some(result) => result,
                None => self.form_tool(name, args),
            },
        }
    }

    fn status(&self) -> String {
        match &self.work {
            Some(w) if w.running() => format!("{}: o app está rodando", w.title),
            Some(w) if !w.finished() => format!("{}…", w.title),
            _ => "pronto (sem a IDE: cada mudança já é gravada)".into(),
        }
    }

    // -- compilar e executar --

    /// O projeto não é confiável: abre a pergunta para o usuário, uma por vez, e diz ao agente o que
    /// fazer. Recusada, não abre de novo: quem mudar de ideia confia pela IDE.
    fn ask_trust(&mut self) -> String {
        let waiting = "abri uma janela com a pergunta \"Confiar neste projeto?\": peça ao usuário para responder nela (o MCP não confirma) e chame de novo";
        let state = match &mut self.trust_window {
            None => match crate::mcp::open_trust_window(&self.project.path) {
                Ok(child) => {
                    self.trust_window = Some(child);
                    waiting.to_string()
                }
                Err(e) => format!("não deu para abrir a janela da pergunta: {e}"),
            },
            Some(child) => match child.try_wait() {
                Ok(None) => waiting.replace("abri uma janela", "está aberta uma janela"),
                _ => "o usuário já viu a janela da pergunta e não confiou: não insista".into(),
            },
        };
        format!("{} Agora: {state}.", crate::trust::RESTRICTED)
    }

    /// Começa um trabalho numa thread (um por vez).
    fn start(&mut self, tool: &str, title: String, work: impl FnOnce(&Project, &Control, &mut dyn FnMut(Event)) -> Outcome + Send + 'static) -> Result<(), String> {
        if !crate::trust::is_trusted(&self.project.dir()) {
            return Err(self.ask_trust());
        }
        if let Some(w) = self.work.as_ref().filter(|w| !w.finished()) {
            return Err(format!("já há um trabalho em andamento ({}): espere com build_wait ou pare com stop", w.title));
        }
        self.run += 1;
        let (control, progress, lines, project, run) = (Control::new(), Arc::new(Mutex::new(Progress::default())), self.lines.clone(), self.project.clone(), self.run);
        if let Ok(mut alive) = ALIVE.lock() {
            alive.retain(|c| c.strong_count() > 0);
            alive.push(Arc::downgrade(&control));
        }
        self.work = Some(Work { tool: tool.to_string(), title, control: control.clone(), progress: progress.clone() });
        std::thread::Builder::new()
            .name("aylis-mcp-work".into())
            .spawn(move || {
                let outcome = work(&project, &control, &mut |e| log(&lines, &progress, run, e));
                if let Outcome::Message(result) = &outcome {
                    let (level, text) = match result {
                        Ok(m) => ("info", m.clone()),
                        Err(e) => ("error", e.clone()),
                    };
                    push(&lines, Line { run, source: "build", level, text });
                }
                if let Ok(mut p) = progress.lock() {
                    p.outcome = Some(outcome);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn start_build(&mut self, args: &Value) -> Result<(), String> {
        let mut options = build::Options::new(Target::Desktop);
        options.release = flag(args, "release");
        self.start("build", format!("Compilando {}", self.project.name), move |project, control, sink| Outcome::Message(compile(project, &options, control, sink)))
    }

    fn start_run(&mut self, args: &Value) -> Result<(), String> {
        let target = self.target;
        if flag(args, "coverage") && target != Target::Desktop {
            return Err("a cobertura por linha roda só no desktop (set_target)".into());
        }
        if crate::trust::is_trusted(&self.project.dir()) {
            self.dev = Some(dev_server::for_project(self.dev.take(), &self.project)?);
        }
        let mut options = run::Options::new(target);
        options.release = flag(args, "release");
        options.coverage = flag(args, "coverage");
        // A porta que o canal abriu, quando não é a do projeto (uma IDE aberta ocupa a padrão).
        options.dev_port = self.dev.as_ref().map(|d| d.port()).filter(|p| crate::devkeys::address(&self.project).rsplit(':').next() != Some(&p.to_string()));
        self.start("run", format!("Executando {} — {}", self.project.name, target.name()), move |project, control, sink| {
            Outcome::Message((|| {
                let mut verify = build::Options::new(target);
                verify.compile = false;
                compile(project, &verify, control, sink)?;
                require(target)?;
                run::run(project, &options, control, sink)
            })())
        })
    }

    fn start_publish(&mut self, args: &Value) -> Result<(), String> {
        let target = self.target_of(arg(args, "target"))?;
        let mut options = publish::Options::new(target);
        options.out_dir = Some(arg(args, "out_dir")).filter(|d| !d.is_empty()).map(PathBuf::from);
        options.android_bundle = flag(args, "bundle");
        options.installer = flag(args, "installer");
        options.abis = args.get("abis").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        options.unsigned = args.get("sign").and_then(Value::as_bool) == Some(false);
        // A senha da chave não passa pelo MCP: vem do ambiente, ou sai com a de depuração.
        options.signing = publish::Signing::from_env(&self.project);
        self.start("publish", format!("Publicando {} — {}", self.project.app_name(), target.name()), move |project, control, sink| {
            Outcome::Message((|| {
                let mut verify = build::Options::new(target);
                verify.generate = false;
                verify.compile = false;
                compile(project, &verify, control, sink)?;
                require(target)?;
                let published = publish::publish(project, &options, control, sink)?;
                Ok(format!("Publicação concluída: {}", published.main.display()))
            })())
        })
    }

    fn start_tests(&mut self) -> Result<(), String> {
        self.start("test", format!("Testando {}", self.project.name), |project, control, sink| {
            Outcome::Tests(codegen::generate(project).and_then(|_| project_tests::run(project, control, sink)))
        })
    }

    /// Para o trabalho (ou o app) e espera terminar, até 15 s.
    fn stop(&mut self) -> Result<(), String> {
        let Some(work) = &self.work else { return Ok(()) };
        if work.finished() {
            return Ok(());
        }
        work.control.cancel();
        let deadline = Instant::now() + Duration::from_secs(15);
        while !work.finished() {
            if Instant::now() >= deadline {
                return Err("ainda parando depois de 15 s (status diz quando terminar)".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    /// Espera o trabalho terminar (ou o app abrir) até `max_wait` e responde como a IDE. `beat` roda a
    /// cada volta (o andamento para o cliente).
    fn wait(&mut self, args: &Value, beat: &mut dyn FnMut()) -> Value {
        let seconds = args.get("max_wait").and_then(Value::as_u64).unwrap_or(45).clamp(1, MAX_WAIT);
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let Some(work) = &self.work else { return text("nada foi compilado nesta conversa", true) };
        while !work.finished() && !work.running() {
            if Instant::now() >= deadline {
                let what = if work.tool == "test" { "running" } else { "compiling" };
                let next = if work.tool == "test" { "test" } else { "build_wait" };
                return text(json!({ what: true, "note": format!("ainda trabalhando depois de {seconds} s: chame {next} para esperar mais (não começa de novo)") }).to_string(), false);
            }
            beat();
            std::thread::sleep(Duration::from_millis(200));
        }
        if work.running() {
            // Um pânico na inicialização: o app abre e fecha logo em seguida.
            let settle = Instant::now() + Duration::from_secs(2);
            while Instant::now() < settle && !work.finished() {
                std::thread::sleep(Duration::from_millis(100));
            }
            if !work.finished() {
                return text(json!({ "compiled": true, "running": true, "note": "o app está rodando (app_command fala com ele)" }).to_string(), false);
            }
        }
        self.summary()
    }

    /// O resultado do último trabalho.
    fn summary(&self) -> Value {
        let Some(work) = &self.work else { return text("nada foi compilado nesta conversa", true) };
        let Ok(progress) = work.progress.lock() else { return text("o trabalho falhou", true) };
        match &progress.outcome {
            Some(Outcome::Tests(Ok(report))) => text(project_tests::report_json(report).to_string(), !report.success),
            Some(Outcome::Tests(Err(e))) => text(e.clone(), true),
            Some(Outcome::Message(result)) => {
                let lines = self.lines.lock();
                let mine: Vec<&Line> = lines.iter().flat_map(|l| l.iter()).filter(|l| l.run == self.run).collect();
                let errors: Vec<&str> = mine.iter().filter(|l| l.level == "error").take(40).map(|l| l.text.as_str()).collect();
                let last: Vec<&str> = mine[mine.len().saturating_sub(15)..].iter().map(|l| l.text.as_str()).collect();
                let (ok, status) = match result {
                    Ok(m) => (true, m),
                    Err(e) => (false, e),
                };
                let mut out = json!({ "compiled": ok || progress.running, "status": status, "errors": errors, "last_lines": last });
                if work.tool == "run" && progress.running {
                    out["note"] = json!("o app já fechou (veja as últimas linhas)");
                }
                text(out.to_string(), !ok)
            }
            None => text("ainda em andamento", false),
        }
    }

    fn output(&self, args: &Value) -> Result<Value, String> {
        let n = args.get("lines").and_then(Value::as_u64).unwrap_or(50) as usize;
        let source = match arg(args, "source") {
            "" | "all" => None,
            s @ ("build" | "program") => Some(s),
            other => return Err(format!("`source` é all, build ou program (recebido \"{other}\")")),
        };
        let levels: &[&str] = match arg(args, "level") {
            "" | "all" => &[],
            "warning" => &["warning", "error"],
            "error" => &["error"],
            other => return Err(format!("`level` é all, warning ou error (recebido \"{other}\")")),
        };
        // O rastro de eventos do app vem pelo canal.
        for line in self.dev.as_ref().map(|d| d.take_traces()).unwrap_or_default() {
            push(&self.lines, Line { run: self.run, source: "program", level: "info", text: line });
        }
        let previous = flag(args, "previous");
        let lines = self.lines.lock().map_err(|_| "mensagens ocupadas")?;
        let picked: Vec<&Line> = lines.iter().filter(|l| (previous || l.run == self.run) && source.is_none_or(|s| l.source == s) && (levels.is_empty() || levels.contains(&l.level))).collect();
        let shown: Vec<Value> = picked[picked.len().saturating_sub(n)..]
            .iter()
            .map(|l| {
                let mut v = json!({ "source": l.source, "level": l.level, "text": l.text });
                if previous {
                    v["run"] = json!(l.run);
                }
                v
            })
            .collect();
        Ok(json!({ "lines": shown, "matching": picked.len(), "run": self.run }))
    }

    // -- o app em execução e as imagens --

    /// O canal com o app aberto. Ele leva um instante para conectar depois de abrir.
    fn app(&self) -> Result<Arc<DevServer>, String> {
        let none = || "nenhum app em execução conectado (use run e espere abrir; o projeto precisa da feature `dev`)".to_string();
        let dev = self.dev.clone().ok_or_else(none)?;
        let wait = if self.work.as_ref().is_some_and(Work::running) { 10 } else { 0 };
        if dev.wait(Duration::from_secs(wait)) { Ok(dev) } else { Err(none()) }
    }

    fn app_command(&self, args: &Value) -> Value {
        let command = args.get("command").cloned().unwrap_or(Value::Null);
        if command["cmd"] == "help" {
            return text(crate::mcp::APP_COMMAND_HELP, false);
        }
        let dev = match self.app() {
            Ok(dev) => dev,
            Err(e) => return text(e, true),
        };
        if command["cmd"] == "apps" {
            return text(json!({ "apps": dev.apps_json() }).to_string(), false);
        }
        let snapshot = command["cmd"] == "snapshot";
        match dev.call_app(args.get("app"), command) {
            Ok(Value::String(png)) if snapshot => json!({ "content": [{ "type": "image", "data": png, "mimeType": "image/png" }], "isError": false }),
            Ok(v) => text(v.to_string(), false),
            Err(e) => text(e, true),
        }
    }

    /// Os handlers que o app avisou ter rodado, para o `coverage`.
    fn collect_coverage(&self) -> Result<(), String> {
        let ran = self.dev.as_ref().map(|d| d.take_handlers()).unwrap_or_default();
        if !ran.is_empty() {
            aylis_project::coverage::record(&self.project, &ran)?;
        }
        Ok(())
    }

    /// A foto de um form (`form` vazio: o ativo) ou, com `source: "app"`, da janela do app.
    fn picture(&mut self, args: &Value) -> Result<(String, Vec<u8>), String> {
        let form = arg(args, "form");
        if arg(args, "source") == "app" {
            let mut command = json!({ "cmd": "snapshot" });
            if !form.is_empty() {
                command["form"] = json!(form);
            }
            let Value::String(data) = self.app()?.call(command)? else { return Err("a captura do app veio vazia".into()) };
            return Ok(("a janela do app em execução".into(), mcp_image::unbase64(&data).ok_or("a captura do app veio inválida")?));
        }
        let active = self.active.clone();
        if !form.is_empty() {
            self.open_form(form, Some(arg(args, "variant")).filter(|v| !v.is_empty()))?;
        }
        let i = self.active()?;
        // A foto de outro form não troca o ativo.
        if !form.is_empty() && active.is_some() {
            self.active = active;
        }
        let doc = &mut self.docs[i];
        Ok((format!("o form {}", doc.title()), form_png(doc)?))
    }
}

/// O form em PNG, do tamanho dele, como o designer mostra.
fn form_png(doc: &mut Document) -> Result<Vec<u8>, String> {
    let root = doc.root;
    doc.ui.layout();
    let (w, h) = doc.ui.control(root).map_or((800.0, 600.0), |c| (c.width(), c.height()));
    let background = doc.ui.theme().color("background");
    let ui = &mut doc.ui;
    aylis_skia::SkiaRenderer::new().render_png(w.ceil() as u32, h.ceil() as u32, 1.0, background, |c| ui.paint(root, c)).ok_or_else(|| "não consegui desenhar o form".to_string())
}

fn targets(selected: Target) -> Value {
    Value::Array(Target::ALL.iter().map(|t| json!({ "id": format!("{t:?}").to_lowercase(), "name": t.name(), "selected": *t == selected })).collect())
}

// ---------------------------------------------------------------------------

/// Os projetos em que esta ponte trabalha sem a IDE.
#[derive(Default)]
pub struct Direct {
    sessions: Vec<Session>,
}

impl Direct {
    /// Os `.aylisproj` abertos.
    pub fn projects(&self) -> Vec<PathBuf> {
        self.sessions.iter().map(|s| s.project.path.clone()).collect()
    }

    fn index(&self, path: &Path) -> Option<usize> {
        self.sessions.iter().position(|s| crate::instances::same_path(&s.project.path, path))
    }

    /// Abre o projeto (ou fica no já aberto).
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        if self.index(path).is_none() {
            self.sessions.push(Session::open(path)?);
        }
        Ok(())
    }

    /// Larga o projeto (uma IDE o abriu, ou `close_project`), parando o que ele rodava.
    pub fn close(&mut self, path: &Path) {
        if let Some(i) = self.index(path) {
            let mut session = self.sessions.remove(i);
            let _ = session.stop();
        }
    }

    /// Roda uma ferramenta num projeto (`None`: sem projeto) e devolve o resultado do MCP. `beat` é
    /// chamado de tempos em tempos numa espera longa.
    pub fn call(&mut self, project: Option<&Path>, name: &str, args: &Value, beat: &mut dyn FnMut()) -> Value {
        if needs_window(name) {
            return text(format!("{name} usa a janela da IDE, e esta conversa trabalha sem ela. Para usar, abra a IDE neste projeto: open_project com `ide: true`"), true);
        }
        match name {
            "open_project" => return answer(self.open(Path::new(arg(args, "path"))).map(|_| self.opened(Path::new(arg(args, "path")), &[]))),
            "new_project" => {
                let tool = std::env::current_exe().ok();
                return answer(crate::new_project::create(args, tool.as_deref()).and_then(|(project, notes)| {
                    self.open(&project.path)?;
                    Ok(self.opened(&project.path, &notes))
                }));
            }
            _ => {}
        }
        let Some(i) = project.and_then(|p| self.index(p)) else {
            if !FREE_TOOLS.contains(&name) {
                return text("abra um projeto antes (open_project)", true);
            }
            return answer(match name {
                "targets" => Ok(targets(Target::Desktop)),
                "status" => Ok(json!({ "status": "nenhum projeto aberto", "version": env!("CARGO_PKG_VERSION"), "ide": false })),
                "task_status" => Ok(Value::String("nenhuma tarefa em andamento".into())),
                _ => agent::catalog_tool(name, args).or_else(|| agent::form_tool(&mut Document::new(), None, name, args)).unwrap_or_else(|| Err(format!("ferramenta desconhecida: {name}"))),
            });
        };
        let session = &mut self.sessions[i];
        if let Err(e) = session.refresh() {
            return text(e, true);
        }
        match name {
            "close_project" => {
                let path = session.project.path.clone();
                self.close(&path);
                text("projeto fechado", false)
            }
            "rename_project" => {
                let path = session.project.path.clone();
                if !crate::trust::is_trusted(&session.project.dir()) {
                    return text(session.ask_trust(), true);
                }
                if let Err(e) = session.stop() {
                    return text(e, true);
                }
                let options = aylis_project::rename::RenameOptions { new_identifier: flag(args, "new_identifier") };
                answer(aylis_project::rename::rename(&path, arg(args, "name"), options).and_then(|report| {
                    self.sessions[i] = Session::open(&report.path)?;
                    Ok(json!({ "path": report.path.display().to_string(), "changed": report.changed, "kept": report.kept }))
                }))
            }
            "build" | "publish" => {
                let started = if name == "build" { session.start_build(args) } else { session.start_publish(args) };
                match started {
                    Err(e) => text(e, true),
                    Ok(()) if args.get("wait").and_then(Value::as_bool) == Some(false) => text("começou: build_wait espera o fim", false),
                    Ok(()) => session.wait(args, beat),
                }
            }
            // Sem depurador, os dois só executam. Com o app aberto, ele fecha antes, como na IDE.
            "run" | "run_without_debug" => match session.stop().and_then(|_| session.start_run(args)) {
                Err(e) => text(e, true),
                Ok(()) => session.wait(args, beat),
            },
            "test" => {
                let waiting = session.work.as_ref().is_some_and(|w| w.tool == "test" && !w.finished());
                match if waiting { Ok(()) } else { session.start_tests() } {
                    Err(e) => text(e, true),
                    Ok(()) => session.wait(args, beat),
                }
            }
            "build_wait" | "task_status" => session.wait(args, beat),
            "stop" => answer(session.stop().map(|_| Value::String("parado".into()))),
            "app_command" => session.app_command(args),
            "screenshot" | "designer_snapshot" => match session.picture(args) {
                Ok((title, png)) => mcp_image::image_result(&title, &png),
                Err(e) => text(e, true),
            },
            "compare_image" => match session.picture(args).and_then(|(_, png)| mcp_image::compare(arg(args, "reference"), &png)) {
                Ok((text, png)) => mcp_image::image_result(&text, &png),
                Err(e) => text(e, true),
            },
            _ => answer(session.tool(name, args)),
        }
    }

    fn opened(&self, path: &Path, notes: &[String]) -> Value {
        let project = self.index(path).map(|i| &self.sessions[i].project);
        let mut out = json!({
            "project": project.map(|p| p.name.clone()),
            "path": project.map(|p| p.path.display().to_string()),
            "ide": false,
            "note": "aberto sem a IDE: cada mudança já é gravada no projeto. Os menus, os diálogos, o editor e o depurador precisam da janela: open_project com `ide: true`",
        });
        if !notes.is_empty() {
            out["notes"] = json!(notes);
        }
        if project.is_some_and(|p| !crate::trust::is_trusted(&p.dir())) {
            out["restricted"] = json!(crate::trust::RESTRICTED);
        }
        out
    }
}
