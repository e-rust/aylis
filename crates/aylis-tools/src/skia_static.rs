//! O Skia do Windows com o runtime do Visual C++ dentro (`publish.windows.static_crt`): o projeto do
//! Skia para Rust não publica binário estático (nenhum `skia-binaries-*-static`, conferido até a
//! 0.159.0, em 31/12/2026), e sem ele cada app compilava o Skia do código-fonte, o que pede o LLVM.
//!
//! Como no Android de 32 bits ([`crate::skia_android`]), quem distribui o Aylis compila uma vez
//! (`aylis-tool skia-static`), e os arquivos viram o pacote de ferramenta `skia-windows-static`. O
//! publicar o instala, e o cargo o acha pelo `SKIA_BINARIES_URL`.
//!
//! Medido em 31/12/2026: 6 minutos e 230 MB de disco por variante, com o clang do NDK (o Aylis já o
//! usa no Android), sem instalar o LLVM.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::process::{Control, Event, LineKind, Sink, run_lines};
use crate::skia_android::{Built, SKIA_BINDINGS_VERSION, SKIA_REPO_HASH, Source, Tools, clang_headers, fetch_source, ndk_llvm, pack, update_package};

pub const TRIPLE: &str = "x86_64-pc-windows-msvc";
/// O pacote de ferramenta com os arquivos.
pub const PACKAGE: &str = "skia-windows-static";
/// As variantes: a chave das features no nome do arquivo e as features a mais do `skia-safe` (as que
/// o `aylis-skia` liga na placa de vídeo e só na CPU).
pub const VARIANTS: [(&str, &str); 2] = [("ganesh-gl-jpegd-jpege-pdf-textlayout", ", \"gl\""), ("jpegd-jpege-pdf-textlayout", "")];

/// Os arquivos do pacote oficial do Windows, com o `icudtl.dat` do texto.
const FILES: [&str; 8] = ["skia.lib", "skparagraph.lib", "skshaper.lib", "skunicode_core.lib", "skunicode_icu.lib", "skia-bindings.lib", "bindings.rs", "icudtl.dat"];

/// O perfil da compilação: com o seu, ela não disputa a pasta com as outras, e sai inteira no fim.
const PROFILE: &str = "skiastatic";

/// A chave dos binários, como o `skia-bindings` monta com o `+crt-static`.
pub fn key(features: &str) -> String {
    format!("{SKIA_REPO_HASH}-{TRIPLE}-{features}-static")
}

pub fn archive_name(features: &str) -> String {
    format!("skia-binaries-{}.tar.gz", key(features))
}

/// O `SKIA_BINARIES_URL` do pacote instalado, para uma compilação deste Windows com o runtime
/// estático: não vale para outro alvo (`--target`, o `cargo ndk`), que tem o seu Skia.
pub(crate) fn binaries_url(args: &[&str]) -> Option<String> {
    if !cfg!(all(windows, target_arch = "x86_64")) || args.first() == Some(&"ndk") || args.contains(&"--target") || std::env::var_os("SKIA_BINARIES_URL").is_some() {
        return None;
    }
    crate::toolpacks::installed_dir(PACKAGE).map(|dir| crate::skia_android::binaries_url(&dir))
}

