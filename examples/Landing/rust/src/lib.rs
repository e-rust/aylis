//! Landing: o aplicativo. Gerado pela IDE do aylis (pode editar).

#[path = "../generated/mod.rs"]
pub mod generated;

/// Cria o aplicativo: tema, idioma, assets e os forms marcados como "criar no início",
/// com os handlers de todos os forms registrados.
///
/// No desenvolvimento os arquivos vêm da pasta do projeto; no aplicativo publicado,
/// de dentro do executável.
pub fn app() -> Result<aylis::Application, aylis::Error> {
    let mut app = aylis::Application::bundled(aylis::include_project!())?;
    generated::register(&mut app.ui);
    // No navegador, as classes das famílias leves para a documentação ao vivo (veja o
    // `build.rs`); fora dele a documentação mostra a imagem.
    #[cfg(target_arch = "wasm32")]
    demo_classes::register(&mut app.ui);
    Ok(app)
}

/// Os idiomas da página (os 12 da IDE), na ordem do seletor `cbxIdioma` dos dois forms: o
/// `locales/<etiqueta>.json` de cada um (o português é o original). A página abre no idioma do
/// navegador (o `locale_auto` do projeto) e o seletor troca.
pub const IDIOMAS: [&str; 12] = ["pt-BR", "en", "es", "fr", "de", "ru", "zh", "ja", "hi", "ar", "bn", "id"];

/// A língua atual, sem a região (`pt`, `en`, `zh`...).
pub fn lingua_atual() -> String {
    let tag = aylis::core::messages::language_tag();
    tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

/// A posição do idioma atual no seletor (o português, se for outro).
pub fn idioma_atual() -> usize {
    let lingua = lingua_atual();
    IDIOMAS.iter().position(|i| i.split('-').next() == Some(lingua.as_str())).unwrap_or(0)
}

/// Troca o idioma da página pelo da posição `indice` do seletor e guarda a escolha (no
/// `localStorage` do navegador, pelo `stoPreferencias`): ao voltar, a página abre nele, e não
/// no do navegador. Devolve se trocou.
pub fn trocar_idioma(ui: &mut aylis::prelude::Ui, indice: usize) -> bool {
    let Some(idioma) = IDIOMAS.get(indice) else { return false };
    if let Some(principal) = generated::FrmPrincipal::components(ui) {
        let _ = principal.stoPreferencias.write(ui, "idioma", idioma);
    }
    if indice == idioma_atual() {
        return false;
    }
    aylis::Application::set_language(ui, idioma);
    true
}

/// O idioma guardado da última visita (a posição no seletor), se houver.
pub fn idioma_guardado(ui: &mut aylis::prelude::Ui) -> Option<usize> {
    let principal = generated::FrmPrincipal::components(ui)?;
    let idioma = principal.stoPreferencias.read(ui, "idioma", "").ok()?;
    IDIOMAS.iter().position(|i| *i == idioma)
}

/// As classes das famílias que a documentação mostra ao vivo no próprio wasm da página.
#[cfg(target_arch = "wasm32")]
mod demo_classes {
    include!(concat!(env!("OUT_DIR"), "/demo_classes.rs"));
}

/// Android: a NativeActivity carrega a biblioteca e chama esta função.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: aylis::platform::android::AndroidApp) {
    aylis::run_android(android, app);
}

/// Navegador: a página chama esta função depois de carregar o WebAssembly.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn aylis_start() {
    aylis::run_web(app);
}
