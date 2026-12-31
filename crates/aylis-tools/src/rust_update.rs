//! O Rust desta máquina está em dia? O Aylis acompanha o Rust estável mais novo (decisão do autor de
//! 31/12): a IDE avisa e, só com o sim do usuário, atualiza ([`fix`]); no terminal,
//! `aylis-tool rust-update`.
//!
//! O mais novo é o que o `rustup check` responde. Com o Rust de um pacote do Aylis (sem o rustup), é o do
//! manifesto dos pacotes. Quem usa o beta ou o nightly escolheu a versão: não há aviso.

use crate::env::{Fix, MIN_RUST, parse_version};

pub type Version = (u32, u32, u32);

/// O Rust que há para instalar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RustUpdate {
    pub installed: Version,
    pub latest: Version,
    /// O instalado não compila o Aylis de hoje ([`MIN_RUST`]).
    pub required: bool,
}

pub fn text((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

/// O aviso a dar com o `rustc --version` e o que se sabe do mais novo.
pub fn decide(rustc: &str, latest: Option<Version>) -> Option<RustUpdate> {
    if rustc.contains("-nightly") || rustc.contains("-beta") || rustc.contains("-dev") {
        return None;
    }
    let installed = parse_version(rustc)?;
    let required = (installed.0, installed.1) < MIN_RUST;
    // Sem a resposta da rede, o mínimo do Aylis já diz se precisa.
    let latest = latest.unwrap_or(installed).max((MIN_RUST.0, MIN_RUST.1, 0));
    (latest > installed).then_some(RustUpdate { installed, latest, required })
}

/// A versão estável mais nova na resposta do `rustup check`:
/// `stable-x86_64-… - update available: 1.99.0 (…) -> 1.101.0 (…)` ou `… - up to date: 1.101.0 (…)`.
pub fn latest_in(rustup_check: &str) -> Option<Version> {
    let line = rustup_check.lines().map(str::trim).find(|l| l.starts_with("stable"))?;
    let (_, answer) = line.split_once(" - ")?;
    parse_version(answer.rsplit("->").next()?.rsplit(": ").next()?)
}

/// Confere o Rust em uso. `online`: pergunta também qual é o mais novo (bloqueia: chame numa thread); sem
/// isso, só se ele serve para o Aylis.
pub fn check(online: bool) -> Option<RustUpdate> {
    let rustc = crate::env::output("rustc", &["--version"])?;
    let latest = if online { newest() } else { None };
    decide(&rustc, latest)
}

fn newest() -> Option<Version> {
    if crate::env::rust_from_package() {
        return parse_version(&crate::toolpacks::Manifest::embedded().package("rust")?.version);
    }
    // Com atualização a fazer, o `rustup check` termina com o código 100.
    let mut command = std::process::Command::new("rustup");
    command.arg("check");
    let out = crate::env::output_within(crate::process::quiet(&mut command), std::time::Duration::from_secs(60)).ok()?;
    latest_in(&String::from_utf8_lossy(&out.stdout))
}

/// O que atualiza o Rust: o rustup ou o pacote do Aylis, conforme o que está em uso.
pub fn fix() -> Fix {
    let rustup = || Fix::new("Atualiza o Rust", &["rustup", "update", "stable"]);
    if crate::env::rust_from_package() { Fix::download("rust").unwrap_or_else(rustup) } else { rustup() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_from_the_rustup_answer() {
        let old = "stable-x86_64-pc-windows-msvc - update available: 1.99.0 (b940084d7 2026-09-28) -> 1.101.0 (4fe83d837 2026-12-22)\nrustup - update available : 1.29.1 -> 1.29.4\n";
        assert_eq!(latest_in(old), Some((1, 101, 0)));
        assert_eq!(latest_in("nightly-x - Up to date : 1.104.0-nightly (a 2026-12-30)\nstable-x - Up to date : 1.101.0 (4fe83d837 2026-12-22)"), Some((1, 101, 0)));
        assert_eq!(latest_in("rustup - Up to date : 1.29.4"), None);
    }

    #[test]
    fn it_warns_only_when_there_is_something_newer() {
        let min = (MIN_RUST.0, MIN_RUST.1, 0);
        let newer = (min.0, min.1 + 3, 1);
        let rustc = |v: Version| format!("rustc {} (4fe83d837 2026-12-22)", text(v));
        assert_eq!(decide(&rustc(min), Some(min)), None);
        assert_eq!(decide(&rustc(min), None), None, "sem rede, o que serve não avisa");
        assert_eq!(decide(&rustc(min), Some(newer)), Some(RustUpdate { installed: min, latest: newer, required: false }));
        let old = (min.0, min.1 - 1, 0);
        assert_eq!(decide(&rustc(old), None), Some(RustUpdate { installed: old, latest: min, required: true }), "abaixo do mínimo avisa sem rede");
        assert_eq!(decide("rustc 1.90.0-nightly (a 2026-01-01)", Some(newer)), None, "o nightly é escolha de quem usa");
    }
}