/// O ambiente do Visual C++ (o que o `vcvars64.bat` põe): o `skia-bindings` acha o compilador por ele.
fn visual_cpp(work: &Path) -> Result<Vec<(String, String)>, String> {
    let installation = crate::env::vswhere(&["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"]).ok_or("falta o C++ do Visual Studio (Ferramentas → Verificar ambiente)")?;
    // Num arquivo: o `cmd /C` não entende argumentos com aspas escapadas.
    let script = work.join("vcvars.bat");
    std::fs::write(&script, format!("@call \"{installation}\\VC\\Auxiliary\\Build\\vcvars64.bat\" >nul 2>nul\r\n@set\r\n")).map_err(|e| format!("{}: {e}", script.display()))?;
    let text = crate::env::output(&script.display().to_string(), &[]).ok_or("o vcvars64.bat não respondeu")?;
    let vars: Vec<(String, String)> = text.lines().filter_map(|l| l.trim_end().split_once('=')).filter(|(k, _)| !k.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    if vars.iter().any(|(k, _)| k.eq_ignore_ascii_case("VCINSTALLDIR")) { Ok(vars) } else { Err(format!("o vcvars64.bat de {installation} não preparou o Visual C++")) }
}

/// O LLVM com os nomes que o Skia chama (`clang-cl`, `lld-link`), montado do NDK em `work`.
fn llvm(work: &Path, ndk: &Path) -> Result<PathBuf, String> {
    let (from, home) = (ndk_llvm(ndk), work.join("llvm"));
    if home.join("bin/lld-link.exe").is_file() {
        return Ok(home);
    }
    let bin = home.join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    let copy = |name: &str, to: &str| std::fs::copy(from.join("bin").join(name), bin.join(to)).map(|_| ()).map_err(|e| format!("{name} do NDK: {e}"));
    copy("clang-cl.exe", "clang-cl.exe")?;
    for dll in std::fs::read_dir(from.join("bin")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "dll")) {
        let name = dll.file_name().to_string_lossy().to_string();
        copy(&name, &name)?;
    }
    let headers = clang_headers(&from)?;
    let version = headers.file_name().unwrap_or_default().to_os_string();
    crate::copy_dir(&headers.join("include"), &home.join("lib/clang").join(version).join("include"))?;
    // O lld escolhe o modo pelo nome do executável. Por último: diz que a pasta está inteira.
    copy("ld.lld.exe", "lld-link.exe")?;
    Ok(home)
}

