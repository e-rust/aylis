//! Projetos de fora em modo restrito: abrir um projeto que não foi criado nesta máquina (nem
//! confiado antes) pergunta antes de rodar qualquer coisa dele. No modo restrito dá para ver e
//! editar os forms, ler o código e gerar o código; o servidor de linguagem, compilar,
//! executar, depurar e publicar ficam desligados (todos rodam código do projeto: o
//! `build.rs`, as macros, as tarefas do MSBuild, os scripts do Gradle...).
//!
//! A confirmação é só do usuário: o MCP não clica nesse diálogo (veja `mcp.rs`).

use std::path::Path;

use aylis_core::Ui;

use crate::app::Ids;
use crate::state::Shared;

/// O nome do form da pergunta (o MCP recusa os `dialog_*` nele).
pub const DIALOG: &str = "frmConfiarProjeto";

/// O projeto em `dir` pode rodar? Pergunta se não estiver na lista; enquanto não confiar,
/// fica restrito.
pub fn check(ui: &mut Ui, state: &Shared, ids: &Ids, dir: &Path) {
    let trusted = aylis_tools::trust::is_trusted(dir);
    state.borrow_mut().restricted = !trusted;
    if trusted {
        crate::aylis_version::ask(ui, state, ids);
        return;
    }
    let commands = state.borrow().project.as_ref().map(|p| p.build_commands()).unwrap_or_default();
    let text = question(ui, &commands);
    let (state, ids) = (state.clone(), *ids);
    let dir = dir.to_path_buf();
    let title = ui.tr("Confiar neste projeto?");
    let ok = ui.tr("Confiar");
    let id = aylis_controls::confirm(ui, &title, &text, &ok, false, move |ui, yes| {
        if yes {
            trust_dir(&state, &dir);
        } else {
            state.borrow_mut().status = "Modo restrito: compilar, executar e o servidor de linguagem ficam desligados (Projeto → Opções do projeto → Confiar neste projeto)".into();
        }
        crate::app::refresh(ui, &state, &ids);
        crate::aylis_version::ask(ui, &state, &ids);
    });
    let form = ui.root_of(id);
    let _ = ui.set_name(form, DIALOG);
}

/// O texto da pergunta, com os comandos que o projeto roda ao compilar.
fn question(ui: &Ui, commands: &[String]) -> String {
    let mut text = format!(
        "{}\n\n{}",
        ui.tr("Este projeto não foi criado nesta máquina. Compilar, executar e o servidor de linguagem rodam código dele (o build.rs, as macros, os scripts de compilação)."),
        ui.tr("Confie só em projetos de quem você conhece. Sem confiar, dá para ver e editar os forms e ler o código (modo restrito).")
    );
    // Os comandos que o projeto roda ao compilar (cmd e PowerShell): confiar libera estes,
    // então eles aparecem aqui, um por linha (decidido pelo autor em 08/11).
    if !commands.is_empty() {
        text.push_str(&format!("\n\n{}\n", ui.tr("Ao compilar, este projeto roda estes comandos:")));
        for c in commands {
            text.push_str(&format!("\n• {c}"));
        }
    }
    text
}

/// Só a pergunta, sem a IDE (`aylis-ide --trust`): o `Ui`, o form dela e a resposta. A ponte do MCP a
/// abre quando um agente quer compilar um projeto de fora sem nenhuma IDE aberta.
#[cfg(feature = "desktop")]
pub fn window(project: &aylis_project::Project, language: &str) -> (Ui, aylis_core::ComponentId, std::rc::Rc<std::cell::Cell<bool>>) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    // A caixa calcula o tamanho antes de a janela existir: sem a medida de verdade, o texto sai cortado.
    aylis_platform_winit::install_text_service(&mut ui, aylis_platform_winit::Renderer::Auto);
    crate::lang::apply(&mut ui, crate::lang::resolve(language));
    let dir = project.dir();
    let text = format!("{}\n{}\n\n{}", project.name, dir.display(), question(&ui, &project.build_commands()));
    let (title, ok) = (ui.tr("Confiar neste projeto?"), ui.tr("Confiar"));
    let answer = std::rc::Rc::new(std::cell::Cell::new(false));
    let result = answer.clone();
    let id = aylis_controls::confirm(&mut ui, &title, &text, &ok, false, move |ui, yes| {
        result.set(yes && aylis_tools::trust::trust(&dir).is_ok());
        ui.request_close();
    });
    let form = ui.root_of(id);
    let _ = ui.set_name(form, DIALOG);
    (ui, form, answer)
}

fn trust_dir(state: &Shared, dir: &Path) {
    let mut st = state.borrow_mut();
    match aylis_tools::trust::trust(dir) {
        Ok(()) => {
            st.restricted = false;
            st.status = "Projeto confiável: tudo liberado".into();
        }
        Err(e) => st.status = format!("⚠ {e}"),
    }
}

/// "Projeto → Opções do projeto → Confiar neste projeto".
pub fn trust_open_project(state: &Shared) {
    let Some(dir) = state.borrow().project.as_ref().map(|p| p.dir()) else { return };
    trust_dir(state, &dir);
}

/// O projeto aberto é confiável agora: o usuário pode ter confiado nele por outra janela (a da ponte do
/// MCP, outra IDE) depois de esta o abrir.
pub fn granted(state: &Shared) -> bool {
    let dir = {
        let st = state.borrow();
        if !st.restricted {
            return true;
        }
        st.project.as_ref().map(|p| p.dir())
    };
    let trusted = dir.is_some_and(|d| aylis_tools::trust::is_trusted(&d));
    if trusted {
        state.borrow_mut().restricted = false;
    }
    trusted
}

/// Pode rodar código do projeto? No modo restrito, avisa na barra de status e diz que não.
pub fn allowed(state: &Shared) -> bool {
    if granted(state) {
        return true;
    }
    state.borrow_mut().status = "⚠ Modo restrito: confie no projeto antes (Projeto → Opções do projeto → Confiar neste projeto)".into();
    false
}
