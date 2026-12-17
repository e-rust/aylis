//! Anexos: o programa. Criado pela IDE do Aylis (o código é seu; o que a IDE refaz fica
//! em `generated/`).

pub mod accounts;
pub mod storage;

/// O que a IDE gera: as structs dos DataModules, o acesso tipado e o registro (e os
/// arquivos deles, em `src/forms/`).
#[rustfmt::skip]
#[path = "../generated/mod.rs"]
pub mod generated;

/// Cria o programa: idioma, assets e os DataModules marcados como "criar no início",
/// com os handlers registrados. Sem janela: o `main` roda pelo `aylis::service::run`.
pub fn app() -> Result<aylis::Application, aylis::Error> {
    let mut app = aylis::Application::bundled(aylis::include_project!())?;
    generated::register(&mut app.ui);
    Ok(app)
}