/// Compila o Skia estático em `work`, uma vez por variante, e guarda os arquivos no cache de
/// downloads do Aylis. Um programa que desenha e mede um texto roda com cada um antes de empacotar.
pub fn build(work: &Path, tools: &Tools, control: &Control, sink: Sink) -> Result<Vec<Built>, String> {
    if !cfg!(windows) {
        return Err("o Skia estático do Windows compila num Windows".into());
    }
    let Source { dir: source, gn, path } = fetch_source(work, &tools.python, control, sink)?;
    let vc = visual_cpp(work)?;
    let llvm = llvm(work, &tools.ndk)?;
    let cache = crate::toolpacks::Paths::user().ok_or("sem pasta do usuário")?.cache;
    std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let mut built = Vec::new();
    for (features, extra) in VARIANTS {
        sink(Event::Step(format!("Compilando o Skia estático ({features}; uns 6 minutos)…")));
        let project = work.join(PROFILE);
        write_project(&project, extra)?;
        let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(crate::shared_target_dir, PathBuf::from);
        let mut command = Command::new("cargo");
        // O PATH do Visual C++ na frente do daqui: o `link.exe` do Git esconderia o dele.
        command.envs(vc.iter().cloned());
        let vc_path = vc.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH")).map(|(_, v)| v.clone()).unwrap_or_default();
        let path = std::env::join_paths(std::iter::once(work.join("shim")).chain(std::env::split_paths(&vc_path)).chain(std::env::split_paths(&path))).map_err(|e| e.to_string())?;
        command
            .args(["run", "--profile", PROFILE, "--target", TRIPLE, "--message-format=json-render-diagnostics"])
            .current_dir(&project)
            .env("PATH", path)
            .env("CARGO_TARGET_DIR", &target)
            .env("FORCE_SKIA_BUILD", "1")
            .env("LLVM_HOME", &llvm)
            .env("LIBCLANG_PATH", &tools.libclang)
            .env("SKIA_NINJA_COMMAND", &tools.ninja)
            .env("SKIA_GN_COMMAND", &gn)
            .env("SKIA_SOURCE_DIR", &source)
            // O STL do Visual C++ recusa o clang 18 do NDK; a Microsoft dá esta saída.
            .env("CL", "/D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH")
            .env("BINDGEN_EXTRA_CLANG_ARGS_x86_64_pc_windows_msvc", format!("-resource-dir={} -D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH", clang_headers(&llvm)?.to_string_lossy().replace('\\', "/")))
            .env("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS", "-C target-feature=+crt-static")
            .env_remove("SKIA_BINARIES_URL")
            .env_remove("RUSTFLAGS");
        crate::process::without_package_env(&mut command);
        let mut out_dir = None;
        let mut drawn = false;
        let code = run_lines(&mut command, control, |line, _| match serde_json::from_str::<Value>(&line) {
            Ok(message) if message["reason"] == "build-script-executed" && message["package_id"].as_str().is_some_and(|p| p.contains("skia-bindings")) => {
                out_dir = message["out_dir"].as_str().map(|d| PathBuf::from(d).join("skia"));
            }
            Ok(_) if line.starts_with('{') => {}
            _ => {
                drawn |= line == DRAWN;
                sink(Event::Line(line, LineKind::Tool));
            }
        })?;
        if code != Some(0) || !drawn {
            return Err(format!("o Skia estático ({features}) não compilou ou não desenhou (código {})", code.map_or("?".into(), |c| c.to_string())));
        }
        let out = out_dir.ok_or("o cargo não disse a pasta do skia-bindings")?;
        let archive = cache.join(archive_name(features));
        pack(&out, &FILES, &key(features), &source.join("LICENSE"), &archive)?;
        built.push(Built::of(archive)?);
        // Centenas de MB que ninguém mais usa: a próxima versão do Skia começa do zero.
        for folder in [target.join(PROFILE), target.join(TRIPLE).join(PROFILE)] {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
    Ok(built)
}

/// O que o programa de conferência escreve quando o desenho e o texto saíram certos.
const DRAWN: &str = "skia-static: ok";

fn write_project(dir: &Path, extra: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir.join("src")).map_err(|e| format!("{}: {e}", dir.display()))?;
    let manifest = format!(
        "[package]\nname = \"skia-static\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nskia-safe = {{ version = \"={SKIA_BINDINGS_VERSION}\", features = [\"textlayout\", \"embed-icudtl\"{extra}] }}\n\n[profile.{PROFILE}]\ninherits = \"dev\"\ndebug = false\n\n[workspace]\n"
    );
    let main = format!(
        r#"use skia_safe::{{Color, FontMgr, surfaces, textlayout as t}};

fn main() {{
    let mut surface = surfaces::raster_n32_premul((64, 64)).unwrap();
    surface.canvas().clear(Color::RED);
    assert_eq!(surface.peek_pixels().unwrap().get_color((1, 1)), Color::RED);
    let mut fonts = t::FontCollection::new();
    fonts.set_default_font_manager(FontMgr::new(), None);
    let mut builder = t::ParagraphBuilder::new(&t::ParagraphStyle::new(), fonts);
    builder.add_text("Olá, mundo");
    let mut paragraph = builder.build();
    paragraph.layout(500.0);
    assert!(paragraph.max_intrinsic_width() > 20.0);
    println!("{DRAWN}");
}}
"#
    );
    for (name, text) in [("Cargo.toml", manifest), ("src/main.rs", main)] {
        std::fs::write(dir.join(name), text).map_err(|e| format!("{}: {e}", dir.join(name).display()))?;
    }
    Ok(())
}

/// Grava o SHA-256 e o tamanho dos arquivos no `resources/packages.lock.json` de `root`.
pub fn update_lock(root: &Path, built: &[Built]) -> Result<(), String> {
    built.iter().try_for_each(|b| update_package(root, PACKAGE, "windows-x86_64", b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_has_the_files_the_skia_bindings_asks_for() {
        let manifest = crate::toolpacks::Manifest::embedded();
        let package = manifest.package(PACKAGE).expect("o pacote no manifesto");
        assert_eq!(package.version, SKIA_BINDINGS_VERSION);
        assert_eq!(archive_name(VARIANTS[0].0), "skia-binaries-b7f043e0b1e2a850e702-x86_64-pc-windows-msvc-ganesh-gl-jpegd-jpege-pdf-textlayout-static.tar.gz");
    }

    /// Outro alvo tem o Skia dele: o endereço do estático faria o `skia-bindings` procurar um
    /// arquivo que não existe e compilar do código-fonte.
    #[test]
    fn another_target_does_not_use_it() {
        assert_eq!(binaries_url(&["ndk", "-t", "arm64-v8a", "rustc"]), None);
        assert_eq!(binaries_url(&["build", "--target", crate::WINDOWS_ARM64_TRIPLE]), None);
    }
}
