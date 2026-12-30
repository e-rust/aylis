//! A versão do Aylis do projeto e a que esta IDE tem dentro (a IDE tem a versão dela, à parte): abrir
//! um projeto do crates.io gerado por outra versão pergunta antes de trocar. Até a resposta, ele fica na que está.

use aylis_controls::{DlgKind, MessageDialog};
use aylis_core::{ModalResult, Ui};
use aylis_project::catalog::AYLIS_VERSION;
use aylis_project::{Project, SDK_CRATES_IO, codegen, is_sdk_version};

use crate::app::Ids;
use crate::state::Shared;

/// Segura o projeto na versão que ele usa, se não for a que esta IDE tem (só na memória: nenhuma
/// geração troca antes da resposta).
pub fn hold(project: &mut Project) {
    if project.sdk.trim() != SDK_CRATES_IO {
        return;
    }
    if let Some(version) = codegen::project_aylis_version(project).filter(|v| is_sdk_version(v) && v != AYLIS_VERSION) {
        project.sdk = version;
    }
}

/// Pergunta, se o [`hold`] segurou o projeto aberto: sim, ele volta a acompanhar a IDE; não, fica
/// fixado na versão dele.
pub fn ask(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let held = state.borrow().project.as_ref().and_then(|p| {
        let saved = Project::open(&p.path).ok()?;
        (saved.sdk.trim() == SDK_CRATES_IO && is_sdk_version(&p.sdk)).then(|| p.sdk.clone())
    });
    let Some(version) = held else { return };
    let question = format!(
        "{}\n\n{}",
        ui.tr("O projeto usa o Aylis {0}, e esta IDE tem o {1}. Passar o projeto para o {1}?"),
        ui.tr("Com Não, ele fica na {0}: dá para mudar depois em Opções do projeto → Aylis do projeto.")
    );
    let question = question
        .replace("{0}", &version)
        .replace("{1}", AYLIS_VERSION);
    let dialog = MessageDialog::new(question, DlgKind::Confirmation, &[ModalResult::Yes, ModalResult::No]).with_title("Aylis IDE");
    let id = ui.add(dialog, ids.form);
    let (state, ids) = (state.clone(), *ids);
    MessageDialog::execute_then(ui, id, move |ui, result| {
        ui.free(id);
        answer(&state, &version, result == ModalResult::Yes);
        crate::app::refresh(ui, &state, &ids);
    });
}

fn answer(state: &Shared, version: &str, update: bool) {
    let mut st = state.borrow_mut();
    let Some(project) = st.project.as_mut().filter(|p| p.sdk == version) else { return };
    let result = if update {
        project.sdk = SDK_CRATES_IO.into();
        Ok(())
    } else {
        project.save()
    };
    st.status = match result {
        Ok(()) if update => format!("O projeto passa para o Aylis {} na próxima compilação", AYLIS_VERSION),
        Ok(()) => format!("O projeto ficou no Aylis {version}"),
        Err(e) => format!("⚠ {e}"),
    };
}
