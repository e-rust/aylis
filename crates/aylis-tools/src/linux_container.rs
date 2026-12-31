//! Compilar para o Linux dentro de um contêiner do Ubuntu 22.04, numa distribuição mais nova: o
//! executável sai com a glibc mínima do Aylis ([`crate::glibc`]) e abre também nas mais antigas. É o
//! que o Windows faz pela distribuição `Ubuntu-22.04` do WSL.
//!
//! `aylis-tool publish app.aylisproj --installer --container` (ou `linux_container = on` no
//! `tools.json`), com o `podman` ou o `docker`. Só a compilação roda no contêiner; o pacote é
//! montado fora, como sempre. A imagem tem só as bibliotecas do sistema: o Rust, os crates baixados,
//! o projeto e o Aylis são os desta máquina, nos mesmos caminhos, e o que compila fica numa pasta à
//! parte (`target-jammy`, ao lado da de sempre: os build scripts daqui não rodam na glibc de lá).

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_project::Project;

use crate::process::{CargoOutput, Control, Event, LineKind, Sink, run_tool};

/// A chave do `tools.json` que liga o contêiner em toda publicação.
pub const SETTING: &str = "linux_container";

/// A imagem de partida. O nome inteiro: o `podman` não supõe o Docker Hub.
const BASE: &str = "docker.io/library/ubuntu:22.04";

/// As bibliotecas do navegador embutido, só no projeto que o usa (são centenas de MB).
const WEBVIEW: [&str; 1] = ["libwebkit2gtk-4.1-dev"];

/// O usuário pediu o contêiner em toda publicação.
pub fn enabled() -> bool {
    crate::settings::tool_text(SETTING).trim() == "on"
}

/// O programa que roda os contêineres: o `podman` (não pede administrador) ou o `docker`.
pub fn engine() -> Option<PathBuf> {
    crate::which("podman").or_else(|| crate::which("docker"))
}

fn is_podman(engine: &Path) -> bool {
    engine.file_stem().is_some_and(|n| n.to_string_lossy().starts_with("podman"))
}

/// A receita da imagem.
fn containerfile(webview: bool) -> String {
    let packages: Vec<&str> = crate::wsl::PACKAGES.iter().copied().chain(["ca-certificates", "git"]).chain(WEBVIEW.into_iter().filter(|_| webview)).collect();
    format!("FROM {BASE}\nRUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends {} && rm -rf /var/lib/apt/lists/*\n", packages.join(" "))
}

/// O nome da imagem: muda com a receita, para a de antes não valer.
fn image(webview: bool) -> String {
    let hash = containerfile(webview).bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("localhost/aylis-jammy:{hash:016x}")
}

/// O que o contêiner enxerga desta máquina.
struct Place {
    /// As pastas montadas no mesmo caminho.
    mounts: Vec<PathBuf>,
    /// A pasta do código, onde o cargo roda.
    code: PathBuf,
    /// A raiz do Rust em uso (`rustc --print sysroot`).
    sysroot: PathBuf,
    cargo_home: PathBuf,
    home: PathBuf,
    user: (u32, u32),
}

