//! As ferramentas do MCP para o que o usuário faz pelos menus do projeto: criar um frame, o
//! tema, as traduções, o ícone do app, a verificação, os testes e a foto de um form (o
//! relatório do Tabernáculo, M18 e M19). Cada uma passa pelas mesmas funções da IDE (o "Novo
//! form", a Aparência, a aba Traduções, a aba Ícone do app, a verificação do Executar), para
//! sair igual pelos dois caminhos.
use std::sync::{Arc, Mutex};

use aylis_core::Ui;
use aylis_designer::project_tools;
use serde_json::{Value, json};

use crate::app::{Ids, refresh};
use crate::document::Document;
use crate::state::Shared;

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn project_of(state: &Shared) -> Result<aylis_project::Project, String> {
    state.borrow().project.clone().ok_or_else(|| "abra um projeto antes (open_project)".to_string())
}

/// Uma ferramenta deste módulo, na thread da interface; `None`: não é daqui.
pub fn run(ui: &mut Ui, state: &Shared, ids: &Ids, name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "new_frame" => new_frame(state, args),
        "get_theme" => project_of(state).and_then(|p| project_tools::get_theme(&p, args)),
        "set_theme" => set_theme(state, args),
        "translations" => translations(state, args),
        "set_translations" => set_translations(ui, state, ids, args),
        "set_app_icon" => set_app_icon(state, args),
        "check" => check(state, args),
        "test" => prepare_tests(ui, state),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Frame

/// `new_frame`: o form do frame (como o "Novo form", na pasta pedida), com o fundo transparente
/// (o `Frame` e o `create_in` mostram o fundo de quem o põe, G05) e, com `host`, um `Frame`
/// mostrando ele naquele form. Antes eram três passos à mão (`new_form`, o `fill` e o `Frame`).
fn new_frame(state: &Shared, args: &Value) -> Result<Value, String> {
    let name = arg(args, "name");
    let host = arg(args, "host");
    let project = project_of(state)?;
    if !host.is_empty() && project.form(host).is_none() {
        return Err(format!("o projeto não tem o form '{host}' (o `host`, onde o Frame vai)"));
    }
    let file = crate::actions::create_form(state, name, false, arg(args, "folder"))?;
    aylis_designer::agent::frame_form(&mut state.borrow_mut().doc, args)?;
    crate::actions::save(state, false);
    if host.is_empty() {
        return Ok(json!({ "form": name, "file": file, "note": "o form do frame está aberto no designer: ponha os componentes nele. Para mostrar num form, um Frame com `form` igual a este nome (ou `host` no new_frame)." }));
    }
    crate::actions::open_project_form(state, host);
    let mut st = state.borrow_mut();
    if !st.doc.form_name().eq_ignore_ascii_case(host) {
        return Err(format!("não consegui abrir o form {host}: {}", st.status));
    }
    let frame = aylis_designer::agent::add_frame(&mut st.doc, name, args)?;
    Ok(json!({ "form": name, "file": file, "host": host, "frame": frame, "note": format!("o form do frame foi salvo; o {host} está aberto com o Frame {frame} (salve com save)") }))
}

// ---------------------------------------------------------------------------
// Tema

// ---------------------------------------------------------------------------
// Traduções

/// `set_theme` ([`project_tools::set_theme`]): os forms abertos passam a mostrar o tema novo, como na
/// Aparência.
fn set_theme(state: &Shared, args: &Value) -> Result<Value, String> {
    let mut project = project_of(state)?;
    let project_tools::ThemeChange { file, created, theme } = project_tools::set_theme(&mut project, args)?;
    let (section, key) = (arg(args, "section"), arg(args, "key"));
    let path = project.file(&file);
    let mut st = state.borrow_mut();
    // No Android e no navegador o app aberto não lê o disco do projeto: o tema vai pelo canal,
    // como na Aparência (no desktop ele relê o arquivo sozinho). Falhar aqui não desfaz a
    // gravação: vira um aviso na resposta.
    let app = crate::actions::push_reload(&st, "theme", "", &path).map(|r| r.map(|_| "enviado ao app aberto".to_string()).unwrap_or_else(|e| format!("não chegou ao app aberto: {e}")));
    crate::actions::show_project_theme(&mut st, &project, theme);
    st.project = Some(project);
    st.status = format!("Tema: {}.{} alterado ({})", section, key, file);
    let mut answer = json!({ "file": file, "created": created, "changed": format!("{section}.{key}") });
    if let Some(app) = app {
        answer["app"] = json!(app);
    }
    Ok(answer)
}

/// Salva antes os forms alterados (os textos saem dos arquivos), como a aba Traduções.
fn translations(state: &Shared, args: &Value) -> Result<Value, String> {
    crate::actions::save_modified_forms(state);
    project_tools::translations(&project_of(state)?, args)
}

fn set_translations(ui: &mut Ui, state: &Shared, ids: &Ids, args: &Value) -> Result<Value, String> {
    crate::actions::save_modified_forms(state);
    let out = project_tools::set_translations(&project_of(state)?, args)?;
    state.borrow_mut().status = format!("Traduções gravadas: {} (troque o idioma em Projeto → Opções)", out["file"].as_str().unwrap_or_default());
    refresh(ui, state, ids);
    Ok(out)
}

/// Salva antes os forms alterados (a verificação lê os arquivos).
fn check(state: &Shared, args: &Value) -> Result<Value, String> {
    crate::actions::save_modified_forms(state);
    let project = project_of(state)?;
    let web = match arg(args, "target") {
        "" => state.borrow().run_target == aylis_tools::Target::Web,
        t => t.eq_ignore_ascii_case("web"),
    };
    Ok(project_tools::check(&project, web))
}

// ---------------------------------------------------------------------------
// Ícone do app

/// `set_app_icon`: a imagem do ícone (como a aba Ícone do app): relativa ao projeto, ou um
/// caminho de fora, que é copiado para `assets/images`.
fn set_app_icon(state: &Shared, args: &Value) -> Result<Value, String> {
    let mut project = project_of(state)?;
    let file = project_tools::icon_file(&project, arg(args, "image"))?;
    let warnings = aylis_tools::icons::set_app_icon(&mut project, &file, arg(args, "background"))?;
    let icon = project.publish.icon.clone();
    let mut st = state.borrow_mut();
    st.status = format!("Ícone do app: {} (gerado para cada plataforma ao publicar)", icon);
    st.project = Some(project);
    Ok(json!({ "icon": icon, "warnings": warnings, "note": "o .ico do Windows já foi gerado; as outras plataformas saem ao publicar" }))
}

// ---------------------------------------------------------------------------
// Verificação

// ---------------------------------------------------------------------------
// Testes

/// A rodada de testes em andamento (uma por vez): o projeto e o resultado, quando sair.
struct TestRun {
    project: std::path::PathBuf,
    result: Arc<Mutex<Option<Result<aylis_tools::project_tests::TestReport, String>>>>,
}

static TESTS: Mutex<Option<TestRun>> = Mutex::new(None);

/// Há uma rodada de testes em andamento.
pub fn tests_running() -> bool {
    TESTS.lock().is_ok_and(|t| t.is_some())
}

/// O `test` na thread da interface: recusa no modo restrito (o MCP não confirma confiança) e,
/// sem rodada em andamento, salva os fontes e gera o código, como o Compilar.
fn prepare_tests(ui: &mut Ui, state: &Shared) -> Result<Value, String> {
    crate::mcp::restricted(state)?;
    project_of(state)?;
    if tests_running() {
        return Ok(Value::String("os testes já estão rodando".into()));
    }
    crate::codewindow::save_all(ui);
    crate::actions::generate_code(ui, state)?;
    Ok(Value::Null)
}

/// Começa os testes do projeto (ou, com uma rodada em andamento, fica nela) e espera até
/// `seconds`. `None`: ainda rodando (a próxima chamada espera a mesma rodada).
pub fn wait_tests(project: aylis_project::Project, seconds: u64) -> Option<Result<aylis_tools::project_tests::TestReport, String>> {
    let result = {
        let mut slot = TESTS.lock().ok()?;
        match slot.as_ref() {
            Some(run) => run.result.clone(),
            None => {
                let result: Arc<Mutex<Option<_>>> = Arc::default();
                let out = result.clone();
                let project_path = project.path.clone();
                std::thread::spawn(move || {
                    let report = aylis_tools::project_tests::run(&project, &aylis_tools::Control::default(), &mut |_| {});
                    if let Ok(mut r) = out.lock() {
                        *r = Some(report);
                    }
                });
                *slot = Some(TestRun { project: project_path, result: result.clone() });
                result
            }
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        if let Some(done) = result.lock().ok().and_then(|mut r| r.take()) {
            if let Ok(mut slot) = TESTS.lock() {
                *slot = None;
            }
            return Some(done);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

/// O projeto da rodada em andamento (para avisar quando o `test` é de outro).
pub fn running_project() -> Option<std::path::PathBuf> {
    TESTS.lock().ok().and_then(|t| t.as_ref().map(|r| r.project.clone()))
}

// ---------------------------------------------------------------------------
// Foto de um form

/// Um form do designer em PNG, do tamanho dele.
fn doc_png(doc: &mut Document) -> Result<Vec<u8>, String> {
    let root = doc.root;
    doc.ui.layout();
    let (w, h) = doc.ui.control(root).map_or((800.0, 600.0), |c| (c.width(), c.height()));
    let background = doc.ui.theme().color("background");
    let ui = &mut doc.ui;
    crate::host::render_png(w.ceil() as u32, h.ceil() as u32, background, |c| ui.paint(root, c)).ok_or_else(|| "não consegui desenhar o form (sem o renderizador nesta IDE)".to_string())
}

/// A foto de um form do projeto como o designer mostra (`form` vazio: o aberto; `variant`: a
/// variante de uma plataforma), sem abrir aba: o aberto numa aba sai como está (com o que não
/// foi salvo), e o outro é lido do arquivo. Devolve o título e o PNG.
pub fn form_png(state: &Shared, form: &str, variant: &str) -> Result<(String, Vec<u8>), String> {
    let mut st = state.borrow_mut();
    if form.is_empty() {
        if st.no_form {
            return Err("nenhum form aberto no designer".into());
        }
        let title = st.doc.form_name();
        return doc_png(&mut st.doc).map(|png| (title, png));
    }
    let project = st.project.clone().ok_or("abra um projeto antes (open_project)")?;
    let entry = project.form(form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
    let variant = Some(variant).filter(|v| !v.is_empty());
    let path = project.file(&variant.map_or_else(|| entry.file.clone(), |v| aylis_project::variant_file(&entry.file, v)));
    let title = match variant {
        Some(v) => format!("{} ({v})", entry.name),
        None => entry.name.clone(),
    };
    match st.find_tab_path(&path) {
        Some(i) if i == st.active => doc_png(&mut st.doc).map(|png| (title, png)),
        Some(i) => {
            let doc = st.tabs.get_mut(i).and_then(Option::as_mut).ok_or("a aba do form sumiu")?;
            doc_png(doc).map(|png| (title, png))
        }
        None => {
            if variant.is_some() && !path.is_file() {
                return Err(format!("o form {form} não tem a variante {}", variant.unwrap_or_default()));
            }
            let dark = st.doc.dark;
            drop(st);
            let mut doc = crate::actions::project_document(&project, &entry.name, variant)?;
            doc.set_dark(dark);
            doc_png(&mut doc).map(|png| (title, png))
        }
    }
}
