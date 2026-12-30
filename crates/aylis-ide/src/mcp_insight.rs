//! As ferramentas do MCP que fecham o ciclo "mudar, conferir, testar, medir" (2b da proposta de
//! CI com LLM): `profile` (o Profiler pelo canal de desenvolvimento, resumido), `recording` (a
//! gravação de uso mais recente, resumida) e `coverage` (a cobertura de handlers). Rodam na
//! thread da conexão: só a consulta ao estado da IDE vai à thread da interface.

use aylis_core::Poster;
use serde_json::Value;

use crate::mcp::on_ui;

/// O canal com o app em execução.
fn link(poster: &Poster) -> Result<std::sync::Arc<crate::devlink::DevServer>, String> {
    on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()))?
        .ok_or_else(|| "nenhum app em execução conectado (use run_without_debug e espere abrir; o app precisa ter sido compilado pela IDE, com a feature `dev`)".to_string())
}

/// `profile` ([`aylis_tools::profile_data::tool`]) no app conectado.
pub fn profile(args: &Value, poster: &Poster) -> Result<Value, String> {
    let dev = link(poster)?;
    aylis_tools::profile_data::tool(args, |app, command| dev.call_app(app, command))
}

/// `recording` ([`aylis_designer::recordings::tool`]): a gravação do app do projeto, da IDE ou a dada.
pub fn recording(args: &Value, poster: &Poster) -> Result<Value, String> {
    let project = on_ui(poster, |_, state, _| state.borrow().project.clone())?;
    aylis_designer::recordings::tool(args, project.as_ref())
}

/// `coverage`: os handlers dos forms que nenhum uso ou teste do app disparou.
pub fn coverage(args: &Value, poster: &Poster) -> Result<Value, String> {
    let project = on_ui(poster, |_, state, _| {
        // O que os apps avisaram e ainda não foi para o disco.
        crate::coverage::collect(state);
        state.borrow().project.clone()
    })?
    .ok_or("abra um projeto antes (open_project)")?;
    aylis_tools::line_coverage::tool(&project, args)
}