impl Place {
    fn of(project: &Project, target: &Path) -> Result<Place, String> {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("sem a variável HOME")?;
        let sysroot = crate::env::output("rustc", &["--print", "sysroot"]).map(|t| PathBuf::from(t.trim())).ok_or("o rustc não respondeu")?;
        // O Rust da distribuição foi ligado na glibc dela e não roda no Ubuntu 22.04.
        if sysroot == Path::new("/usr") || !sysroot.join("bin/cargo").is_file() {
            return Err(format!("o contêiner usa o Rust do rustup (o desta máquina está em {} e é o da distribuição, preso à glibc dela): instale pelo rustup.rs", sysroot.display()));
        }
        let cargo_home = std::env::var_os("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);
        let code = std::path::absolute(project.code_dir()).map_err(|e| e.to_string())?;
        let mut mounts = vec![std::path::absolute(project.dir()).map_err(|e| e.to_string())?, crate::aylis_root(), sysroot.clone(), cargo_home.clone(), target.to_path_buf()];
        // O Aylis do projeto numa pasta escolhida por ele (o `sdk`) e as dependências por caminho.
        mounts.extend(path_dependencies(&code));
        for dir in [&cargo_home, target] {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        Ok(Place { mounts: outermost(mounts), code, sysroot, cargo_home, home, user: user() })
    }
}

#[cfg(unix)]
fn user() -> (u32, u32) {
    use std::os::unix::fs::MetadataExt;
    // O dono da pasta pessoal é quem está publicando.
    std::env::var_os("HOME").and_then(|h| std::fs::metadata(h).ok()).map_or((0, 0), |m| (m.uid(), m.gid()))
}

#[cfg(not(unix))]
fn user() -> (u32, u32) {
    (0, 0)
}

/// As pastas dos `path = "..."` do `Cargo.toml`, resolvidas (o `.aylis/sdk` é um link).
fn path_dependencies(code: &Path) -> Vec<PathBuf> {
    let Some(doc) = std::fs::read_to_string(code.join("Cargo.toml")).ok().and_then(|t| t.parse::<toml_edit::DocumentMut>().ok()) else { return Vec::new() };
    ["dependencies", "build-dependencies", "dev-dependencies"]
        .iter()
        .filter_map(|table| doc.get(table)?.as_table_like())
        .flat_map(|table| table.iter().filter_map(|(_, item)| Some(code.join(item.get("path")?.as_str()?))))
        .filter_map(|p| p.canonicalize().ok())
        .collect()
}

/// Sem as repetidas nem as que estão dentro de outra.
fn outermost(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    dirs.sort();
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        if !out.iter().any(|kept| dir.starts_with(kept)) {
            out.push(dir);
        }
    }
    out
}

/// Os argumentos do `podman run` (ou `docker run`) que rodam `cargo <args>` no contêiner.
fn run_args(podman: bool, image: &str, place: &Place, args: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = ["run", "--rm", "--init", "--security-opt", "label=disable"].map(String::from).to_vec();
    // Os arquivos saem com o dono daqui, não com o root.
    if podman {
        out.push("--userns=keep-id".into());
    }
    out.extend(["--user".into(), format!("{}:{}", place.user.0, place.user.1)]);
    for dir in &place.mounts {
        let dir = dir.display();
        out.extend(["--volume".into(), format!("{dir}:{dir}")]);
    }
    out.extend(["--workdir".into(), place.code.display().to_string()]);
    let path = format!("PATH={}/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", place.sysroot.display());
    for value in [format!("HOME={}", place.home.display()), format!("CARGO_HOME={}", place.cargo_home.display()), path] {
        out.extend(["--env".into(), value]);
    }
    // Sem o valor, o contêiner recebe o que o `process::cargo` pôs no ambiente do comando.
    for name in ["CARGO_TARGET_DIR", "CARGO_TERM_PROGRESS_WHEN", "CARGO_TERM_PROGRESS_WIDTH", "CARGO_BUILD_JOBS", "RUSTFLAGS"] {
        out.extend(["--env".into(), name.into()]);
    }
    out.extend([image.to_string(), "cargo".into()]);
    out.extend(args.iter().map(|a| a.to_string()));
    out
}

/// A imagem com as bibliotecas; na primeira vez, monta (baixa o Ubuntu 22.04 e os pacotes).
fn prepare_image(engine: &Path, webview: bool, control: &Control, sink: Sink) -> Result<String, String> {
    let name = image(webview);
    let mut ask = Command::new(engine);
    ask.args(["image", "inspect", &name]);
    if crate::env::output_within(crate::process::quiet(&mut ask), crate::env::PROCESS_LIMIT).is_ok_and(|o| o.status.success()) {
        return Ok(name);
    }
    sink(Event::Step("Montando a imagem do Ubuntu 22.04 (só na primeira vez; baixa cerca de 300 MB)…".into()));
    let dir = std::env::temp_dir().join(format!("aylis-jammy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join("Containerfile");
    let built = std::fs::write(&file, containerfile(webview))
        .map_err(|e| format!("{}: {e}", file.display()))
        .and_then(|_| run_tool(Command::new(engine).args(["build", "--tag", &name, "--file"]).arg(&file).arg(&dir), control, sink, LineKind::Tool));
    let _ = std::fs::remove_dir_all(&dir);
    built.map(|_| name)
}

/// O [`crate::process::cargo`] dentro do contêiner.
pub(crate) fn cargo(project: &Project, args: &[&str], control: &Control, sink: Sink) -> Result<CargoOutput, String> {
    let engine = engine().ok_or("para compilar num contêiner, falta o podman (ou o docker): sudo dnf install podman, ou sudo apt install podman")?;
    cargo_with(&engine, project, args, control, sink)
}

fn cargo_with(engine: &Path, project: &Project, args: &[&str], control: &Control, sink: Sink) -> Result<CargoOutput, String> {
    let shared = crate::shared_target_dir();
    let target = shared.with_file_name(format!("{}-jammy", shared.file_name().map_or("target".into(), |n| n.to_string_lossy())));
    let webview = aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "WebView");
    let place = Place::of(project, &target)?;
    let image = prepare_image(engine, webview, control, sink)?;
    sink(Event::Step(format!("Compilando {} no Ubuntu 22.04 (contêiner)…", project.name)));
    let run = run_args(is_podman(engine), &image, &place, args);
    let run: Vec<&str> = run.iter().map(String::as_str).collect();
    crate::process::cargo(&engine.display().to_string(), &run, &project.code_dir(), &[("CARGO_TARGET_DIR", target.as_path())], control, sink)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place {
            mounts: outermost(["/home/ana/app", "/home/ana/app/.aylis", "/opt/aylis", "/home/ana/.cargo", "/opt/aylis"].map(PathBuf::from).to_vec()),
            code: "/home/ana/app/rust".into(),
            sysroot: "/home/ana/.rustup/toolchains/stable".into(),
            cargo_home: "/home/ana/.cargo".into(),
            home: "/home/ana".into(),
            user: (1000, 1001),
        }
    }

    #[test]
    fn the_folders_keep_their_paths_inside_the_container() {
        let args = run_args(true, "img", &place(), &["build", "--release"]);
        let line = args.join(" ");
        assert_eq!(args.iter().filter(|a| *a == "--volume").count(), 3, "sem repetir nem montar uma dentro da outra: {line}");
        assert!(line.contains("--volume /home/ana/app:/home/ana/app ") && line.contains("--workdir /home/ana/app/rust"), "{line}");
        assert!(line.contains("--userns=keep-id --user 1000:1001"), "{line}");
        assert!(line.contains("PATH=/home/ana/.rustup/toolchains/stable/bin:"), "{line}");
        assert!(line.ends_with(" img cargo build --release"), "o que o process::cargo acrescenta vai para o cargo: {line}");
        assert!(!run_args(false, "img", &place(), &[]).iter().any(|a| a.contains("keep-id")), "o docker não tem");
    }

    #[test]
    fn the_image_changes_with_the_recipe() {
        assert!(containerfile(false).starts_with("FROM docker.io/library/ubuntu:22.04\n"));
        assert!(!containerfile(false).contains("webkit") && containerfile(true).contains("libwebkit2gtk-4.1-dev"));
        assert_ne!(image(false), image(true));
    }

    /// A publicação inteira com um `podman` de mentira, que confere a imagem e roda o comando aqui
    /// mesmo com o ambiente pedido: só no Linux com o Rust do rustup.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_project_compiles_through_the_engine() {
        use std::os::unix::fs::PermissionsExt;
        if Place::of(&aylis_project::create(&scratch("probe"), "Sonda").unwrap(), &scratch("alvo")).is_err() {
            eprintln!("sem o Rust do rustup: pulado");
            return;
        }
        let base = scratch("run");
        let project = aylis_project::create(&base, "Conteiner").unwrap();
        // Um crate sem dependências: o que se confere é o caminho até o cargo.
        std::fs::write(project.code_dir().join("Cargo.toml"), "[package]\nname = \"conteiner\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
        let _ = std::fs::remove_dir_all(project.code_dir().join("src"));
        let _ = std::fs::remove_file(project.code_dir().join("build.rs"));
        std::fs::create_dir_all(project.code_dir().join("src")).unwrap();
        std::fs::write(project.code_dir().join("src/main.rs"), "fn main() {}\n").unwrap();
        let engine = base.join("podman");
        std::fs::write(
            &engine,
            "#!/bin/bash\nif [ \"$1\" != run ]; then exit 0; fi\nshift\nwhile [ \"$1\" != \"\" ]; do\n  case \"$1\" in\n    --env) case \"$2\" in *=*) export \"$2\";; esac; shift 2;;\n    --workdir) cd \"$2\"; shift 2;;\n    --volume|--user|--security-opt) shift 2;;\n    -*) shift;;\n    *) shift; exec \"$@\";;\n  esac\ndone\n",
        )
        .unwrap();
        std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut lines = Vec::new();
        let built = cargo_with(&engine, &project, &["build", "--bin", "conteiner"], &Control::new(), &mut |e| lines.push(format!("{e:?}")));
        let built = built.unwrap_or_else(|e| panic!("{e}\n{}", lines.join("\n")));
        let exe = built.artifacts.iter().find_map(|a| a.executable.clone()).expect("o executável");
        assert!(exe.is_file() && exe.components().any(|c| c.as_os_str().to_string_lossy().ends_with("-jammy")), "{}", exe.display());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "linux")]
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aylis_container_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
