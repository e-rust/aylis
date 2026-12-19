//! Gera as constantes dos pacotes (`names/<pacote>.txt`, um nome por linha) em
//! `OUT_DIR/packs.rs`: `pub mod material { pub const ADD: PackIcon = ... }`. A regra do nome da
//! constante é a de `aylis_icons::constant_name` e de `aylis_build::icon_constant` (o gerador do
//! projeto e o `build.rs` do app reconhecem a constante
//! citada no código por ela); o teste `icon_constants_follow_one_rule` do `aylis-project` confere.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let names = Path::new(env!("CARGO_MANIFEST_DIR")).join("names");
    println!("cargo:rerun-if-changed={}", names.display());
    let mut files: Vec<_> = std::fs::read_dir(&names).expect("a pasta names").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    files.sort();
    let mut out = String::new();
    for file in files {
        let pack = file.file_stem().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(&file).expect("o arquivo de nomes");
        let module = pack.replace('-', "_");
        let _ = writeln!(out, "/// Os ícones do pacote `{pack}` (`\"{pack}:nome\"`).\npub mod {module} {{\n    use crate::PackIcon;");
        for name in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let _ = writeln!(out, "    pub const {}: PackIcon = PackIcon(\"{pack}:{name}\");", constant(name));
        }
        out.push_str("}\n");
    }
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("packs.rs");
    std::fs::write(dest, out).expect("gravar packs.rs");
}

/// `play_arrow` → `PLAY_ARROW`, `pause-fill` → `PAUSE_FILL`, `10k` → `_10K`.
fn constant(name: &str) -> String {
    let upper: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    if upper.starts_with(|c: char| c.is_ascii_digit()) { format!("_{upper}") } else { upper }
}
