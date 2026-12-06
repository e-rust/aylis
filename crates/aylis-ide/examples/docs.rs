//! Refaz a documentação da página do aylis: `aylis-tool docs` (ou
//! `cargo run -p aylis-ide --example docs -- <pasta de saída>`). Veja `aylis_ide::reference`.

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::args().nth(1).map(std::path::PathBuf::from).unwrap_or_else(|| root.join("examples/Landing/assets/docs"));
    match aylis_ide::reference::write(&out, &root.join("docs")) {
        Ok(pages) => println!("{pages} páginas em {}", out.display()),
        Err(e) => {
            eprintln!("docs: {e}");
            std::process::exit(1);
        }
    }
    // Os outros idiomas, por trechos (`aylis_tools::docs_i18n`): os catálogos em `docs/i18n` e as
    // páginas traduzidas ao lado de `assets/docs`.
    let translated = out.parent().map(|p| p.join("docs-i18n")).unwrap_or_else(|| out.join("i18n"));
    match aylis_tools::docs_i18n::build(&out, &root.join("docs/i18n"), &translated) {
        Ok(reports) => {
            for r in reports {
                println!("{}: {} trechos, {} sem tradução", r.language, r.segments, r.missing);
            }
        }
        Err(e) => {
            eprintln!("docs: {e}");
            std::process::exit(1);
        }
    }
}
