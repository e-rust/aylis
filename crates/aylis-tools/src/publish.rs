//! Publicar: o aplicativo final de cada plataforma, em `<projeto>/dist/<plataforma>/`.
//!
//! | Plataforma | O que sai |
//! |---|---|
//! | Windows/Linux/macOS | um executável só (forms e assets embutidos; ícone e dados de versão no .exe; no Windows, assinado se houver certificado, veja `codesign`) |
//! | Android | APK assinado (arm64 + x86_64) |
//! | Navegador | pasta com `index.html` e o `.wasm` (sirva com qualquer servidor) |
//! | iOS | num Mac: `.app` para o simulador, ou (`ios_device`) o `.app` e o `.ipa` do iPhone, assinados com o certificado e o perfil da máquina (veja `ios_device`) |

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_core::Color;
use aylis_project::Project;

use crate::env::{self, exe};
use crate::process::{Control, Event, LineKind, Sink, cargo, run_tool};
use crate::{Target, copy_dir, file_name};

// Os instaladores `.exe` do Windows (NSIS e Inno Setup); o `.msi` fica aqui.
#[path = "win_installer.rs"]
pub mod win_installer;

/// Opções de uma publicação.
#[derive(Clone, Debug)]
pub struct Options {
    pub target: Target,
    /// Pasta de saída. `None` = `<projeto>/dist/<plataforma>`.
    pub out_dir: Option<PathBuf>,
    /// Compilação de desenvolvimento (mais rápida, sem otimizações): usada pelo Executar.
    pub debug: bool,
    /// Android: arquiteturas (`arm64-v8a`, `x86_64`). Vazio = todas.
    pub abis: Vec<String>,
    /// Features a mais do projeto (o Executar liga `inspect`: o canal com a IDE).
    pub features: Vec<String>,
    /// Android: AAB (o pacote da Play Store) em vez de APK.
    pub android_bundle: bool,
    /// Windows: também o instalador, do tipo do projeto (`publish.windows.installer`: o `.msi`,
    /// o NSIS ou o Inno Setup).
    pub installer: bool,
    /// Linux, a partir de um Linux: compilar num contêiner do Ubuntu 22.04, para o app abrir também
    /// nas distribuições mais antigas que esta ([`crate::linux_container`]).
    pub container: bool,
    /// Android: a chave do desenvolvedor (com as senhas). `None`: a de depuração.
    pub signing: Option<Signing>,
    /// O crate compilado no lugar da pasta do código do projeto (`None`: ela).
    pub crate_dir: Option<PathBuf>,
    /// Windows: não assinar nesta publicação, mesmo com certificado na máquina
    /// ([`crate::codesign`]).
    pub unsigned: bool,
    /// iOS: para o iPhone (ARM64, assinado com o certificado e o perfil da máquina, e o
    /// `.ipa`) em vez do simulador ([`crate::ios_device`]). Com `unsigned`, o `.ipa` sem a
    /// assinatura da Apple (para o Sideloadly assinar com o Apple ID de quem instala).
    pub ios_device: bool,
    /// iOS: o UDID do aparelho em que o app vai rodar (o perfil tem de listá-lo).
    pub ios_udid: Option<String>,
    /// iOS: o `.ipa` da App Store, assinado para a loja ([`crate::app_store`]).
    pub ios_store: bool,
    /// iOS: enviar o `.ipa` da loja ao App Store Connect.
    pub ios_upload: bool,
    /// iOS: o número da compilação na loja (`CFBundleVersion`). `None`: a versão.
    pub ios_build: Option<String>,
    /// Web: põe ao lado de cada texto da página o mesmo arquivo em Brotli, no máximo (`app.js.br`),
    /// para o servidor só entregar (o `ApiFiles` com `compression: brotli`, o `brotli_static` do
    /// nginx).
    pub brotli: bool,
}

impl Options {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            out_dir: None,
            debug: false,
            abis: Vec::new(),
            features: Vec::new(),
            android_bundle: false,
            installer: false,
            container: false,
            signing: None,
            crate_dir: None,
            unsigned: false,
            ios_device: false,
            ios_udid: None,
            ios_store: false,
            ios_upload: false,
            ios_build: None,
            brotli: false,
        }
    }
}

/// A chave de assinatura do Android e as senhas (só em memória).
#[derive(Clone, Debug)]
pub struct Signing {
    pub keystore: PathBuf,
    pub alias: String,
    pub store_password: String,
    pub key_password: String,
}

impl Signing {
    /// A chave do projeto com as senhas das variáveis `AYLIS_KEYSTORE_PASSWORD` e
    /// `AYLIS_KEY_PASSWORD` (sem a segunda, vale a primeira). `None` se o projeto não tem
    /// chave ou falta a senha.
    pub fn from_env(project: &Project) -> Option<Signing> {
        if project.publish.keystore.is_empty() {
            return None;
        }
        let store_password = std::env::var("AYLIS_KEYSTORE_PASSWORD").ok()?;
        let key_password = std::env::var("AYLIS_KEY_PASSWORD").unwrap_or_else(|_| store_password.clone());
        Some(Signing { keystore: project.file(&project.publish.keystore), alias: project.publish.key_alias.clone(), store_password, key_password })
    }
}

/// Cria uma chave de assinatura (como o "Generate Signed Bundle" do Android Studio): RSA
/// 2048, válida por 25 anos. `name` vai no certificado (`CN`).
pub fn create_keystore(path: &Path, alias: &str, password: &str, name: &str, control: &Control, sink: Sink) -> Result<(), String> {
    let java = env::java_bin().ok_or("Java (JDK 17+) não encontrado")?;
    if path.exists() {
        return Err(format!("{} já existe", path.display()));
    }
    if password.chars().count() < 6 {
        return Err("a senha precisa ter pelo menos 6 caracteres".into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let dname = format!("CN={}", name.replace(',', " "));
    run_tool(
        Command::new(java.join(exe("keytool")))
            .args(["-genkeypair", "-keystore"])
            .arg(path)
            .args(["-storetype", "PKCS12", "-alias", alias, "-keyalg", "RSA", "-keysize", "2048", "-validity", "9125", "-dname", &dname])
            .args(["-storepass", password, "-keypass", password]),
        control,
        sink,
        LineKind::Tool,
    )
}

/// O bundletool do Google (monta o AAB): o escolhido nas Opções da IDE ou na pasta de
/// ferramentas do aylis.
pub fn bundletool() -> Option<PathBuf> {
    crate::settings::tool("bundletool")
        .or_else(|| crate::toolpacks::installed_dir("bundletool").map(|d| d.join("bundletool.jar")).filter(|p| p.is_file()))
        .or_else(|| crate::dap::tools_dir().map(|d| d.join("bundletool.jar")))
        .filter(|p| p.is_file())
}

/// O WiX (monta o .msi): o escolhido nas Opções da IDE, o pacote `wix` (o `wix.dll`, que roda
/// pelo `dotnet`), a pasta de ferramentas do aylis ou o PATH.
pub fn wix() -> Option<PathBuf> {
    crate::settings::tool("wix")
        .or_else(|| crate::toolpacks::installed_dir("wix").map(|d| d.join("wix.dll")))
        .filter(|p| p.is_file())
        .or_else(|| crate::dap::tools_dir().map(|d| d.join("wix").join(exe("wix"))).filter(|p| p.is_file()))
        .or_else(|| crate::which("wix"))
}

/// O comando do WiX: o `.dll` do pacote roda pelo `dotnet` (é uma ferramenta do .NET sem
/// executável próprio); o `.exe`, direto.
fn wix_command(wix: &Path) -> Result<Command, String> {
    if wix.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
        let dotnet = crate::which("dotnet").ok_or("o WiX do pacote precisa do .NET (o pacote dotnet ou o instalado)")?;
        let mut c = Command::new(dotnet);
        c.arg(wix);
        return Ok(c);
    }
    Ok(Command::new(wix))
}

/// O que foi gerado.
#[derive(Clone, Debug)]
pub struct Published {
    /// O arquivo principal (o .exe, o .apk, o index.html, o .app).
    pub main: PathBuf,
    /// A pasta com tudo.
    pub dir: PathBuf,
}

/// Publica o projeto. Demora (compila em modo otimizado): rode numa thread de trabalho.
pub fn publish(project: &Project, options: &Options, control: &Control, sink: Sink) -> Result<Published, String> {
    // A versão gravada (a do projeto ou a da última tag do git) resolvida uma vez, para todas as
    // plataformas saírem com a mesma; sem git ou sem tag, a publicação para aqui. O código é
    // gerado do projeto como está (a versão da tag não vai para o `Cargo.toml`).
    let source = project;
    let resolved = project.with_published_version()?;
    let project = &resolved;
    let out = options.out_dir.clone().unwrap_or_else(|| project.dir().join("dist").join(options.target.id()));
    // O `.ico` do Windows com todos os tamanhos (o build põe no .exe) e, de um SVG, o PNG da
    // janela e da bandeja saem antes de compilar.
    if !project.publish.icon.is_empty() {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        for w in icon.warnings() {
            sink(Event::Line(format!("ícone: {w}"), LineKind::Tool));
        }
        crate::icons::windows(&icon, &project.dir().join(aylis_build::APP_ICON))?;
        if aylis_build::is_svg(&project.publish.icon) {
            crate::icons::window_png(&icon, &project.dir())?;
        }
    }
    crate::build::fetch_aylis(source, control, sink)?;
    aylis_project::codegen::generate(source)?;
    if let Some(note) = aylis_project::codegen::pinned_version_note(source) {
        sink(Event::Line(note, LineKind::Tool));
    }
    if !project.code_dir().join("src/lib.rs").is_file() {
        return Err("o projeto não tem src/lib.rs (foi criado por uma versão antiga da IDE e o main.rs foi editado): \
                    mova o código para src/lib.rs com uma função app(), como num projeto novo"
            .into());
    }
    // Montada à parte: a pasta de saída só muda com tudo pronto, e só no que é da publicação.
    let output = crate::publish_out::Output::begin(&project.dir(), &out)?;
    let work = output.work().to_path_buf();
    let mut placed = |event| {
        sink(match event {
            Event::Line(text, kind) => Event::Line(output.placed_text(&text), kind),
            Event::Step(text) => Event::Step(output.placed_text(&text)),
            other => other,
        })
    };
    // O site da API vai dentro do executável já compactado; o Executar não espera por isso.
    let _placed = if options.debug { None } else { Some(crate::precompress::assets(project, control, &mut placed)?) };
    let made = match options.target {
        Target::Desktop => desktop_rust(project, options, &work, control, &mut placed),
        Target::Android => android(project, options, &work, control, &mut placed),
        Target::Web => web(project, options, &work, control, &mut placed),
        Target::Ios => ios(project, options, &work, control, &mut placed),
        Target::Linux => linux_wsl(project, options, &work, control, &mut placed),
        Target::WindowsArm64 => windows_arm64(project, options, &work, control, &mut placed),
    };
    let made = made.and_then(|m| {
        if options.brotli && options.target == Target::Web {
            crate::precompress::folder(project, &work, control, &mut placed)?;
        }
        Ok(m)
    });
    let made = made.map_err(|e| {
        let _ = std::fs::remove_dir_all(&work);
        output.placed_text(&e)
    })?;
    let published = Published { main: output.placed(&made.main), dir: output.placed(&made.dir) };
    let kept = output.finish()?;
    if kept > 0 {
        sink(Event::Line(format!("{}: {kept} item(ns) que não são desta publicação ficaram como estavam", out.display()), LineKind::Tool));
    }
    Ok(published)
}

/// Windows ARM64: o mesmo desktop em Rust, compilado para `aarch64-pc-windows-msvc` (de um x64,
/// de forma cruzada, pelo C++ para ARM64 do Visual Studio), com o runtime do Visual C++ de ARM64
/// e o instalador para ARM64.
fn windows_arm64(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    if !cfg!(windows) {
        return Err("o Windows ARM64 publica a partir de um Windows".into());
    }
    if project.publish.windows.webview2_runtime() == aylis_project::WebView2Runtime::Fixed {
        return Err("o runtime de versão fixa do WebView2 do Aylis é o de x64: para o Windows ARM64, use o do Windows (Projeto → Windows → WebView2)".into());
    }
    if !crate::env::rust_has_target(crate::WINDOWS_ARM64_TRIPLE) {
        return Err(format!("falta o alvo do Rust {0} (rustup target add {0}; Ferramentas → Verificar ambiente → Windows ARM64)", crate::WINDOWS_ARM64_TRIPLE));
    }
    desktop_rust(project, options, out, control, sink)
}

/// Linux pelo WSL: o executável otimizado e, com `installer`, o pacote `.deb`.
fn linux_wsl(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    let distro = crate::wsl::distro().ok_or("nenhuma distribuição Linux no WSL (Ferramentas → Verificar ambiente instala o Ubuntu)")?;
    let app_file = file_name(project.app_name());
    // Compila no WSL, na pasta-espelho (o `Cargo.toml` do projeto tem os caminhos do Windows);
    // os pacotes que só o Linux monta (o `.rpm`, o AppImage e o Flatpak), pelo publicar do Linux
    // (o `aylis-tool` de Linux no WSL), com o pacote igual ao do Linux. A distribuição é a `Ubuntu-22.04`, que tem a
    // glibc mínima (`crate::glibc`): ligado na 2.43 do Ubuntu 26.04, o app não abria no Mint 22
    // (22/11).
    let linux_only = options.installer && project.publish.linux.kind() != aylis_project::LinuxInstaller::Deb;
    if linux_only {
        let script = crate::wsl::publish_with_tool_script(project, out, options.installer);
        let code = crate::wsl::run(&distro, &script, control, sink, false)?;
        crate::wsl_disk::after_build(&distro, sink);
        match code {
            Some(0) | None => {}
            Some(3) => return Err("o Rust não está instalado no Linux do WSL (Ferramentas → Verificar ambiente instala)".into()),
            Some(c) => return Err(format!("a publicação no WSL terminou com código {c} (veja as mensagens)")),
        }
        let deb = std::fs::read_dir(out).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| ["deb", "rpm", "AppImage", "flatpak"].iter().any(|k| x.eq_ignore_ascii_case(k)))));
        let app = out.join(&app_file);
        return Ok(Published { main: deb.unwrap_or_else(|| app.join(&app_file)), dir: app });
    }
    let script = crate::wsl::publish_script(project, out, &app_file);
    let code = crate::wsl::run(&distro, &script, control, sink, false)?;
    crate::wsl_disk::after_build(&distro, sink);
    match code {
        Some(0) | None => {}
        Some(3) => return Err("o Rust não está instalado no Linux do WSL (Ferramentas → Verificar ambiente instala)".into()),
        Some(c) => return Err(format!("a compilação no WSL terminou com código {c} (veja as mensagens)")),
    }
    if project.kind == aylis_project::ProjectKind::Library {
        let lib = out.join(crate::wsl::linux_library_file(project));
        sink(Event::Line(format!("{} ({})", lib.display(), size(&lib)), LineKind::Tool));
        check_glibc(&lib, sink);
        return Ok(Published { main: lib, dir: out.to_path_buf() });
    }
    let exe = out.join(&app_file);
    sink(Event::Line(format!("{} ({})", exe.display(), size(&exe)), LineKind::Tool));
    check_glibc(&exe, sink);
    let beside = win_installer::copy_files(project, &project.publish.linux.files, "publish.linux.files", out, sink)?;
    if project.kind == aylis_project::ProjectKind::Service {
        // A unidade do systemd ao lado (com o caminho do executável no Linux; o `--install` grava
        // a dele com o caminho da hora). Sem pacote: o serviço se registra pelo `--install`.
        let name = project.service_name();
        if !aylis_project::valid_service_name(&name) {
            return Err(format!("'{name}' não serve como nome de serviço (Projeto → Opções: letras, números, '-', '_' e '.')"));
        }
        let unit = out.join(format!("{name}.service"));
        let exe_linux = crate::wsl::to_linux(&exe);
        std::fs::write(&unit, aylis_project::service::systemd_unit(project, &exe_linux)).map_err(|e| format!("{}: {e}", unit.display()))?;
        sink(Event::Line(format!("Serviço '{name}': no Linux, registre com \"{}./{app_file} --install\" e tire com --uninstall ({} ao lado).", if user_service(project) { "" } else { "sudo " }, unit.display()), LineKind::Tool));
        return Ok(Published { main: exe, dir: out.to_path_buf() });
    }
    if options.installer {
        // O mesmo `.deb` do Linux, montado aqui (o executável veio do WSL), com os arquivos que o
        // projeto pede ao lado dele.
        let mut files = vec![(app_file.clone(), exe)];
        files.extend(beside.iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().to_string(), p.clone()))));
        let deb = linux_package(project, &files, &app_file, out, sink)?;
        return Ok(Published { main: deb, dir: out.to_path_buf() });
    }
    Ok(Published { main: exe, dir: out.to_path_buf() })
}

fn profile(options: &Options) -> &'static str {
    if options.debug { "debug" } else { "release" }
}

/// Depois de compilar para o Linux: o que o executável pede à glibc (`crate::glibc`, a mínima
/// decidida em 22/11). Passar dela é um aviso: o app abre nesta máquina, mas não nas
/// distribuições mais antigas (os da 0.9.1, ligados no Ubuntu 26.04, no Mint 22).
/// Devolve se está dentro do mínimo.
fn check_glibc(exe: &Path, sink: Sink) -> bool {
    match crate::glibc::check_file(exe) {
        Ok(req) => {
            let asked = req.glibc.map(|v| v.iter().map(u32::to_string).collect::<Vec<_>>().join(".")).unwrap_or_else(|| "nenhuma".into());
            sink(Event::Line(format!("glibc pedida: {asked} (abre na {} ou mais nova)", crate::glibc::minimum_text()), LineKind::Tool));
            true
        }
        Err(e) => {
            sink(Event::Line(format!("⚠ {e}"), LineKind::Tool));
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Desktop

fn desktop_rust(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    static_crt_skia(project, control, sink)?;
    sink(Event::Step(format!("Compilando {} ({})…", project.name, if options.debug { "desenvolvimento" } else { "otimizado" })));
    // O binário do projeto (`output.bin`, ou o `[[bin]]`; I08 do Tabernáculo).
    let package = project.bin_name();
    let library = project.kind == aylis_project::ProjectKind::Library;
    let mut args = if library { vec!["build", "--lib"] } else { vec!["build", "--bin", package.as_str()] };
    if !options.debug {
        args.push("--release");
    }
    // Outro alvo (o Windows ARM64): o executável e o que vai ao lado dele são dessa arquitetura.
    let triple = options.target.rust_triple();
    if let Some(triple) = triple {
        args.extend(["--target", triple]);
    }
    let container = cfg!(target_os = "linux") && (options.container || crate::linux_container::enabled());
    let built = if container { crate::linux_container::cargo(project, &args, control, sink)? } else { cargo("cargo", &args, &project.code_dir(), &[], control, sink)? };
    if library {
        return publish_library(project, &built, out, sink);
    }
    let exe_path = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "bin"))
        .find_map(|a| a.executable.clone())
        .ok_or("o cargo não informou o executável")?;
    let name = format!("{}{}", file_name(project.app_name()), std::env::consts::EXE_SUFFIX);
    let dest = out.join(&name);
    std::fs::copy(&exe_path, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    sink(Event::Line(format!("{} ({})", dest.display(), size(&dest)), LineKind::Tool));
    if cfg!(target_os = "linux") && !check_glibc(&dest, sink) && !container {
        sink(Event::Line("Para o app abrir também nas distribuições mais antigas, publique com --container (compila num Ubuntu 22.04, pelo podman ou pelo docker).".into(), LineKind::Tool));
    }
    let mut extra = if triple.is_none() {
        ray_tracing_dlls(project, out, sink)?
    } else {
        if cfg!(windows) && uses_ray_tracing(project) {
            sink(Event::Line("Traçado de raios: o compilador DXC desta máquina é o de x64; o app para Windows ARM64 desenha o 3D sem raios.".into(), LineKind::Tool));
        }
        Vec::new()
    };
    // Os arquivos que o projeto pede ao lado do executável (DLLs de terceiros).
    if cfg!(windows) {
        extra.extend(match triple {
            Some(_) => visual_cpp_runtime_for(project, out, "arm64", sink)?,
            None => visual_cpp_runtime(project, out, sink)?,
        });
        extra.extend(webview2_fixed_runtime(project, out, control, sink)?);
        extra.extend(win_installer::copy_extra_files(project, out, sink)?);
    }
    // No Linux, as bibliotecas de terceiros (`publish.linux.files`), achadas pelo `rpath`.
    if cfg!(target_os = "linux") {
        extra.extend(win_installer::copy_files(project, &project.publish.linux.files, "publish.linux.files", out, sink)?);
    }
    // O serviço: o que o registra no sistema (o executável faz com `--install`; a unidade e o
    // `.plist` vão ao lado dele para quem registra à mão).
    if project.kind == aylis_project::ProjectKind::Service {
        extra.extend(service_files(project, &dest, out, sink)?);
    }
    // A assinatura (Authenticode) com o certificado da máquina: o `.exe` antes de entrar no
    // instalador, e o instalador depois. Sem certificado, um aviso só; o Executar não assina.
    let signing = if cfg!(windows) && !options.debug {
        crate::codesign::plan(options.unsigned || project.publish.windows.skip_signing, crate::codesign::Config::from_settings())
    } else {
        crate::codesign::Plan::Skip
    };
    crate::codesign::apply(&signing, std::slice::from_ref(&dest), true, control, sink)?;
    // O manifesto do `Updater` (depois da assinatura: o SHA-256 é o do `.exe` que vai subir).
    // Com os arquivos ao lado do `.exe` (as DLLs), o manifesto leva todos (`files`).
    let updater = cfg!(windows) && aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "Updater");
    if updater {
        let manifest = write_update_manifest(project, &dest, &extra, None)?;
        sink(Event::Line(format!("{} (suba junto com o executável)", manifest.display()), LineKind::Tool));
    }
    // Console: a pasta com o executável (o instalador e o atalho no menu são de quem tem janela).
    // O serviço tem instalador no Windows (registra o serviço) e se registra pelo `--install` nos
    // outros sistemas.
    let no_installer = project.kind == aylis_project::ProjectKind::Console || (project.kind == aylis_project::ProjectKind::Service && !cfg!(windows));
    if no_installer {
        if options.installer {
            sink(Event::Line(format!("Sem instalador para um projeto de {}: a pasta publicada é o programa.", project.kind.title().to_lowercase()), LineKind::Tool));
        }
        return Ok(Published { main: dest, dir: out.to_path_buf() });
    }
    if options.installer && cfg!(windows) {
        // O tipo de instalador do projeto (`publish.windows.installer`): o `.msi` é o padrão.
        let (main, kind) = match project.publish.windows.kind() {
            aylis_project::WindowsInstaller::Msi => (windows_installer(project, &dest, &extra, out, control, sink)?, "msi"),
            aylis_project::WindowsInstaller::Nsis => (win_installer::nsis(project, &dest, &extra, out, control, sink)?, "nsis"),
            aylis_project::WindowsInstaller::Inno => (win_installer::inno(project, &dest, &extra, out, control, sink)?, "inno"),
        };
        crate::codesign::apply(&signing, std::slice::from_ref(&main), false, control, sink)?;
        // O `Updater` roda o instalador em silêncio (o `.msi` instala para todos: o UAC).
        if updater {
            write_update_manifest(project, &dest, &extra, Some((&main, kind, kind == "msi")))?;
        }
        return Ok(Published { main, dir: out.to_path_buf() });
    }
    // No Linux, o pacote de `publish.linux.installer` (o `.deb` por padrão), com o executável e
    // os arquivos que o projeto pede.
    if options.installer && cfg!(target_os = "linux") {
        let mut files = vec![(name.clone(), dest.clone())];
        files.extend(extra.iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().to_string(), p.clone()))));
        let package = linux_package(project, &files, &name, out, sink)?;
        return Ok(Published { main: package, dir: out.to_path_buf() });
    }
    linux_menu_shortcut(project, &dest, sink);
    Ok(Published { main: dest, dir: out.to_path_buf() })
}

/// A biblioteca publicada (`kind: library`): o `cdylib` (a DLL, `.so` ou `.dylib`) na pasta, com
/// o nome que o cargo deu (o que o hospedeiro carrega).
fn publish_library(project: &Project, built: &crate::process::CargoOutput, out: &Path, sink: Sink) -> Result<Published, String> {
    let file = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "cdylib"))
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|x| x == std::env::consts::DLL_EXTENSION))
        .ok_or("o cargo não informou a biblioteca (o crate-type \"cdylib\" do Cargo.toml)")?;
    let dest = out.join(file.file_name().ok_or("biblioteca sem nome")?);
    std::fs::copy(file, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    sink(Event::Line(format!("{} ({})", dest.display(), size(&dest)), LineKind::Tool));
    if cfg!(windows) {
        visual_cpp_runtime(project, out, sink)?;
    }
    sink(Event::Line(format!("Funções exportadas: as `extern \"C\"` do src/lib.rs (a do esqueleto: {}).", aylis_project::LIBRARY_ENTRY), LineKind::Tool));
    Ok(Published { main: dest, dir: out.to_path_buf() })
}

/// O serviço do Linux é do usuário que o registra (sem o root).
fn user_service(project: &Project) -> bool {
    project.service.scope == aylis_project::ServiceScope::User
}

/// Ao lado do executável de um serviço: a unidade do systemd (Linux) e o `.plist` do launchd
/// (macOS). O `--install` grava os dele com o caminho do executável na hora; estes levam o da
/// pasta publicada, para editar se o programa for para outro lugar.
fn service_files(project: &Project, exe: &Path, out: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let name = project.service_name();
    if !aylis_project::valid_service_name(&name) {
        return Err(format!("'{name}' não serve como nome de serviço (Projeto → Opções: letras, números, '-', '_' e '.')"));
    }
    let mut files = Vec::new();
    let exe_text = exe.display().to_string();
    if cfg!(target_os = "linux") {
        let unit = out.join(format!("{name}.service"));
        std::fs::write(&unit, aylis_project::service::systemd_unit(project, &exe_text)).map_err(|e| format!("{}: {e}", unit.display()))?;
        files.push(unit);
    }
    if cfg!(target_os = "macos") {
        let plist = out.join(format!("{name}.plist"));
        std::fs::write(&plist, aylis_project::service::launchd_plist(project, &exe_text)).map_err(|e| format!("{}: {e}", plist.display()))?;
        files.push(plist);
    }
    let exe_name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    sink(Event::Line(
        if cfg!(target_os = "linux") && user_service(project) {
            format!("Serviço '{name}': registre com \"{exe_name} --install\" (sem sudo: ele é do usuário) e tire com --uninstall.")
        } else {
            format!("Serviço '{name}': registre com \"{exe_name} --install\" (como administrador; no Linux e no macOS, sudo) e tire com --uninstall.")
        },
        LineKind::Tool,
    ));
    Ok(files)
}

/// Um GUID estável derivado do texto (o UpgradeCode: o mesmo em todas as versões, para o
/// Windows trocar a versão antiga pela nova).
fn stable_guid(text: &str) -> String {
    // FNV-1a de 128 bits feito com duas metades de 64.
    let hash = |seed: u64| text.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let (a, b) = (hash(0xcbf29ce484222325), hash(0x84222325cbf29ce4));
    let hex = format!("{a:016X}{b:016X}");
    format!("{}-{}-4{}-8{}-{}", &hex[0..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..32])
}

/// O instalador do Windows (`.msi`, pelo WiX): instala em Arquivos de Programas, com atalho
/// no menu Iniciar e desinstalação em Aplicativos; uma versão nova substitui a anterior.
fn windows_installer(project: &Project, exe_path: &Path, extra: &[PathBuf], out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let wix = wix().ok_or("WiX não encontrado (Ferramentas → Verificar ambiente instala o pacote wix)")?;
    win_installer::check_windows_options(&project.publish.windows)?;
    sink(Event::Step("Montando o instalador (.msi)…".into()));
    let wxs = wix_source(project, exe_path, extra);
    let wxs_path = out.join("instalador.wxs");
    std::fs::write(&wxs_path, wxs).map_err(|e| e.to_string())?;
    let msi = out.join(format!("{}-{}.msi", file_name(project.app_name()), project.version()));
    run_tool(wix_command(&wix)?.arg("build").arg(&wxs_path).arg("-arch").arg(if win_installer::is_arm64_exe(exe_path) { "arm64" } else { "x64" }).arg("-o").arg(&msi), control, sink, LineKind::Tool)?;
    let _ = std::fs::remove_file(&wxs_path);
    let _ = std::fs::remove_file(msi.with_extension("wixpdb"));
    sink(Event::Line(format!("{} ({})", msi.display(), size(&msi)), LineKind::Tool));
    Ok(msi)
}

/// O `.wxs` do instalador `.msi` (o que o `wix build` compila).
pub fn wix_source(project: &Project, exe_path: &Path, extra: &[PathBuf]) -> String {
    let app = xml_escape(project.app_name());
    let publisher = xml_escape(if project.publish.publisher.is_empty() { project.app_name() } else { &project.publish.publisher });
    // O MSI quer a versão com 4 partes, cada uma até 65535, só números: a de antes do `-`
    // (a beta `1.2.0-beta.1` sai `1.2.0.0`, como a final).
    let version = aylis_build::version4(project.version());
    let exe_name = exe_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let upgrade = stable_guid(&project.identifier());
    // Os arquivos ao lado do executável (o compilador DXC do traçado de raios).
    // Um componente por arquivo: o WiX recusa o GUID automático num componente com mais de um
    // arquivo com versão (o runtime do Visual C++ junto do executável dava o WIX0368).
    let extra_files: String = extra
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_dir())
        .map(|(i, p)| format!("\n        <Component Id=\"Extra{i}\" Guid=\"*\">\n          <File Id=\"Extra{i}\" Source=\"{}\" KeyPath=\"yes\" />\n        </Component>", xml_escape(&p.display().to_string())))
        .collect();
    let extra_refs: String = extra.iter().enumerate().filter(|(_, p)| !p.is_dir()).map(|(i, _)| format!("\n      <ComponentRef Id=\"Extra{i}\" />")).collect();
    // As pastas (o runtime de versão fixa do WebView2) vão inteiras, com o nome delas: o
    // `Files` do WiX 5 gera um componente por arquivo.
    let extra_dirs: Vec<(usize, &PathBuf)> = extra.iter().enumerate().filter(|(_, p)| p.is_dir()).collect();
    let dir_entries: String = extra_dirs
        .iter()
        .map(|(i, p)| format!("\n        <Directory Id=\"ExtraDir{i}\" Name=\"{}\" />", xml_escape(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
        .collect();
    let dir_files: String = extra_dirs.iter().map(|(i, p)| format!("\n      <Files Directory=\"ExtraDir{i}\" Include=\"{}\\**\" />", xml_escape(&p.display().to_string()))).collect();
    // O WebView2 de versão fixa no Windows 10: a leitura para as contas de contêiner de app
    // (`win_installer::WEBVIEW2_FIXED_GRANTS`), pelo `icacls` como sistema, depois de copiar os
    // arquivos. Sem a barra no fim do caminho: entre aspas, ela escaparia a aspa.
    let webview_acl: String = win_installer::webview2_fixed_dir(extra)
        .map(|name| {
            let name = xml_escape(&name);
            let actions: String = win_installer::WEBVIEW2_FIXED_GRANTS
                .iter()
                .enumerate()
                .map(|(i, grant)| format!("\n    <CustomAction Id=\"AylisWebView2Acl{i}\" Directory=\"INSTALLFOLDER\" ExeCommand=\"&quot;[System64Folder]icacls.exe&quot; &quot;[INSTALLFOLDER]{name}&quot; /grant {grant}\" Execute=\"deferred\" Impersonate=\"no\" Return=\"ignore\" />"))
                .collect();
            let custom: String = (0..win_installer::WEBVIEW2_FIXED_GRANTS.len()).map(|i| format!("\n      <Custom Action=\"AylisWebView2Acl{i}\" Before=\"InstallFinalize\" Condition=\"NOT REMOVE\" />")).collect();
            format!("{actions}\n    <InstallExecuteSequence>{custom}\n    </InstallExecuteSequence>")
        })
        .unwrap_or_default();
    let icon = if project.publish.icon.is_empty() { String::new() } else { format!("\n    <Property Id=\"ARPPRODUCTICON\" Value=\"AppIcon\" />\n    <Icon Id=\"AppIcon\" SourceFile=\"{}\" />", xml_escape(&exe_path.display().to_string())) };
    // Os prefixos dos `UrlScheme` e os de `publish.windows.url_schemes`: registrados na
    // instalação e tirados na desinstalação.
    let schemes = windows_url_schemes(project);
    let scheme_ref = if schemes.is_empty() { "" } else { "\n      <ComponentRef Id=\"UrlSchemes\" />" };
    let scheme_component = if schemes.is_empty() {
        String::new()
    } else {
        let exe_quoted = format!("&quot;[INSTALLFOLDER]{}&quot;", xml_escape(&exe_name));
        let keys: String = schemes
            .iter()
            .enumerate()
            .map(|(i, (scheme, description))| {
                let description = xml_escape(if description.is_empty() { project.app_name() } else { description });
                let key_path = if i == 0 { " KeyPath=\"yes\"" } else { "" };
                format!(
                    "\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\{scheme}\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Type=\"string\" Value=\"URL:{description}\"{key_path} />\n          <RegistryValue Name=\"URL Protocol\" Type=\"string\" Value=\"\" />\n          <RegistryKey Key=\"DefaultIcon\"><RegistryValue Type=\"string\" Value=\"{exe_quoted},0\" /></RegistryKey>\n          <RegistryKey Key=\"shell\\open\\command\"><RegistryValue Type=\"string\" Value=\"{exe_quoted} &quot;%1&quot;\" /></RegistryKey>\n        </RegistryKey>"
                )
            })
            .collect();
        format!("\n      <Component Id=\"UrlSchemes\" Guid=\"*\">{keys}\n      </Component>")
    };
    // Os AppUserModelID que as notificações gravam (o app, na primeira): tirados na desinstalação.
    let app_ids: String = notification_app_ids(project)
        .iter()
        .map(|id| format!("\n        <RemoveRegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\AppUserModelId\\{id}\" Action=\"removeOnUninstall\" />"))
        .collect();
    // As chaves do app (`publish.windows.uninstall_registry`): só apagadas na desinstalação.
    let app_ids: String = app_ids
        + &project
            .publish
            .windows
            .uninstall_registry
            .iter()
            .filter_map(|k| aylis_project::uninstall_registry_key(k).ok())
            .map(|key| format!("\n        <RemoveRegistryKey Root=\"HKCU\" Key=\"{}\" Action=\"removeOnUninstall\" />", xml_escape(&key)))
            .collect::<String>();
    // O AppUserModelID no atalho (o mesmo que o app põe no processo).
    let aumid = Some(project.publish.windows.app_user_model_id.trim()).filter(|id| aylis_project::valid_app_user_model_id(id));
    // O ativador das notificações do AppUserModelID: o `CustomActivator` e o `LocalServer32` do
    // CLSID apontando para o exe (o toque com o app fechado, os botões que não abrem o app).
    let toast_ref = if aumid.is_some() { "\n      <ComponentRef Id=\"ToastActivator\" />" } else { "" };
    let scheme_component = scheme_component
        + &aumid
            .map(|id| {
                let clsid = aylis_core::platform::clsid_text(aylis_core::platform::toast_activator_clsid(id));
                let exe_quoted = format!("&quot;[INSTALLFOLDER]{}&quot;", xml_escape(&exe_name));
                format!(
                    "\n      <Component Id=\"ToastActivator\" Guid=\"*\">\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\AppUserModelId\\{id}\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Name=\"DisplayName\" Type=\"string\" Value=\"{}\" KeyPath=\"yes\" />\n          <RegistryValue Name=\"CustomActivator\" Type=\"string\" Value=\"{clsid}\" />\n        </RegistryKey>\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\CLSID\\{clsid}\\LocalServer32\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Type=\"string\" Value=\"{exe_quoted} {}\" />\n        </RegistryKey>\n      </Component>",
                    xml_escape(project.app_name()),
                    aylis_core::platform::TOAST_ACTIVATED_ARG
                )
            })
            .unwrap_or_default();
    // O serviço (`kind: service`): o Windows Installer registra, inicia (início automático), para
    // e tira o serviço; o executável roda com `--service` (o que o SCM chama). Sem atalho.
    let service = project.kind == aylis_project::ProjectKind::Service;
    let service_xml = if service {
        let name = xml_escape(&project.service_name());
        let display = xml_escape(project.service_display_name());
        let description = project.service.description.trim();
        let description = if description.is_empty() { String::new() } else { format!(" Description=\"{}\"", xml_escape(description)) };
        let (start, control_start) = match project.service.start {
            aylis_project::ServiceStart::Auto => ("auto", " Start=\"install\""),
            aylis_project::ServiceStart::Manual => ("demand", ""),
        };
        format!(
            "\n          <ServiceInstall Id=\"AylisService\" Name=\"{name}\" DisplayName=\"{display}\"{description} Type=\"ownProcess\" Start=\"{start}\" ErrorControl=\"normal\" Arguments=\"--service\" Vital=\"yes\" />\n          <ServiceControl Id=\"AylisServiceControl\" Name=\"{name}\"{control_start} Stop=\"both\" Remove=\"uninstall\" Wait=\"yes\" />"
        )
    } else {
        String::new()
    };
    let start_menu = if service {
        String::new()
    } else {
        format!(
            "\n    <StandardDirectory Id=\"ProgramMenuFolder\">\n      <Component Id=\"StartMenu\" Guid=\"*\">\n        <Shortcut Id=\"AppShortcut\" Name=\"{app}\" Target=\"[INSTALLFOLDER]{exe_name}\" WorkingDirectory=\"INSTALLFOLDER\"{shortcut_end}\n        <RegistryValue Root=\"HKCU\" Key=\"Software\\aylis\\{app}\" Name=\"atalho\" Type=\"integer\" Value=\"1\" KeyPath=\"yes\" />{app_ids}\n      </Component>{scheme_component}\n    </StandardDirectory>",
            shortcut_end = shortcut_end(aumid),
        )
    };
    let start_menu_ref = if service { "" } else { "\n      <ComponentRef Id=\"StartMenu\" />" };
    let (scheme_ref, toast_ref) = if service { ("", "") } else { (scheme_ref, toast_ref) };
    format!(
        r#"<!-- Gerado pelo aylis (Publicar → Windows → instalador). -->
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="{app}" Manufacturer="{publisher}" Version="{version}" UpgradeCode="{upgrade}" Scope="perMachine">
    <MajorUpgrade AllowSameVersionUpgrades="yes" DowngradeErrorMessage="Uma versão mais nova de {app} já está instalada." />
    <MediaTemplate EmbedCab="yes" />{icon}
    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="{app}">
        <Component Id="MainExe" Guid="*">
          <File Id="AppExe" Source="{source}" KeyPath="yes" />{service_xml}
        </Component>{extra_files}{dir_entries}
      </Directory>
    </StandardDirectory>{start_menu}
    <Feature Id="Main" Title="{app}">
      <ComponentRef Id="MainExe" />{extra_refs}{start_menu_ref}{scheme_ref}{toast_ref}{dir_files}
    </Feature>{webview_acl}
  </Package>
</Wix>
"#,
        source = xml_escape(&exe_path.display().to_string()),
    )
}

/// O fim do `<Shortcut>` do menu Iniciar: com o AppUserModelID, a propriedade dentro dele.
fn shortcut_end(aumid: Option<&str>) -> String {
    match aumid {
        Some(id) => format!(">\n          <ShortcutProperty Key=\"System.AppUserModel.ID\" Value=\"{id}\" />\n        </Shortcut>"),
        None => " />".to_string(),
    }
}

/// O que está na pasta do app além do executável `exe` (arquivos e pastas, em ordem): o que o
/// instalador leva ao lado dele (os testes dos instaladores).
#[cfg(test)]
fn beside_exe(dir: &Path, exe: &Path) -> Result<Vec<PathBuf>, String> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.as_path() != exe).collect();
    list.sort();
    Ok(list)
}

// ---------------------------------------------------------------------------
// Android

/// Arquivos do Android usados na compilação.
struct AndroidTools {
    ndk: PathBuf,
    build_tools: PathBuf,
    platform_jar: PathBuf,
    java: PathBuf,
}

fn android_tools() -> Result<AndroidTools, String> {
    let sdk = env::android_sdk().ok_or("Android SDK não encontrado (Ferramentas → Verificar ambiente)")?;
    Ok(AndroidTools {
        ndk: env::android_ndk(&sdk).ok_or("NDK não encontrado (Ferramentas → Verificar ambiente)")?,
        build_tools: env::android_build_tools(&sdk).ok_or("build tools do Android não encontradas")?,
        platform_jar: env::android_platform(&sdk).ok_or("plataforma do Android não encontrada")?.join("android.jar"),
        java: env::java_bin().ok_or("Java (JDK 17+) não encontrado")?,
    })
}

/// O ABI do primeiro aparelho conectado (para o Executar compilar só o necessário).
pub fn device_abi(serial: Option<&str>) -> Option<String> {
    let sdk = env::android_sdk()?;
    let adb = env::adb(&sdk).display().to_string();
    let mut args = Vec::new();
    if let Some(s) = serial {
        args.extend(["-s", s]);
    }
    args.extend(["shell", "getprop", "ro.product.cpu.abi"]);
    env::output(&adb, &args).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// O que o `armeabi-v7a` precisa antes de compilar: o alvo do Rust (o pacote
/// `rust-android-armv7` no toolchain do Aylis; com o rustup, `rustup target add`) e o Skia de 32
/// bits (o pacote `skia-android-armv7`). Devolve o `SKIA_BINARIES_URL` que aponta para ele.
fn armv7_prerequisites(control: &Control, sink: Sink) -> Result<String, String> {
    let triple = crate::skia_android::TRIPLE;
    if !env::rust_has_target(triple) {
        if crate::toolpacks::installed_dir("rust").is_some() {
            sink(Event::Step("Instalando o Rust para Android de 32 bits…".into()));
            env::install_package("rust-android-armv7", control, sink)?;
        } else {
            return Err(format!("falta o alvo do Rust para Android de 32 bits: rustup target add {triple}"));
        }
    }
    let skia = match crate::toolpacks::installed_dir(crate::skia_android::PACKAGE) {
        Some(dir) => dir,
        None => {
            sink(Event::Step("Instalando o Skia para Android de 32 bits…".into()));
            env::install_package(crate::skia_android::PACKAGE, control, sink)?;
            crate::toolpacks::installed_dir(crate::skia_android::PACKAGE).ok_or("o pacote do Skia de 32 bits não ficou instalado")?
        }
    };
    Ok(crate::skia_android::binaries_url(&skia))
}

/// As arquiteturas do APK: as pedidas no publicar (`Options::abis`, o Executar põe a do
/// aparelho), senão as do projeto (`publish.android.abis`), senão as padrão (arm64 e x86_64).
fn android_abis(project: &Project, options: &Options) -> Result<Vec<(&'static str, &'static str)>, String> {
    let wanted = if options.abis.is_empty() { &project.publish.android.abis } else { &options.abis };
    if wanted.is_empty() {
        return Ok(env::ANDROID_ABIS.to_vec());
    }
    let unknown: Vec<&str> = wanted.iter().map(|a| a.trim()).filter(|a| !env::ANDROID_ALL_ABIS.iter().any(|(abi, _)| abi == a)).collect();
    if !unknown.is_empty() {
        let known: Vec<&str> = env::ANDROID_ALL_ABIS.iter().map(|(abi, _)| *abi).collect();
        return Err(format!("arquitetura não suportada: {} (as aceitas: {})", unknown.join(", "), known.join(", ")));
    }
    Ok(env::ANDROID_ALL_ABIS.iter().copied().filter(|(abi, _)| wanted.iter().any(|a| a.trim() == *abi)).collect())
}

fn android(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    let tools = android_tools()?;
    let abis = android_abis(project, options)?;
    // O nome da biblioteca (`[lib] name`, ou o pacote com `_` no lugar do `-`): o cargo grava
    // `librtsplayer_app.so` para o pacote `rtsplayer-app`.
    let package = project.lib_name();
    let work = out.join("build");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    // 1. A biblioteca nativa de cada arquitetura.
    let mut libs = Vec::new();
    for (abi, triple) in &abis {
        control.check()?;
        sink(Event::Step(format!("Compilando para Android {abi}…")));
        let mut args = vec!["ndk", "-t", abi, "-P", "26", "rustc", "--lib", "--crate-type", "cdylib"];
        if !options.debug {
            args.push("--release");
        }
        let features = options.features.join(",");
        if !features.is_empty() {
            args.extend(["--features", features.as_str()]);
        }
        let crate_dir = options.crate_dir.clone().unwrap_or_else(|| project.code_dir());
        let mut envs: Vec<(&str, PathBuf)> = vec![("ANDROID_NDK_HOME", tools.ndk.clone())];
        // A de 32 bits fica fora da verificação de ambiente (não é padrão): o alvo do Rust e o
        // Skia dela (o projeto do Skia não publica pronto; o pacote skia-android-armv7) vêm aqui.
        let armv7 = *abi == "armeabi-v7a";
        if armv7 {
            envs.push(("SKIA_BINARIES_URL", PathBuf::from(armv7_prerequisites(control, sink)?)));
        }
        let env_refs: Vec<(&str, &Path)> = envs.iter().map(|(k, v)| (*k, v.as_path())).collect();
        let built = cargo("cargo", &args, &crate_dir, &env_refs, control, sink).map_err(|e| {
            if armv7 {
                format!(
                    "{e}\nO Skia de 32 bits do pacote {} é o das features {} do aylis-platform-winit; com outras, refaça com `aylis-tool skia-android`",
                    crate::skia_android::PACKAGE,
                    crate::skia_android::FEATURES_KEY
                )
            } else {
                e
            }
        })?;
        let so = built
            .artifacts
            .iter()
            .flat_map(|a| a.filenames.iter())
            .find(|f| f.extension().is_some_and(|e| e == "so") && f.to_string_lossy().contains(triple))
            .cloned()
            .unwrap_or_else(|| crate::shared_target_dir().join(triple).join(profile(options)).join(format!("lib{package}.so")));
        if !so.is_file() {
            return Err(format!("a biblioteca {} não foi gerada", so.display()));
        }
        let dest = work.join("lib").join(abi).join(format!("lib{package}.so"));
        std::fs::create_dir_all(dest.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        std::fs::copy(&so, &dest).map_err(|e| e.to_string())?;
        libs.push(dest);
    }

    // 2. Manifesto e recursos (o ícone).
    sink(Event::Step("Montando o APK…".into()));
    let manifest = work.join("AndroidManifest.xml");
    let has_icon = android_icon(project, &work)?;
    let has_res = android_window_theme(project, &work)? || has_icon;
    let abi_names: Vec<&str> = abis.iter().map(|(a, _)| *a).collect();
    let libraries = android_libraries(project, &tools, &work, &abi_names, control, sink)?;
    let mut manifest_text = android_manifest(project, &package, has_icon)?;
    if let Some(l) = &libraries {
        manifest_text = merge_manifest(&manifest_text, &l.manifest(&manifest_text, &project.identifier())?, "as bibliotecas do Android")?;
    }
    std::fs::write(&manifest, manifest_text).map_err(|e| e.to_string())?;
    let bt = |name: &str| tools.build_tools.join(name);
    let mut link = Command::new(bt(&exe("aapt2")));
    let unsigned = work.join("unsigned.apk");
    link.arg("link").arg("-o").arg(&unsigned).arg("--manifest").arg(&manifest).arg("-I").arg(&tools.platform_jar);
    // Desenvolvimento (`--debug` ou o `dev` do Executar): depurável, para o `run-as` do
    // `aylis-tool debug-android`.
    if options.debug || options.features.iter().any(|f| f == "dev") {
        link.arg("--debug-mode");
    }
    if let Some(l) = &libraries {
        l.link(&mut link);
        link.arg("--output-text-symbols").arg(work.join("R.txt"));
    }
    if has_res {
        let compiled = work.join("res.zip");
        run_tool(Command::new(bt(&exe("aapt2"))).arg("compile").arg("--dir").arg(work.join("res")).arg("-o").arg(&compiled), control, sink, LineKind::Tool)?;
        link.arg("-R").arg(&compiled).arg("--auto-add-overlay");
    }
    run_tool(&mut link, control, sink, LineKind::Tool)?;
    // A `AylisActivity` (teclado completo) e o código Java do app viram os classes*.dex.
    let code = android_app_code(project, &work, &abi_names, sink)?;
    android_activity_dex(&tools, &work, &code, libraries.as_ref(), control, sink)?;
    // As bibliotecas e o código Java entram no APK com o `jar` do JDK (sem o manifesto do
    // Java).
    let mut update = Command::new(tools.java.join(exe("jar")));
    update.arg("--update").arg("--file").arg(&unsigned).arg("--no-manifest").arg("-C").arg(&work).arg("lib");
    // O `-C` do `jar` vale só para o arquivo seguinte.
    for name in dex_files(&work.join("dex")) {
        update.arg("-C").arg(work.join("dex")).arg(name);
    }
    if work.join("root").is_dir() {
        update.arg("-C").arg(work.join("root")).arg(".");
    }
    run_tool(&mut update, control, sink, LineKind::Tool)?;
    add_assets(&unsigned, &work.join("assets"))?;

    // A chave: a do desenvolvedor, ou a de depuração.
    let (keystore, alias, store_pass, key_pass) = match &options.signing {
        Some(s) => {
            if !s.keystore.is_file() {
                return Err(format!("chave de assinatura não encontrada: {}", s.keystore.display()));
            }
            (s.keystore.clone(), s.alias.clone(), s.store_password.clone(), s.key_password.clone())
        }
        None => (debug_keystore(&tools, control, sink)?, "androiddebugkey".into(), "android".into(), "android".into()),
    };
    if options.android_bundle {
        return android_bundle(project, &tools, &work, out, has_res, libraries.as_ref(), &manifest, (&keystore, &alias, &store_pass, &key_pass), options.signing.is_some(), control, sink);
    }

    // 3. Alinhar e assinar.
    let aligned = work.join("aligned.apk");
    run_tool(Command::new(bt(&exe("zipalign"))).args(["-p", "-f", "4"]).arg(&unsigned).arg(&aligned), control, sink, LineKind::Tool)?;
    let apk = out.join(format!("{}-{}.apk", file_name(project.app_name()), project.version()));
    let apksigner = bt(if cfg!(windows) { "apksigner.bat" } else { "apksigner" });
    // As senhas pelo ambiente do processo (não aparecem na linha de comando).
    run_tool(
        Command::new(apksigner)
            .args(["sign", "--ks"])
            .arg(&keystore)
            .args(["--ks-key-alias", &alias, "--ks-pass", "env:AYLIS_SIGN_STORE", "--key-pass", "env:AYLIS_SIGN_KEY", "--out"])
            .arg(&apk)
            .arg(&aligned)
            .env("AYLIS_SIGN_STORE", &store_pass)
            .env("AYLIS_SIGN_KEY", &key_pass)
            .env("JAVA_HOME", tools.java.parent().unwrap_or(&tools.java)),
        control,
        sink,
        LineKind::Tool,
    )?;
    if options.signing.is_none() {
        sink(Event::Line("Assinado com a chave de depuração: para a Play Store, configure a chave do desenvolvedor (Projeto → Opções).".into(), LineKind::Tool));
    }
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_file(out.join(format!("{}.idsig", apk.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())));
    let archs = abis.iter().map(|(a, _)| *a).collect::<Vec<_>>().join(", ");
    let key = if options.signing.is_some() { "assinado com a chave do desenvolvedor" } else { "assinado com a chave de depuração" };
    sink(Event::Line(format!("{} ({}, {archs}; {key})", apk.display(), size(&apk)), LineKind::Tool));
    Ok(Published { main: apk, dir: out.to_path_buf() })
}

/// As bibliotecas do Maven que as classes dos forms pedem ([`crate::android_libs`]), abertas e
/// prontas para o APK.
struct AndroidLibraries {
    needs: Vec<&'static crate::android_libs::Need>,
    /// Os modelos vêm do Google Play Services (`MlKitProvider.models`).
    play: bool,
    unpacked: Vec<crate::android_libs::Unpacked>,
    /// Os `classes*.dex` delas.
    dex: PathBuf,
}

impl AndroidLibraries {
    fn jars(&self) -> Vec<PathBuf> {
        self.unpacked.iter().flat_map(|u| u.jars.iter().cloned()).collect()
    }

    /// O que os manifestos delas acrescentam ao do app (`base`).
    fn manifest(&self, base: &str, app: &str) -> Result<String, String> {
        let list: Vec<(String, String)> =
            self.unpacked.iter().filter_map(|u| Some((u.package.clone(), std::fs::read_to_string(u.part("AndroidManifest.xml")?).ok()?))).collect();
        crate::android_libs::merge_manifests(&list, base, app)
    }

    /// Os recursos no `aapt2 link`.
    fn link(&self, link: &mut Command) {
        for zip in self.unpacked.iter().filter_map(|u| u.part("res.zip")) {
            link.arg("-R").arg(zip);
        }
        link.arg("--auto-add-overlay");
    }
}

/// Os assets das bibliotecas (`work/assets`) no APK. Não pelo `-A` do `aapt2`, que no Windows grava
/// as subpastas com barra invertida (o app não acha o modelo). O modelo (`.tflite`, `.tflite.jpg`) vai sem compactar: o
/// ML Kit o lê direto do APK.
fn add_assets(apk: &Path, assets: &Path) -> Result<(), String> {
    let fail = |e: String| format!("{}: {e}", apk.display());
    let mut files = Vec::new();
    files_in(assets, &mut files);
    if files.is_empty() {
        return Ok(());
    }
    let file = std::fs::OpenOptions::new().read(true).write(true).open(apk).map_err(|e| fail(e.to_string()))?;
    let mut zip = zip::ZipWriter::new_append(file).map_err(|e| fail(e.to_string()))?;
    for path in files {
        let name = path.strip_prefix(assets).expect("está dentro").to_string_lossy().replace('\\', "/");
        let stored = [".tflite", ".tfl", ".lite", ".jpg", ".png", ".ogg", ".wav", ".mp3"].iter().any(|x| name.ends_with(x));
        let method = if stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        zip.start_file(format!("assets/{name}"), zip::write::SimpleFileOptions::default().compression_method(method)).map_err(|e| fail(e.to_string()))?;
        let mut from = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        std::io::copy(&mut from, &mut zip).map_err(|e| fail(e.to_string()))?;
    }
    zip.finish().map(|_| ()).map_err(|e| fail(e.to_string()))
}

/// Todos os arquivos de `dir` e das subpastas, em ordem.
fn files_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    list.sort();
    for p in list {
        if p.is_dir() { files_in(&p, out) } else { out.push(p) }
    }
}

/// Baixa e abre as bibliotecas que os forms pedem; `None` se nenhuma. O que se faz uma vez por
/// biblioteca (abrir, compilar os recursos, converter as classes) fica na pasta de compilação.
fn android_libraries(project: &Project, tools: &AndroidTools, work: &Path, abis: &[&str], control: &Control, sink: Sink) -> Result<Option<AndroidLibraries>, String> {
    use crate::android_libs::{Lock, in_parallel, java_resources, needs, unpack};
    let forms = project.dir().join("forms");
    let needs = needs(&aylis_build::used_classes(&forms));
    if needs.is_empty() {
        return Ok(None);
    }
    let play = component_enums(&forms, "MlKitProvider", "models").iter().any(|m| m == "play_services");
    let scripts = component_enums(&forms, "MlKitOcr", "script");
    let roots: Vec<&str> = needs.iter().flat_map(|n| n.roots(play)).copied().filter(|r| crate::android_libs::script_used(r, &scripts)).collect();
    let libraries = Lock::embedded().closure(&roots)?;
    let files = Lock::obtain(&libraries, control, &mut |text| sink(Event::Step(text)))?;
    sink(Event::Step("Preparando as bibliotecas do Android…".into()));
    let root = crate::shared_target_dir().join("android-libs");
    std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let pairs: Vec<_> = libraries.iter().zip(&files).collect();
    let aapt2 = tools.build_tools.join(exe("aapt2"));
    let unpacked = in_parallel(&pairs, 6, |(library, file)| {
        control.check()?;
        let u = unpack(library, file, &root)?;
        if u.part("res").is_some_and(|r| std::fs::read_dir(r).is_ok_and(|mut d| d.next().is_some())) && u.part("res.zip").is_none() {
            let part = u.dir.join(format!("res.part-{}.zip", std::process::id()));
            let out = crate::process::quiet(&mut Command::new(&aapt2)).arg("compile").arg("--dir").arg(u.dir.join("res")).arg("-o").arg(&part).output().map_err(|e| format!("aapt2: {e}"))?;
            if !out.status.success() {
                return Err(format!("{}: {}", library.id, String::from_utf8_lossy(&out.stderr)));
            }
            std::fs::rename(&part, u.dir.join("res.zip")).map_err(|e| e.to_string())?;
        }
        Ok(u)
    })?;
    // As bibliotecas nativas (só das arquiteturas do APK), os assets (os modelos) e os serviços.
    for u in &unpacked {
        for abi in abis {
            if let Some(dir) = u.part(&format!("jni/{abi}")) {
                copy_dir(&dir, &work.join("lib").join(abi))?;
            }
        }
        if let Some(assets) = u.part("assets") {
            copy_dir(&assets, &work.join("assets"))?;
        }
    }
    let jars: Vec<PathBuf> = unpacked.iter().flat_map(|u| u.jars.iter().cloned()).collect();
    for (name, content) in java_resources(&jars)? {
        let dest = work.join("root").join(name);
        std::fs::create_dir_all(dest.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        std::fs::write(&dest, content).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    let dex = libraries_dex(tools, &libraries, &jars, &root, control, sink)?;
    Ok(Some(AndroidLibraries { needs, play, unpacked, dex }))
}

/// Os `classes*.dex` das bibliotecas, uma vez por conjunto (são minutos de trabalho do `d8` que
/// não mudam entre duas compilações do app).
fn libraries_dex(tools: &AndroidTools, libraries: &[&crate::android_libs::Library], jars: &[PathBuf], root: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    libraries.iter().for_each(|l| hasher.update(l.sha256.as_bytes()));
    hasher.update(tools.build_tools.to_string_lossy().as_bytes());
    let dir = root.join(format!("dex-{}", &crate::toolpacks::hex(&hasher.finalize())[..16]));
    if dir.is_dir() {
        return Ok(dir);
    }
    let part = root.join(format!("dex.part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    // Pelo `java` direto: a lista de `.jar` passa do limite de linha do `d8.bat`.
    // O que ele diz só aparece se falhar: são centenas de avisos sobre o Kotlin das bibliotecas.
    let mut lines = Vec::new();
    let done = run_tool(
        Command::new(tools.java.join(exe("java")))
            .arg("-cp")
            .arg(tools.build_tools.join("lib").join("d8.jar"))
            .args(["com.android.tools.r8.D8", "--release", "--min-api", "26", "--lib"])
            .arg(&tools.platform_jar)
            .arg("--output")
            .arg(&part)
            .args(jars),
        control,
        &mut |e| lines.push(e),
        LineKind::Tool,
    );
    if done.is_err() {
        lines.into_iter().for_each(&mut *sink);
    }
    done?;
    if std::fs::rename(&part, &dir).is_err() && !dir.is_dir() {
        return Err(format!("{}: não foi possível gravar", dir.display()));
    }
    Ok(dir)
}

/// Os valores de texto de `prop` nos componentes `class` dos forms.
fn component_enums(forms: &Path, class: &str, prop: &str) -> Vec<String> {
    fn walk(value: &serde_json::Value, class: &str, prop: &str, out: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("class").and_then(|c| c.as_str()) == Some(class) {
                    out.extend(map.get(prop).and_then(|v| v.as_str()).map(str::to_string));
                }
                map.values().for_each(|v| walk(v, class, prop, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, class, prop, out)),
            _ => {}
        }
    }
    let (mut files, mut out) = (Vec::new(), Vec::new());
    files_with_ext(forms, "json", &mut files);
    for file in files {
        if let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()) {
            walk(&v, class, prop, &mut out);
        }
    }
    out
}

/// O código Java do aylis no Android: a `dev.aylis.AylisActivity`, a NativeActivity com o
/// teclado virtual completo (sugestões, correção, emoji). Compilada com o `javac` do JDK e
/// convertida com o `d8` das build tools em `work/dex/classes*.dex`, junto com o código Java
/// do app ([`AndroidAppCode`]).
const AYLIS_ACTIVITY: &str = include_str!("../android/AylisActivity.java");

/// A pasta do projeto com os `.java` do app (nas pastas dos pacotes: `com/empresa/X.java`).
pub const ANDROID_JAVA_DIR: &str = "android/java";
/// A pasta do projeto com as bibliotecas Java do app: `.jar`, `.aar` (o `classes.jar`, os
/// `.jar` de `libs/` e as bibliotecas nativas `jni/<abi>/*.so`) e `<abi>/*.so` soltas.
pub const ANDROID_LIBS_DIR: &str = "android/libs";
/// As bibliotecas que o aparelho já tem (o EMDK dos coletores, a API de um fabricante): `.jar` e
/// `.aar` só para compilar os `.java`. Não vão no APK, onde uma cópia esconderia as do aparelho.
pub const ANDROID_COMPILE_LIBS_DIR: &str = "android/libs-compile";

/// O código Java que fala com o ML Kit (`android/ml/`): o nome, a fonte e os outros de que ela
/// precisa. O `Call` vai sempre.
const ML_JAVA: &[(&str, &str, &[&str])] = &[
    ("Call", include_str!("../android/ml/Call.java"), &[]),
    ("Clients", include_str!("../android/ml/Clients.java"), &[]),
    ("Modules", include_str!("../android/ml/Modules.java"), &[]),
    ("Remote", include_str!("../android/ml/Remote.java"), &[]),
    ("Codes", include_str!("../android/ml/Codes.java"), &[]),
    ("Barcodes", include_str!("../android/ml/Barcodes.java"), &["Clients", "Modules", "Codes"]),
    ("Faces", include_str!("../android/ml/Faces.java"), &["Clients", "Modules"]),
    ("FaceMesh", include_str!("../android/ml/FaceMesh.java"), &["Clients"]),
    ("Text", include_str!("../android/ml/Text.java"), &["Clients", "Modules"]),
    ("Labels", include_str!("../android/ml/Labels.java"), &["Clients", "Modules"]),
    ("Objects", include_str!("../android/ml/Objects.java"), &["Clients"]),
    ("Poses", include_str!("../android/ml/Poses.java"), &["Clients"]),
    ("Selfie", include_str!("../android/ml/Selfie.java"), &["Clients"]),
    ("Subjects", include_str!("../android/ml/Subjects.java"), &["Clients", "Modules"]),
    ("Ink", include_str!("../android/ml/Ink.java"), &["Remote"]),
    ("Language", include_str!("../android/ml/Language.java"), &["Modules"]),
    ("Translate", include_str!("../android/ml/Translate.java"), &["Remote", "Language", "Modules"]),
    ("Replies", include_str!("../android/ml/Replies.java"), &["Modules"]),
    ("Entities", include_str!("../android/ml/Entities.java"), &["Remote"]),
    ("DocScanner", include_str!("../android/ml/DocScanner.java"), &["Modules"]),
    ("CodeScan", include_str!("../android/ml/CodeScan.java"), &["Modules", "Codes"]),
    ("GenAi", include_str!("../android/ml/GenAi.java"), &[]),
    ("Flows", include_str!("../android/ml/Flows.java"), &[]),
    ("Mic", include_str!("../android/ml/Mic.java"), &[]),
    ("Voice", include_str!("../android/ml/Voice.java"), &[]),
    ("Prompt", include_str!("../android/ml/Prompt.java"), &["GenAi"]),
    ("Agent", include_str!("../android/ml/Agent.java"), &["GenAi", "Prompt"]),
    ("Decide", include_str!("../android/ml/Decide.java"), &["GenAi"]),
    ("Describe", include_str!("../android/ml/Describe.java"), &["GenAi"]),
    ("Summarize", include_str!("../android/ml/Summarize.java"), &["GenAi"]),
    ("Proofread", include_str!("../android/ml/Proofread.java"), &["GenAi"]),
    ("Rewrite", include_str!("../android/ml/Rewrite.java"), &["GenAi"]),
    ("SpeechToText", include_str!("../android/ml/SpeechToText.java"), &["GenAi", "Flows", "Mic"]),
    ("SpeechTranslate", include_str!("../android/ml/SpeechTranslate.java"), &["GenAi", "Flows", "Mic", "Voice"]),
    ("TextToSpeech", include_str!("../android/ml/TextToSpeech.java"), &["GenAi", "Flows"]),
    ("Embed", include_str!("../android/ml/Embed.java"), &["GenAi", "Flows"]),
];

/// As fontes Java dos itens do ML Kit usados: (caminho, texto). `play`: os modelos vêm do Google
/// Play Services, e o Java espera o módulo ser baixado.
fn ml_sources(needs: &[&crate::android_libs::Need], play: bool) -> Result<Vec<(String, String)>, String> {
    let config = format!("package dev.aylis.ml;\n\nfinal class Config {{\n    static final boolean PLAY = {play};\n}}\n");
    let mut sources = std::collections::BTreeMap::from([("dev/aylis/ml/Config.java".to_string(), config)]);
    for name in std::iter::once("Call").chain(needs.iter().map(|n| n.java)) {
        let find = |name: &str| ML_JAVA.iter().find(|(n, _, _)| *n == name).ok_or_else(|| format!("o {name}.java do ML Kit não está no aylis-tool"));
        for name in std::iter::once(&name).chain(find(name)?.2) {
            sources.insert(format!("dev/aylis/ml/{name}.java"), find(name)?.1.to_string());
        }
    }
    Ok(sources.into_iter().collect())
}

/// O código Java do app que vai no APK junto com a `AylisActivity`: as fontes e as bibliotecas
/// (os `.jar`, já tirados dos `.aar`).
#[derive(Debug, Default)]
struct AndroidAppCode {
    sources: Vec<PathBuf>,
    jars: Vec<PathBuf>,
    /// Os de [`ANDROID_COMPILE_LIBS_DIR`]: só no classpath.
    compile_only: Vec<PathBuf>,
}

/// Os arquivos com a extensão `ext` de `dir` e das subpastas, em ordem.
fn files_with_ext(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut list: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    list.sort();
    for p in list {
        if p.is_dir() {
            files_with_ext(&p, ext, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
            out.push(p);
        }
    }
}

/// Junta o código Java do app (`android/java` e `android/libs`): os `.jar` de cada `.aar` saem
/// em `work/aar/<nome>/`, e as bibliotecas nativas (as do `.aar` e as de `android/libs/<abi>/`)
/// vão para `work/lib/<abi>/`, só das arquiteturas do APK. Os recursos (`res/`) e o manifesto
/// de um `.aar` ficam de fora. Compilar código do projeto só em projeto confiado, como o resto
/// da compilação.
fn android_app_code(project: &Project, work: &Path, abis: &[&str], sink: Sink) -> Result<AndroidAppCode, String> {
    let mut code = collect_app_code(&project.file(ANDROID_JAVA_DIR), &project.file(ANDROID_LIBS_DIR), || crate::trust::is_trusted(&project.dir()), work, abis, sink)?;
    // Sem fontes não há o que compilar com elas (e a confiança já foi conferida nas fontes).
    if !code.sources.is_empty() {
        code.compile_only = compile_only_jars(&project.file(ANDROID_COMPILE_LIBS_DIR), work)?;
    }
    Ok(code)
}

/// Os `.jar` de `dir`, com os de dentro dos `.aar` (em `work/aar-compile/`).
fn compile_only_jars(dir: &Path, work: &Path) -> Result<Vec<PathBuf>, String> {
    let (mut jars, mut aars) = (Vec::new(), Vec::new());
    files_with_ext(dir, "jar", &mut jars);
    files_with_ext(dir, "aar", &mut aars);
    for (i, aar) in aars.iter().enumerate() {
        let file = std::fs::File::open(aar).map_err(|e| format!("{}: {e}", aar.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", aar.display()))?;
        let out = work.join("aar-compile").join(i.to_string());
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|e| format!("{}: {e}", aar.display()))?;
            let Some(name) = entry.enclosed_name().map(|n| n.to_string_lossy().replace('\\', "/")) else { continue };
            if name == "classes.jar" || (name.starts_with("libs/") && name.ends_with(".jar")) {
                let dest = out.join(name.replace('/', "_"));
                let mut to = std::fs::File::create(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
                std::io::copy(&mut entry, &mut to).map_err(|e| format!("{}: {name}: {e}", aar.display()))?;
                jars.push(dest);
            }
        }
    }
    Ok(jars)
}

/// O [`android_app_code`] com as pastas e a confiança à parte (os testes).
fn collect_app_code(java: &Path, libs: &Path, trusted: impl FnOnce() -> bool, work: &Path, abis: &[&str], sink: Sink) -> Result<AndroidAppCode, String> {
    let mut code = AndroidAppCode::default();
    files_with_ext(java, "java", &mut code.sources);
    let libs = libs.to_path_buf();
    let mut jars = Vec::new();
    files_with_ext(&libs, "jar", &mut jars);
    let mut aars = Vec::new();
    files_with_ext(&libs, "aar", &mut aars);
    let mut natives: Vec<(String, PathBuf)> = Vec::new();
    for abi in abis {
        let mut list = Vec::new();
        files_with_ext(&libs.join(abi), "so", &mut list);
        natives.extend(list.into_iter().map(|so| (abi.to_string(), so)));
    }
    if code.sources.is_empty() && jars.is_empty() && aars.is_empty() && natives.is_empty() {
        return Ok(code);
    }
    if !trusted() {
        return Err(format!(
            "o projeto tem código Java ou bibliotecas para o Android ({ANDROID_JAVA_DIR}, {ANDROID_LIBS_DIR}), e só compila o código de projeto confiado (Projeto → Opções do projeto → Confiar neste projeto)"
        ));
    }
    // As `.so` soltas não ficam nos `.jar` (as de `<abi>/` já saíram da lista).
    code.jars = jars.into_iter().filter(|j| !abis.iter().any(|abi| j.starts_with(libs.join(abi)))).collect();
    let copy_native = |abi: &str, name: &str, bytes: &[u8]| -> Result<(), String> {
        let dest = work.join("lib").join(abi).join(name);
        std::fs::create_dir_all(dest.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        std::fs::write(&dest, bytes).map_err(|e| format!("{}: {e}", dest.display()))
    };
    for (abi, so) in &natives {
        let name = so.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        copy_native(abi, &name, &std::fs::read(so).map_err(|e| format!("{}: {e}", so.display()))?)?;
    }
    for (i, aar) in aars.iter().enumerate() {
        let file = std::fs::File::open(aar).map_err(|e| format!("{}: {e}", aar.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", aar.display()))?;
        let stem = aar.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let dir = work.join("aar").join(format!("{i}"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut has_res = false;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|e| format!("{}: {e}", aar.display()))?;
            // Só os nomes simples (sem `..` nem caminho absoluto): o `.aar` vem de fora.
            let Some(name) = entry.enclosed_name().map(|n| n.to_string_lossy().replace('\\', "/")) else { continue };
            let mut read = || -> Result<Vec<u8>, String> {
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut entry, &mut bytes).map_err(|e| format!("{}: {name}: {e}", aar.display()))?;
                Ok(bytes)
            };
            if name == "classes.jar" || (name.starts_with("libs/") && name.ends_with(".jar")) {
                let dest = dir.join(name.replace('/', "_"));
                std::fs::write(&dest, read()?).map_err(|e| format!("{}: {e}", dest.display()))?;
                code.jars.push(dest);
            } else if let Some(rest) = name.strip_prefix("jni/") {
                if let Some((abi, so)) = rest.split_once('/')
                    && abis.contains(&abi)
                    && so.ends_with(".so")
                    && !so.contains('/')
                {
                    copy_native(abi, so, &read()?)?;
                }
            } else if name.starts_with("res/") && !name.ends_with('/') {
                has_res = true;
            }
        }
        if has_res {
            sink(Event::Line(format!("{stem}.aar: os recursos (res/) da biblioteca não entram no APK; só as classes e as bibliotecas nativas"), LineKind::Tool));
        }
    }
    Ok(code)
}

fn android_activity_dex(tools: &AndroidTools, work: &Path, code: &AndroidAppCode, libraries: Option<&AndroidLibraries>, control: &Control, sink: Sink) -> Result<(), String> {
    let src = work.join("java/dev/aylis/AylisActivity.java");
    let classes = work.join("classes");
    let dex = work.join("dex");
    for dir in [src.parent().expect("tem pai"), &classes, &dex] {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&src, AYLIS_ACTIVITY).map_err(|e| e.to_string())?;
    // As fontes num arquivo de argumentos (`@arquivo`): muitas passariam do limite da linha de
    // comando. Barras normais e entre aspas (a barra invertida é escape ali).
    let quoted = |p: &Path| format!("\"{}\"", p.to_string_lossy().replace('\\', "/"));
    let mut list: Vec<String> = vec![quoted(&src)];
    list.extend(code.sources.iter().map(|s| quoted(s)));
    // As classes `R` das bibliotecas, com os números do app, e o que fala com o ML Kit.
    if let Some(l) = libraries {
        let symbols = std::fs::read_to_string(work.join("R.txt")).map_err(|e| format!("R.txt: {e}"))?;
        let mut sources = crate::android_libs::r_sources(&l.unpacked, &symbols);
        sources.extend(ml_sources(&l.needs, l.play)?);
        for (path, source) in sources {
            let file = work.join("java").join(path);
            std::fs::create_dir_all(file.parent().expect("tem pai")).map_err(|e| e.to_string())?;
            std::fs::write(&file, source).map_err(|e| format!("{}: {e}", file.display()))?;
            list.push(quoted(&file));
        }
    }
    let library_jars = libraries.map(AndroidLibraries::jars).unwrap_or_default();
    let argfile = work.join("javac-sources.txt");
    std::fs::write(&argfile, list.join("\n") + "\n").map_err(|e| e.to_string())?;
    let mut javac = Command::new(tools.java.join(exe("javac")));
    // `-proc:none`: um `.jar` de fora não roda processador de anotações na compilação.
    javac.args(["-source", "8", "-target", "8", "-nowarn", "-proc:none", "-encoding", "UTF-8", "-bootclasspath"]).arg(&tools.platform_jar);
    let classpath: Vec<&PathBuf> = code.jars.iter().chain(&library_jars).chain(&code.compile_only).collect();
    if !classpath.is_empty() {
        let separator = if cfg!(windows) { ";" } else { ":" };
        javac.arg("-classpath").arg(classpath.iter().map(|j| j.to_string_lossy().to_string()).collect::<Vec<_>>().join(separator));
    }
    run_tool(javac.arg("-d").arg(&classes).arg(format!("@{}", argfile.display())), control, sink, LineKind::Tool)?;
    // As classes vão num .jar: uma por argumento passava do limite de linha do `cmd` que roda o
    // `d8.bat` (8191 caracteres) com dezenas de classes internas e uma pasta comprida.
    let jar = work.join("classes.jar");
    let _ = std::fs::remove_file(&jar);
    run_tool(
        Command::new(tools.java.join(exe("jar"))).arg("--create").arg("--no-manifest").arg("--file").arg(&jar).arg("-C").arg(&classes).arg("."),
        control,
        sink,
        LineKind::Tool,
    )?;
    // As bibliotecas do app entram com nomes curtos (`work/j/0.jar`...): o `d8.bat` passa pelo
    // `cmd`, com o limite de linha de 8191 caracteres.
    let mut inputs = vec![jar];
    if !code.jars.is_empty() {
        let short = work.join("j");
        std::fs::create_dir_all(&short).map_err(|e| e.to_string())?;
        for (i, j) in code.jars.iter().enumerate() {
            let dest = short.join(format!("{i}.jar"));
            std::fs::copy(j, &dest).map_err(|e| format!("{}: {e}", j.display()))?;
            inputs.push(dest);
        }
    }
    let d8 = tools.build_tools.join(if cfg!(windows) { "d8.bat" } else { "d8" });
    // Com muitas classes (as bibliotecas do app), o `d8` divide em `classes2.dex`...: o
    // Android 5+ carrega todos.
    run_tool(
        Command::new(d8)
            .args(["--min-api", "26", "--lib"])
            .arg(&tools.platform_jar)
            .arg("--output")
            .arg(&dex)
            .args(&inputs)
            .env("JAVA_HOME", tools.java.parent().unwrap_or(&tools.java)),
        control,
        sink,
        LineKind::Tool,
    )?;
    // Os das bibliotecas, na sequência dos números.
    if let Some(l) = libraries {
        let own = dex_files(&dex).len();
        for (i, name) in dex_files(&l.dex).iter().enumerate() {
            let dest = dex.join(format!("classes{}.dex", own + i + 1));
            std::fs::copy(l.dex.join(name), &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        }
    }
    Ok(())
}

/// Os `classes*.dex` que o `d8` gravou em `dex` (o `classes.dex` primeiro), pelo nome.
fn dex_files(dex: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dex)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("classes") && n.ends_with(".dex"))
        .collect();
    // classes.dex, classes2.dex, ..., classes10.dex
    names.sort_by_key(|n| n.trim_start_matches("classes").trim_end_matches(".dex").parse::<u32>().unwrap_or(0));
    names
}

/// O que os componentes `Permissions` e `Biometrics` dos forms pedem ao sistema.
#[derive(Default)]
struct DeviceNeeds {
    permissions: Vec<aylis_core::platform::Permission>,
    /// O texto que explica cada uma (`reasons`): o iOS exige.
    reasons: Vec<(aylis_core::platform::Permission, String)>,
    /// Usa biometria, com o texto (`reason` do `Biometrics`).
    biometrics: Option<String>,
    /// Um `AudioMixer` abre entradas do sistema (`device:`): pede o microfone.
    mixer_inputs: bool,
}

/// O que os `BackgroundService` dos forms (e subpastas) pedem ao manifesto: os tipos de todos
/// (`kind`, o texto com `|` ou a lista; o serviço só sobe em execução com tipos declarados
/// aqui), o `keep_alive` de algum e o motivo do `specialUse` (`special_use_reason`).
#[derive(Debug, Default, PartialEq)]
struct BackgroundNeeds {
    kinds: Vec<String>,
    keep_alive: bool,
    special_use_reason: String,
}

fn background_service(forms: &Path) -> Option<BackgroundNeeds> {
    fn walk(value: &serde_json::Value, out: &mut Option<BackgroundNeeds>) {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("class").and_then(|c| c.as_str()) == Some("BackgroundService") {
                    let needs = out.get_or_insert_with(BackgroundNeeds::default);
                    let kinds: Vec<String> = match map.get("kind") {
                        Some(serde_json::Value::String(t)) => t.split(['|', ',']).map(str::trim).filter(|k| !k.is_empty()).map(str::to_string).collect(),
                        Some(serde_json::Value::Array(items)) => items.iter().filter_map(|i| i.as_str()).map(str::trim).filter(|k| !k.is_empty()).map(str::to_string).collect(),
                        _ => Vec::new(),
                    };
                    // Sem tipo, o padrão do componente (o `dataSync`).
                    let kinds = if kinds.is_empty() { vec!["dataSync".to_string()] } else { kinds };
                    for kind in kinds {
                        if !needs.kinds.contains(&kind) {
                            needs.kinds.push(kind);
                        }
                    }
                    needs.keep_alive |= map.get("keep_alive").and_then(|k| k.as_bool()).unwrap_or(false);
                    let reason = map.get("special_use_reason").and_then(|r| r.as_str()).unwrap_or("").trim();
                    if needs.special_use_reason.is_empty() && !reason.is_empty() {
                        needs.special_use_reason = reason.to_string();
                    }
                }
                map.values().for_each(|v| walk(v, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    let mut list = Vec::new();
    files(forms, &mut list);
    list.sort();
    let mut out = None;
    for f in list {
        if let Ok(Ok(value)) = std::fs::read_to_string(&f).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
            walk(&value, &mut out);
        }
    }
    out
}

/// Algum form usa o som dos outros apps do Android (`loopback:Android`).
fn uses_android_loopback(forms: &Path) -> bool {
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("loopback:Android")))
}

/// Algum componente da classe `class` nos forms tem `prop` ligada.
/// Algum componente `class` com a propriedade booleana `prop` ligada, contando o que não a
/// grava (ligada por padrão): só um `false` explícito a desliga.
fn component_flag_unless_false(forms: &Path, class: &str, prop: &str) -> bool {
    fn walk(value: &serde_json::Value, class: &str, prop: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                (map.get("class").and_then(|c| c.as_str()) == Some(class) && map.get(prop).and_then(|v| v.as_bool()) != Some(false))
                    || map.values().any(|v| walk(v, class, prop))
            }
            serde_json::Value::Array(items) => items.iter().any(|v| walk(v, class, prop)),
            _ => false,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|v| walk(&v, class, prop))
    })
}

fn component_flag(forms: &Path, class: &str, prop: &str) -> bool {
    fn walk(value: &serde_json::Value, class: &str, prop: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                (map.get("class").and_then(|c| c.as_str()) == Some(class) && map.get(prop).and_then(|v| v.as_bool()) == Some(true))
                    || map.values().any(|v| walk(v, class, prop))
            }
            serde_json::Value::Array(items) => items.iter().any(|v| walk(v, class, prop)),
            _ => false,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|v| walk(&v, class, prop))
    })
}

/// Os tipos do serviço em primeiro plano que o `BackgroundService` aceita (os nomes do
/// Android, os mesmos do `ServiceTypes`) e a permissão do Android 14+ de cada um.
const FOREGROUND_TYPES: [(&str, &str); 12] = [
    ("dataSync", "android.permission.FOREGROUND_SERVICE_DATA_SYNC"),
    ("specialUse", "android.permission.FOREGROUND_SERVICE_SPECIAL_USE"),
    ("location", "android.permission.FOREGROUND_SERVICE_LOCATION"),
    ("mediaPlayback", "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK"),
    ("connectedDevice", "android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE"),
    ("phoneCall", "android.permission.FOREGROUND_SERVICE_PHONE_CALL"),
    ("microphone", "android.permission.FOREGROUND_SERVICE_MICROPHONE"),
    ("camera", "android.permission.FOREGROUND_SERVICE_CAMERA"),
    ("health", "android.permission.FOREGROUND_SERVICE_HEALTH"),
    ("remoteMessaging", "android.permission.FOREGROUND_SERVICE_REMOTE_MESSAGING"),
    ("mediaProcessing", "android.permission.FOREGROUND_SERVICE_MEDIA_PROCESSING"),
    // O `shortService` não tem permissão própria (só a `FOREGROUND_SERVICE`).
    ("shortService", ""),
];

/// A permissão do Android 14+ para o tipo do serviço em primeiro plano (`None`: o tipo não
/// existe; vazio: o tipo não pede uma).
fn foreground_permission(kind: &str) -> Option<&'static str> {
    FOREGROUND_TYPES.iter().find(|(name, _)| *name == kind).map(|(_, permission)| *permission)
}

/// Algum form trata o evento `event` (a chave dele, com um handler, em qualquer componente).
fn forms_use_event(forms: &Path, event: &str) -> bool {
    fn walk(value: &serde_json::Value, event: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => map.get(event).and_then(|v| v.as_str()).is_some_and(|h| !h.is_empty()) || map.values().any(|v| walk(v, event)),
            serde_json::Value::Array(items) => items.iter().any(|v| walk(v, event)),
            _ => false,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|v| walk(&v, event))
    })
}

/// Lê dos forms (e subpastas) os `Permissions` (`permissions`, `reasons`) e os `Biometrics`.
fn device_needs(forms: &Path) -> DeviceNeeds {
    use aylis_core::platform::Permission;
    fn walk(value: &serde_json::Value, needs: &mut DeviceNeeds) {
        match value {
            serde_json::Value::Object(map) => {
                let class = map.get("class").and_then(|c| c.as_str()).unwrap_or("");
                let text = |key: &str| map.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
                if class == "Permissions" {
                    let names = match map.get("permissions") {
                        Some(serde_json::Value::Array(items)) => items.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(";"),
                        _ => text("permissions"),
                    };
                    for p in Permission::parse_list(&names) {
                        if !needs.permissions.contains(&p) {
                            needs.permissions.push(p);
                        }
                    }
                    // `reasons`: a lista de `{"permission", "reason"}` (no form, a lista; o texto
                    // com o JSON também vale).
                    let reasons = match map.get("reasons") {
                        Some(serde_json::Value::String(t)) => serde_json::from_str::<serde_json::Value>(t).unwrap_or_default(),
                        Some(v) => v.clone(),
                        None => serde_json::Value::Null,
                    };
                    for item in reasons.as_array().into_iter().flatten() {
                        let field = |k: &str| item.get(k).and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(p) = Permission::parse(field("permission")) {
                            needs.reasons.push((p, field("reason").trim().to_string()));
                        }
                    }
                }
                if class == "AudioMixer" && text("sources").contains("device:") {
                    needs.mixer_inputs = true;
                }
                // O componente Bluetooth: as permissões do Android e a chave do Info.plist.
                if class == "Bluetooth" && !needs.permissions.contains(&aylis_core::platform::Permission::Bluetooth) {
                    needs.permissions.push(aylis_core::platform::Permission::Bluetooth);
                }
                if class == "Biometrics" {
                    let reason = text("reason");
                    if needs.biometrics.as_ref().is_none_or(|r| r.is_empty()) {
                        needs.biometrics = Some(reason);
                    }
                }
                map.values().for_each(|v| walk(v, needs));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, needs)),
            _ => {}
        }
    }
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    let mut needs = DeviceNeeds::default();
    let mut list = Vec::new();
    files(forms, &mut list);
    for f in list {
        if let Ok(Ok(value)) = std::fs::read_to_string(&f).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
            walk(&value, &mut needs);
        }
    }
    needs
}

/// As permissões do Android de cada uma (as mesmas que o app pede em tempo de execução).
fn android_permission_names(p: aylis_core::platform::Permission) -> &'static [&'static str] {
    use aylis_core::platform::Permission::*;
    match p {
        Camera => &["android.permission.CAMERA"],
        Microphone => &["android.permission.RECORD_AUDIO"],
        Location => &["android.permission.ACCESS_FINE_LOCATION", "android.permission.ACCESS_COARSE_LOCATION"],
        Notifications => &["android.permission.POST_NOTIFICATIONS"],
        Photos => &["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO", "android.permission.READ_EXTERNAL_STORAGE\" android:maxSdkVersion=\"32"],
        Contacts => &["android.permission.READ_CONTACTS"],
        Calendar => &["android.permission.READ_CALENDAR", "android.permission.WRITE_CALENDAR"],
        Bluetooth => &["android.permission.BLUETOOTH_CONNECT", "android.permission.BLUETOOTH_SCAN"],
    }
}

/// As chaves do Info.plist que o iOS exige de cada uma (o texto aparece na pergunta).
fn ios_usage_keys(p: aylis_core::platform::Permission) -> &'static [&'static str] {
    use aylis_core::platform::Permission::*;
    match p {
        Camera => &["NSCameraUsageDescription"],
        Microphone => &["NSMicrophoneUsageDescription"],
        Location => &["NSLocationWhenInUseUsageDescription"],
        Notifications => &[],
        Photos => &["NSPhotoLibraryUsageDescription"],
        Contacts => &["NSContactsUsageDescription"],
        Calendar => &["NSCalendarsFullAccessUsageDescription", "NSCalendarsUsageDescription"],
        Bluetooth => &["NSBluetoothAlwaysUsageDescription"],
    }
}

/// As entradas do Info.plist das permissões e da biometria (sem texto, um genérico: sem a
/// chave o iOS fecha o app ao perguntar).
fn ios_usage_plist(needs: &DeviceNeeds, saves: bool) -> String {
    let mut out = String::new();
    // O SaveDialog grava na pasta Documentos do app: o app Arquivos passa a mostrá-la.
    if saves {
        out.push_str("  <key>UIFileSharingEnabled</key><true/>\n  <key>LSSupportsOpeningDocumentsInPlace</key><true/>\n");
    }
    let mut add = |key: &str, text: &str| {
        let text = if text.trim().is_empty() { "Usado pelos recursos do aplicativo." } else { text };
        out.push_str(&format!("  <key>{key}</key><string>{}</string>\n", xml_escape(text)));
    };
    for &p in &needs.permissions {
        let reason = needs.reasons.iter().find(|(q, _)| *q == p).map(|(_, r)| r.as_str()).unwrap_or("");
        for key in ios_usage_keys(p) {
            add(key, reason);
        }
    }
    if needs.mixer_inputs && !needs.permissions.contains(&aylis_core::platform::Permission::Microphone) {
        add("NSMicrophoneUsageDescription", "");
    }
    if let Some(reason) = &needs.biometrics {
        add("NSFaceIDUsageDescription", reason);
    }
    out
}

/// As permissões que os componentes usados nos forms pedem (só as necessárias: a loja
/// cobra justificativa de cada uma).

/// Os AppUserModelID que as notificações do app gravam no registro do Windows
/// (`HKCU\Software\Classes\AppUserModelId\<id>`, na primeira notificação): os
/// desinstaladores apagam. São o `app_id` de cada `Notification` (ou o derivado do `app_name`
/// dela) e o padrão, derivado do título do form principal (o que o app usa sem `app_id`).
/// O `aylis.aylis` (o de um app sem título, comum a todos) fica.
pub fn notification_app_ids(project: &Project) -> Vec<String> {
    /// O id derivado do nome, como o app em execução deriva.
    fn derived(name: &str) -> String {
        format!("aylis.{}", name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
    }
    fn walk(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                let text = |key: &str| map.get(key).and_then(|v| v.as_str()).unwrap_or_default().trim().to_string();
                if map.get("class").and_then(|c| c.as_str()).and_then(|c| c.split('.').next()) == Some("Notification") {
                    let (id, name) = (text("app_id"), text("app_name"));
                    if !id.is_empty() {
                        out.push(id);
                    } else if !name.is_empty() {
                        out.push(derived(&name));
                    }
                }
                map.values().for_each(|v| walk(v, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let main = project.read_form(&project.main_form).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
    if let Some(caption) = main.as_ref().and_then(|v| v.pointer("/root/caption")).and_then(|c| c.as_str()).filter(|c| !c.trim().is_empty()) {
        out.push(derived(caption));
    }
    let mut stack = vec![project.dir().join("forms")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                if let Ok(Ok(value)) = std::fs::read_to_string(&path).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
                    walk(&value, &mut out);
                }
            }
        }
    }
    // Só o que é seguro numa chave do registro e num script de instalador.
    out.retain(|id| id != "aylis." && id != "aylis.aylis" && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')));
    out.sort();
    out.dedup();
    out
}

/// Os prefixos de URL dos `UrlScheme` ligados nos forms (o prefixo e a descrição, sem
/// repetir): os instaladores do Windows registram e tiram na desinstalação, e o Android ganha
/// o filtro de intent de cada um.
pub fn url_schemes(project: &Project) -> Vec<(String, String)> {
    fn walk(value: &serde_json::Value, out: &mut Vec<(String, String)>) {
        match value {
            serde_json::Value::Object(map) => {
                let class = map.get("class").and_then(|c| c.as_str()).unwrap_or_default();
                let active = map.get("active").and_then(|a| a.as_bool()).unwrap_or(false);
                if class.split('.').next() == Some("UrlScheme") && active {
                    let scheme = map.get("scheme").and_then(|s| s.as_str()).unwrap_or_default();
                    if let Ok(scheme) = aylis_core::platform::check_scheme(scheme) {
                        let description = map.get("description").and_then(|d| d.as_str()).unwrap_or_default().trim().to_string();
                        if !out.iter().any(|(s, _)| *s == scheme) {
                            out.push((scheme, description));
                        }
                    }
                }
                map.values().for_each(|v| walk(v, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![project.dir().join("forms")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                if let Ok(Ok(value)) = std::fs::read_to_string(&path).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
                    walk(&value, &mut out);
                }
            }
        }
    }
    out
}

/// O nome do manifesto da atualização, ao lado do `.exe` publicado (o mesmo que o
/// `aylis_providers::update::MANIFEST_FILE`).
pub const UPDATE_MANIFEST: &str = "update.json";

/// Grava o manifesto que o `Updater` do app lê (`update.json`, ao lado do `.exe`): a versão
/// publicada, o nome do `.exe` (relativo ao manifesto: os dois sobem para a mesma pasta), o
/// SHA-256 e o tamanho. Com `extra` (os arquivos ao lado do `.exe`), todos vão em `files` (a
/// atualização troca um a um); com o `installer` (o arquivo, o tipo e se é para todos), o
/// `Updater` roda o instalador em silêncio.
pub fn write_update_manifest(project: &Project, exe: &Path, extra: &[PathBuf], installer: Option<(&Path, &str, bool)>) -> Result<PathBuf, String> {
    use sha2::Digest;
    let read = |p: &Path| -> Result<(String, String, usize), String> {
        let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let sha256: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        Ok((p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), sha256, bytes.len()))
    };
    let (file, sha256, size) = read(exe)?;
    let mut manifest = serde_json::json!({ "aylis_update": 1, "version": project.version(), "url": file, "sha256": sha256, "size": size });
    let dir = exe.parent().unwrap_or(Path::new("."));
    let beside: Vec<&PathBuf> = extra.iter().filter(|p| p.is_file() && p.parent() == Some(dir)).collect();
    if !beside.is_empty() {
        let mut files = vec![serde_json::json!({ "path": file, "url": file, "sha256": sha256, "size": size })];
        for p in beside {
            let (name, sha256, size) = read(p)?;
            files.push(serde_json::json!({ "path": name, "url": name, "sha256": sha256, "size": size }));
        }
        manifest["files"] = serde_json::Value::Array(files);
    }
    if let Some((setup, kind, all_users)) = installer {
        let (name, sha256, size) = read(setup)?;
        manifest["installer"] = serde_json::json!({ "url": name, "sha256": sha256, "size": size, "kind": kind, "all_users": all_users });
    }
    let path = exe.with_file_name(UPDATE_MANIFEST);
    std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Os protocolos que os instaladores do Windows registram: os dos `UrlScheme` ligados nos forms
/// e os de `publish.windows.url_schemes` (sem o componente; a descrição é o nome do app). Os
/// inválidos ficam de fora (a publicação já parou neles: `check_windows_options`).
pub fn windows_url_schemes(project: &Project) -> Vec<(String, String)> {
    let mut out = url_schemes(project);
    for scheme in &project.publish.windows.url_schemes {
        if let Ok(scheme) = aylis_core::platform::check_scheme(scheme) {
            if !out.iter().any(|(s, _)| *s == scheme) {
                out.push((scheme, String::new()));
            }
        }
    }
    out
}

/// As permissões que os componentes do projeto pedem, com o motivo (o que a aba Android
/// mostra marcado e travado).
pub fn android_required_permissions(project: &Project) -> Vec<(String, String)> {
    let forms = project.dir().join("forms");
    let classes = aylis_build::used_classes(&forms);
    let needs = device_needs(&forms);
    let mut out: Vec<(String, String)> = vec![("android.permission.INTERNET".into(), "o Aylis (rede e canal de desenvolvimento)".into())];
    let mut add = |name: &str, why: String| {
        // O nome sem os atributos a mais (`" android:maxSdkVersion="30`): uma permissão só uma vez.
        let base = |n: &str| n.split('"').next().unwrap_or(n).to_string();
        if !out.iter().any(|(n, _)| base(n) == base(name)) {
            out.push((name.to_string(), why));
        }
    };
    for &p in &needs.permissions {
        for name in android_permission_names(p) {
            add(name, format!("componente Permissions ({p:?})"));
        }
    }
    if needs.mixer_inputs {
        add("android.permission.RECORD_AUDIO", "componente AudioMixer (entradas do sistema)".into());
    }
    if needs.biometrics.is_some() {
        add("android.permission.USE_BIOMETRIC", "componente Biometrics".into());
    }
    for (class, name) in [
        ("CameraView", "android.permission.CAMERA"),
        ("Microphone", "android.permission.RECORD_AUDIO"),
        ("SpeechRecognizer", "android.permission.RECORD_AUDIO"),
        ("SpeechTranslator", "android.permission.RECORD_AUDIO"),
        ("Notification", "android.permission.POST_NOTIFICATIONS"),
        ("Location", "android.permission.ACCESS_FINE_LOCATION"),
        ("Location", "android.permission.ACCESS_COARSE_LOCATION"),
        ("Network", "android.permission.ACCESS_NETWORK_STATE"),
        ("Vibration", "android.permission.VIBRATE"),
        ("Nfc", "android.permission.NFC"),
        // O push do FCM: mostrar a notificação e receber do Play Services.
        ("PushNotifications", "android.permission.POST_NOTIFICATIONS"),
        ("PushNotifications", "com.google.android.c2dm.permission.RECEIVE"),
        // As ações do aparelho: notificar e, no WakeAppAction, abrir o app em tela cheia.
        ("NotifyAction", "android.permission.POST_NOTIFICATIONS"),
        ("WakeAppAction", "android.permission.POST_NOTIFICATIONS"),
        ("WakeAppAction", "android.permission.USE_FULL_SCREEN_INTENT"),
        ("WakeAppAction", "android.permission.VIBRATE"),
        // A chamada do app no sistema: a conta autogerenciada e a notificação que toca em tela cheia.
        ("SystemCall", "android.permission.MANAGE_OWN_CALLS"),
        ("SystemCall", "android.permission.POST_NOTIFICATIONS"),
        ("SystemCall", "android.permission.USE_FULL_SCREEN_INTENT"),
        ("SystemCall", "android.permission.VIBRATE"),
        // O Android 12+ pede as duas do Bluetooth; antes, a localização (procurar) e as antigas.
        ("Bluetooth", "android.permission.BLUETOOTH_SCAN"),
        ("Bluetooth", "android.permission.BLUETOOTH_CONNECT"),
        ("Bluetooth", "android.permission.ACCESS_FINE_LOCATION\" android:maxSdkVersion=\"30"),
        ("Bluetooth", "android.permission.BLUETOOTH\" android:maxSdkVersion=\"30"),
        ("Bluetooth", "android.permission.BLUETOOTH_ADMIN\" android:maxSdkVersion=\"30"),
    ] {
        if classes.iter().any(|c| c == class) {
            add(name, format!("componente {class}"));
        }
    }
    // As ligações: o que cada opção do Phone pede (a Play Store restringe, a aba Android avisa).
    let phone = |prop: &str| component_flag(&forms, "Phone", prop);
    if phone("direct_call") || phone("dialer_app") {
        add("android.permission.CALL_PHONE", "componente Phone (ligar direto)".into());
    }
    if phone("watch_state") || phone("dialer_app") {
        add("android.permission.READ_PHONE_STATE", "componente Phone (estado das chamadas)".into());
        add("android.permission.READ_CALL_LOG", "componente Phone (o número e o histórico)".into());
    }
    if uses_android_loopback(&forms) {
        add("android.permission.RECORD_AUDIO", "o som dos outros apps (loopback:Android)".into());
        add("android.permission.FOREGROUND_SERVICE", "o som dos outros apps (loopback:Android)".into());
        add("android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION", "o som dos outros apps (loopback:Android)".into());
    }
    // A gravação da câmera leva o som do microfone (`record_audio`, ligado por padrão e por
    // isso fora do form gravado): só a `CameraView` com ele desligado não pede o microfone.
    if component_flag_unless_false(&forms, "CameraView", "record_audio") {
        add("android.permission.RECORD_AUDIO", "componente CameraView (o som da gravação)".into());
    }
    if component_flag(&forms, "Notification", "full_screen") {
        add("android.permission.USE_FULL_SCREEN_INTENT", "componente Notification (tela cheia)".into());
    }
    if let Some(background) = background_service(&forms) {
        let why = || "componente BackgroundService".to_string();
        add("android.permission.FOREGROUND_SERVICE", why());
        for kind in &background.kinds {
            if let Some(permission) = foreground_permission(kind).filter(|p| !p.is_empty()) {
                add(permission, format!("componente BackgroundService ({kind})"));
            }
        }
        add("android.permission.POST_NOTIFICATIONS", why());
        if background.keep_alive {
            add("android.permission.RECEIVE_BOOT_COMPLETED", why());
            add("android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS", why());
        }
    }
    out
}

/// As permissões que a Play Store restringe (só aceita com justificativa ou em apps de
/// certas categorias): a aba Android avisa.
pub const ANDROID_RESTRICTED: [&str; 12] = [
    "android.permission.CALL_PHONE",
    "android.permission.READ_PHONE_STATE",
    "android.permission.READ_CALL_LOG",
    "android.permission.WRITE_CALL_LOG",
    "android.permission.READ_SMS",
    "android.permission.SEND_SMS",
    "android.permission.ACCESS_BACKGROUND_LOCATION",
    "android.permission.MANAGE_EXTERNAL_STORAGE",
    "android.permission.QUERY_ALL_PACKAGES",
    "android.permission.REQUEST_INSTALL_PACKAGES",
    "android.permission.SYSTEM_ALERT_WINDOW",
    "android.permission.USE_FULL_SCREEN_INTENT",
];

/// O arquivo do projeto com o XML a mais do manifesto (mesclado no gerado).
pub const ANDROID_MANIFEST_EXTRA: &str = "android/manifest-extra.xml";

/// O manifesto final do Android (o mesmo do publicar), para a aba Android mostrar.
/// O `android:screenOrientation` da orientação do projeto (`None`: gira com o aparelho, sem o
/// atributo).
pub fn android_screen_orientation(orientation: aylis_core::ScreenOrientation) -> Option<&'static str> {
    use aylis_core::ScreenOrientation as O;
    match orientation {
        O::Any => None,
        O::Portrait => Some("portrait"),
        O::Landscape => Some("landscape"),
        O::SensorPortrait => Some("sensorPortrait"),
        O::SensorLandscape => Some("sensorLandscape"),
    }
}

/// As orientações do iOS (`UIInterfaceOrientation...`) de uma orientação do Aylis, no iPhone
/// (`ipad` falso) ou no iPad. "Deitado num sentido" é o `LandscapeRight` (o botão de início à
/// direita, como o `landscape` do Android).
fn ios_orientations(orientation: aylis_core::ScreenOrientation, ipad: bool) -> &'static [&'static str] {
    use aylis_core::ScreenOrientation as O;
    const PORTRAIT: &str = "UIInterfaceOrientationPortrait";
    const UPSIDE_DOWN: &str = "UIInterfaceOrientationPortraitUpsideDown";
    const LEFT: &str = "UIInterfaceOrientationLandscapeLeft";
    const RIGHT: &str = "UIInterfaceOrientationLandscapeRight";
    match (orientation, ipad) {
        // O iPhone não usa o de cabeça para baixo (os com entalhe nem deixam); o iPad, todos.
        (O::Any, false) => &[PORTRAIT, LEFT, RIGHT],
        (O::Any, true) => &[PORTRAIT, UPSIDE_DOWN, LEFT, RIGHT],
        (O::Portrait, _) => &[PORTRAIT],
        (O::SensorPortrait, _) => &[PORTRAIT, UPSIDE_DOWN],
        (O::Landscape, _) => &[RIGHT],
        (O::SensorLandscape, _) => &[LEFT, RIGHT],
    }
}

/// As chaves de orientação do `Info.plist`: as do projeto somadas às dos forms com orientação
/// própria (o iOS só gira para as que o `Info.plist` declara, e um form deitado num app em pé
/// precisa da dele lá); a primeira é a do projeto, com que o app abre. No iPad, sem todas as
/// orientações, o app pede a tela inteira (`UIRequiresFullScreen`, sem dividir a tela).
pub fn ios_orientation_plist(project: aylis_core::ScreenOrientation, forms: &[aylis_core::ScreenOrientation]) -> String {
    let list = |ipad: bool| {
        let mut out: Vec<&str> = Vec::new();
        for o in std::iter::once(&project).chain(forms) {
            for name in ios_orientations(*o, ipad) {
                if !out.contains(name) {
                    out.push(name);
                }
            }
        }
        out
    };
    let array = |names: &[&str]| names.iter().map(|n| format!("<string>{n}</string>")).collect::<String>();
    let (phone, pad) = (list(false), list(true));
    let mut out = format!("  <key>UISupportedInterfaceOrientations</key><array>{}</array>\n", array(&phone));
    out.push_str(&format!("  <key>UISupportedInterfaceOrientations~ipad</key><array>{}</array>\n", array(&pad)));
    if pad.len() < 4 {
        out.push_str("  <key>UIRequiresFullScreen</key><true/>\n");
    }
    out
}

/// As orientações próprias dos forms do projeto (a propriedade `orientation` da raiz de cada
/// um; `project` não conta), sem repetir.
pub fn form_orientations(project: &Project) -> Vec<aylis_core::ScreenOrientation> {
    let mut out = Vec::new();
    for entry in &project.forms {
        let Ok(text) = std::fs::read_to_string(project.file(&entry.file)) else { continue };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let own = json["root"]["orientation"]
            .as_str()
            .and_then(<aylis_core::FormOrientation as aylis_core::PropEnum>::from_name)
            .and_then(aylis_core::FormOrientation::own);
        if let Some(o) = own.filter(|o| !out.contains(o)) {
            out.push(o);
        }
    }
    out
}

/// O `targetSdk` sem escolha no projeto: o que a Play Store exige de app novo e de atualização
/// (36 desde 31/08/2026). Com 35 ou mais, o Android 15+ põe o app atrás das barras do sistema e
/// a `AylisActivity` devolve o conteúdo à área livre (o `SystemBars` pinta as faixas).
pub const ANDROID_TARGET_SDK: u32 = 36;

pub fn android_manifest_preview(project: &Project) -> Result<String, String> {
    let has_icon = !project.publish.icon.is_empty();
    android_manifest(project, &project.lib_name(), has_icon)
}

/// `package`: o nome da biblioteca (`Project::lib_name`), que a AylisActivity carrega.
fn android_manifest(project: &Project, package: &str, icon: bool) -> Result<String, String> {
    let a = &project.publish.android;
    let version_code: u32 = if a.version_code > 0 {
        a.version_code
    } else {
        // 1.2.3 → 10203 (a parte numérica: a beta 1.2.3-beta.1 também; para mandar as betas à
        // loja com códigos crescentes, `version_code` nas Opções do Android).
        let [x, y, z, _] = aylis_build::version_numbers(project.version()).map(u32::from);
        let x = if aylis_build::version_core(project.version()).is_empty() { 1 } else { x };
        (x * 10000 + y * 100 + z).max(1)
    };
    let (min_sdk, target_sdk) = (if a.min_sdk > 0 { a.min_sdk } else { 26 }, if a.target_sdk > 0 { a.target_sdk } else { ANDROID_TARGET_SDK });
    let mut permissions = String::new();
    let mut declared: Vec<String> = Vec::new();
    for (name, _) in android_required_permissions(project).into_iter().chain(a.permissions.iter().map(|p| (p.clone(), String::new()))) {
        let full = if name.contains('.') { name } else { format!("android.permission.{name}") };
        if !declared.contains(&full) {
            permissions.push_str(&format!("    <uses-permission android:name=\"{full}\" />\n"));
            declared.push(full);
        }
    }
    let forms = project.dir().join("forms");
    let camera = aylis_build::used_classes(&forms).iter().any(|c| c == "CameraView") || declared.iter().any(|d| d == "android.permission.CAMERA");
    let mut features: Vec<(String, bool)> = a.features.clone();
    if camera && !features.iter().any(|(f, _)| f.starts_with("android.hardware.camera")) {
        features.push(("android.hardware.camera.any".into(), false));
    }
    for (name, required) in &features {
        permissions.push_str(&format!("    <uses-feature android:name=\"{}\" android:required=\"{required}\" />\n", xml_escape(name)));
    }
    if a.tablet_only {
        permissions.push_str("    <supports-screens android:smallScreens=\"false\" android:normalScreens=\"false\" android:largeScreens=\"true\" android:xlargeScreens=\"true\" />\n");
    }
    let icon = if icon { "\n        android:icon=\"@mipmap/ic_launcher\"" } else { "" };
    let theme = if a.window_colors()?.is_some() { "@style/AylisTheme" } else { android_base_theme(project) };
    let orientation = android_screen_orientation(project.orientation()).map_or(String::new(), |o| format!("\n            android:screenOrientation=\"{o}\""));
    let keep_on = if a.keep_screen_on { "\n            android:keepScreenOn=\"true\"" } else { "" };
    // O PictureInPicture: a activity pode ir para a janela pequena (o configChanges já tem o
    // tamanho e o layout da tela, e a activity não reinicia ao entrar nem ao sair).
    let pip = if aylis_build::used_classes(&forms).iter().any(|c| c == "PictureInPicture") { "\n            android:supportsPictureInPicture=\"true\"" } else { "" };
    // O provedor dos arquivos que o app entrega aos outros: os do AppLink e a imagem copiada, que
    // qualquer código pode copiar. Fechado (`exported="false"`): só lê quem o sistema deixa.
    // O AppLink com o `on_shared` num form: o app na lista de compartilhar dos outros.
    let app_link = aylis_build::used_classes(&forms).iter().any(|c| c == "AppLink");
    let receives_shares = app_link && forms_use_event(&forms, "on_shared");
    let mut provider = format!(
            "        <provider android:name=\"dev.aylis.AylisActivity$Files\" android:authorities=\"{}.aylis.files\" android:exported=\"false\" android:grantUriPermissions=\"true\" />\n",
        project.identifier()
    );
    // O app de telefone: o InCallService (o sistema entrega as chamadas a ele) e o discador
    // (sem o DIAL, o Android não deixa o app virar o discador padrão).
    let mut dialer = String::new();
    if component_flag(&forms, "Phone", "dialer_app") {
        provider.push_str("        <service android:name=\"dev.aylis.AylisActivity$Calls\" android:permission=\"android.permission.BIND_INCALL_SERVICE\" android:exported=\"true\">\n            <meta-data android:name=\"android.telecom.IN_CALL_SERVICE_UI\" android:value=\"true\" />\n            <intent-filter>\n                <action android:name=\"android.telecom.InCallService\" />\n            </intent-filter>\n        </service>\n");
        dialer.push_str("            <intent-filter>\n                <action android:name=\"android.intent.action.DIAL\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n            </intent-filter>\n            <intent-filter>\n                <action android:name=\"android.intent.action.DIAL\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <data android:scheme=\"tel\" />\n            </intent-filter>\n");
    }
    // O SystemCall: o ConnectionService autogerenciado (só o Telecom liga nele, pela permissão
    // BIND_TELECOM_CONNECTION_SERVICE) e o receiver dos botões da notificação da chamada.
    if aylis_build::used_classes(&forms).iter().any(|c| c == "SystemCall") {
        provider.push_str("        <service android:name=\"dev.aylis.AylisActivity$CallService\" android:permission=\"android.permission.BIND_TELECOM_CONNECTION_SERVICE\" android:exported=\"true\">\n            <intent-filter>\n                <action android:name=\"android.telecom.ConnectionService\" />\n            </intent-filter>\n        </service>\n");
        provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$CallActions\" android:exported=\"false\" />\n");
    }
    // O som dos outros apps (`loopback:Android` no Microphone ou no AudioMixer): o serviço da
    // captura, que o Android 10+ exige rodando enquanto ela dura.
    if uses_android_loopback(&forms) {
        provider.push_str("        <service android:name=\"dev.aylis.AylisActivity$Projection\" android:exported=\"false\" android:foregroundServiceType=\"mediaProjection\" />
");
    }
    // O BackgroundService: o serviço em primeiro plano com os tipos dele e, com keep_alive, o boot.
    if let Some(background) = background_service(&forms) {
        let unknown: Vec<&str> = background.kinds.iter().map(String::as_str).filter(|k| foreground_permission(k).is_none()).collect();
        if !unknown.is_empty() {
            let known: Vec<&str> = FOREGROUND_TYPES.iter().map(|(name, _)| *name).collect();
            return Err(format!("BackgroundService: tipo de serviço desconhecido no kind: {} (os aceitos: {})", unknown.join(", "), known.join(", ")));
        }
        let types = xml_escape(&background.kinds.join("|"));
        // O `specialUse`: o motivo que a Play Store pede, na propriedade do serviço.
        if background.kinds.iter().any(|k| k == "specialUse") {
            let reason = if background.special_use_reason.is_empty() { "background" } else { background.special_use_reason.as_str() };
            provider.push_str(&format!(
                "        <service android:name=\"dev.aylis.AylisActivity$Background\" android:exported=\"false\" android:foregroundServiceType=\"{types}\">\n            <property android:name=\"android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE\" android:value=\"{}\" />\n        </service>\n",
                xml_escape(reason)
            ));
        } else {
            provider.push_str(&format!("        <service android:name=\"dev.aylis.AylisActivity$Background\" android:exported=\"false\" android:foregroundServiceType=\"{types}\" />\n"));
        }
        if background.keep_alive {
            provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Boot\" android:exported=\"true\">\n            <intent-filter>\n                <action android:name=\"android.intent.action.BOOT_COMPLETED\" />\n            </intent-filter>\n        </receiver>\n");
        }
    }
    // O push do FCM: o receiver das mensagens (só o Play Services manda, pela permissão
    // SEND) e o Play Services visível ao app (Android 11+, para pedir o token a ele).
    if aylis_build::used_classes(&forms).iter().any(|c| c == "PushNotifications") {
        provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Push\" android:exported=\"true\" android:permission=\"com.google.android.c2dm.permission.SEND\">\n            <intent-filter>\n                <action android:name=\"com.google.android.c2dm.intent.RECEIVE\" />\n                <action android:name=\"com.google.android.c2dm.intent.REGISTRATION\" />\n            </intent-filter>\n        </receiver>\n");
        permissions.push_str("    <queries>\n        <package android:name=\"com.google.android.gms\" />\n    </queries>\n");
    }
    // As ações do aparelho: o receiver dos botões que respondem sem abrir o app e do fim do
    // tempo (só o próprio app manda).
    if aylis_build::used_classes(&forms).iter().any(|c| c == "WakeAppAction" || c == "NotifyAction") {
        provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Actions\" android:exported=\"false\" />\n");
    }
    // Um app, uma activity (`singleTask`): um link, um compartilhar e o toque no ícone chegam ao app já
    // aberto (`onNewIntent`). Com o padrão do Android, tocar no ícone podia criar uma segunda activity,
    // e o laço da janela só existe uma vez por processo: o app reiniciava e perdia o que estava aberto.
    // Os prefixos dos `UrlScheme` ligados nos forms: cada um abre o app como um `deep_links`.
    let schemes = url_schemes(project);
    let mut links = String::new();
    links.push_str(&dialer);
    if receives_shares {
        links.push_str("            <intent-filter>\n                <action android:name=\"android.intent.action.SEND\" />\n                <action android:name=\"android.intent.action.SEND_MULTIPLE\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <data android:mimeType=\"*/*\" />\n            </intent-filter>\n");
    }
    let scheme_links: Vec<String> = schemes.iter().filter(|(s, _)| !a.deep_links.iter().any(|l| l.split("://").next() == Some(s.as_str()))).map(|(s, _)| format!("{s}://")).collect();
    for link in a.deep_links.iter().chain(&scheme_links).filter(|l| !l.trim().is_empty()) {
        let (scheme, rest) = link.split_once("://").unwrap_or((link.as_str(), ""));
        let (host, path) = rest.split_once('/').map_or((rest, String::new()), |(h, p)| (h, format!("/{p}")));
        let mut data = format!("android:scheme=\"{}\"", xml_escape(scheme));
        if !host.is_empty() {
            data.push_str(&format!(" android:host=\"{}\"", xml_escape(host)));
        }
        if !path.is_empty() && path != "/" {
            data.push_str(&format!(" android:pathPrefix=\"{}\"", xml_escape(&path)));
        }
        let verify = if scheme == "https" { " android:autoVerify=\"true\"" } else { "" };
        links.push_str(&format!(
            "            <intent-filter{verify}>\n                <action android:name=\"android.intent.action.VIEW\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <category android:name=\"android.intent.category.BROWSABLE\" />\n                <data {data} />\n            </intent-filter>\n"
        ));
    }
    // O gesto de voltar com a prévia (Android 13+): a `AylisActivity` pega o Voltar enquanto há
    // para onde voltar dentro do app, e o sistema fica com o resto. Antes disso, é a tecla.
    let back = if target_sdk >= 33 { "\n        android:enableOnBackInvokedCallback=\"true\"" } else { "" };
    let base = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Gerado pelo aylis. A AylisActivity (uma NativeActivity com o teclado completo) carrega lib{package}.so e chama android_main. -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{id}"
    android:versionCode="{version_code}"
    android:versionName="{version}">

    <uses-sdk android:minSdkVersion="{min_sdk}" android:targetSdkVersion="{target_sdk}" />
{permissions}
    <application
        android:label="{label}"{icon}
        android:hasCode="true"{back}
        android:theme="{theme}">
        <activity
            android:name="dev.aylis.AylisActivity"
            android:exported="true"{orientation}{keep_on}{pip}
            android:launchMode="singleTask"
            android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|density"
            android:windowSoftInputMode="adjustResize|stateAlwaysHidden">
            <meta-data android:name="android.app.lib_name" android:value="{package}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
{links}        </activity>
{provider}    </application>
</manifest>
"#,
        id = project.identifier(),
        version = project.version(),
        label = xml_escape(project.app_name()),
    );
    match std::fs::read_to_string(project.file(ANDROID_MANIFEST_EXTRA)) {
        Ok(extra) => merge_manifest_extra(&base, &extra),
        Err(_) => Ok(base),
    }
}

/// Mescla o XML a mais (`android/manifest-extra.xml`): um `<manifest>` cujos filhos entram no
/// gerado; os de dentro de um `<application>` entram na aplicação, com os atributos `android:` dele
/// (`usesCleartextTraffic`), que valem no lugar dos gerados. Confere se é XML válido.
pub fn merge_manifest_extra(base: &str, extra: &str) -> Result<String, String> {
    let merged = merge_manifest(base, extra, ANDROID_MANIFEST_EXTRA)?;
    application_attributes(&merged, extra)
}

/// Os atributos do `<application>` do XML a mais no do manifesto.
fn application_attributes(base: &str, extra: &str) -> Result<String, String> {
    const ANDROID: &str = "http://schemas.android.com/apk/res/android";
    let doc = roxmltree::Document::parse(extra).map_err(|e| format!("{ANDROID_MANIFEST_EXTRA}: {e}"))?;
    let mut out = base.to_string();
    for a in doc.root_element().children().filter(|c| c.tag_name().name() == "application").flat_map(|c| c.attributes()) {
        if a.namespace() != Some(ANDROID) {
            return Err(format!("{ANDROID_MANIFEST_EXTRA}: o atributo {} do <application> precisa do prefixo android: (com xmlns:android=\"{ANDROID}\" no <manifest>)", a.name()));
        }
        let start = out.find("    <application").ok_or("manifesto sem <application>")? + "    <application".len();
        // O fim da marca: o primeiro `>` fora de aspas.
        let mut quoted = false;
        let end = out[start..].find(|c| {
            quoted ^= c == '"';
            c == '>' && !quoted
        });
        let end = start + end.ok_or("manifesto com o <application> aberto")?;
        let (key, value) = (format!("android:{}=\"", a.name()), xml_escape(a.value()));
        match out[start..end].find(&key) {
            Some(at) => {
                let from = start + at + key.len();
                let to = from + out[from..end].find('"').ok_or("manifesto com aspas abertas")?;
                out.replace_range(from..to, &value);
            }
            None => out.insert_str(end, &format!("\n        {key}{value}\"")),
        }
    }
    roxmltree::Document::parse(&out).map_err(|e| format!("o manifesto mesclado não é XML válido: {e}"))?;
    Ok(out)
}

/// O [`merge_manifest_extra`] com a origem do XML (`from`), para os erros e o comentário.
fn merge_manifest(base: &str, extra: &str, from: &str) -> Result<String, String> {
    let doc = roxmltree::Document::parse(extra).map_err(|e| format!("{from}: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "manifest" {
        return Err(format!("{from}: a raiz deve ser <manifest>"));
    }
    let text = |node: roxmltree::Node| extra[node.range()].to_string();
    let (mut top, mut app) = (String::new(), String::new());
    for child in root.children().filter(|c| c.is_element()) {
        if child.tag_name().name() == "application" {
            for inner in child.children().filter(|c| c.is_element()) {
                app.push_str(&format!("        {}\n", text(inner)));
            }
        } else {
            top.push_str(&format!("    {}\n", text(child)));
        }
    }
    let mut out = base.to_string();
    if !app.is_empty() {
        let at = out.rfind("    </application>").ok_or("manifesto sem </application>")?;
        out.insert_str(at, &format!("        <!-- de {from} -->\n{app}"));
    }
    if !top.is_empty() {
        let at = out.find("    <application").ok_or("manifesto sem <application>")?;
        out.insert_str(at, &format!("    <!-- de {from} -->\n{top}"));
    }
    roxmltree::Document::parse(&out).map_err(|e| format!("o manifesto mesclado não é XML válido: {e}"))?;
    Ok(out)
}

/// O ícone do projeto em `res/`: os 5 tamanhos e o adaptativo (a cor de fundo do
/// `icon_background`, ou a da borda da imagem). `false` se não tiver.
fn android_icon(project: &Project, work: &Path) -> Result<bool, String> {
    if project.publish.icon.is_empty() {
        return Ok(false);
    }
    let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
    let background = Color::from_hex(&project.publish.icon_background).map(|c| [c.r, c.g, c.b]);
    let monochrome = match project.publish.android.monochrome_icon.trim() {
        "" => None,
        file => Some(crate::icons::Icon::open(&project.file(file))?),
    };
    crate::icons::android(&icon, &work.join("res"), background, monochrome.as_ref())?;
    Ok(true)
}

/// O tema do sistema de onde o do app parte.
fn android_base_theme(project: &Project) -> &'static str {
    if project.publish.android.fullscreen { "@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen" } else { "@android:style/Theme.DeviceDefault.NoActionBar" }
}

/// O tema com a cor da janela inicial (`window_color` e `window_color_dark`) em `res/`: o que
/// aparece até o app pintar o primeiro quadro e, do Android 12 em diante, o fundo da tela de
/// abertura. Sem cor escolhida, `false`: o app fica com o tema do sistema.
fn android_window_theme(project: &Project, work: &Path) -> Result<bool, String> {
    let Some([light, dark]) = project.publish.android.window_colors()? else { return Ok(false) };
    let write = |file: &str, body: String| -> Result<(), String> {
        let path = work.join("res").join(file);
        std::fs::create_dir_all(path.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        std::fs::write(&path, format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n{body}</resources>\n")).map_err(|e| format!("{}: {e}", path.display()))
    };
    let color = |c: Color| format!("    <color name=\"aylis_window\">#{:02X}{:02X}{:02X}</color>\n", c.r, c.g, c.b);
    write("values/aylis_window.xml", color(light))?;
    write("values-night/aylis_window.xml", color(dark))?;
    let theme = |more: &str| {
        format!("    <style name=\"AylisTheme\" parent=\"{}\">\n        <item name=\"android:windowBackground\">@color/aylis_window</item>\n{more}    </style>\n", android_base_theme(project))
    };
    write("values/aylis_theme.xml", theme(""))?;
    write("values-v31/aylis_theme.xml", theme("        <item name=\"android:windowSplashScreenBackground\">@color/aylis_window</item>\n"))?;
    Ok(true)
}

/// O AAB (Android App Bundle, o formato da Play Store): os recursos em protobuf
/// (`aapt2 --proto-format`), o módulo `base` montado à mão, o `bundletool` e a assinatura
/// com o `jarsigner`.
#[allow(clippy::too_many_arguments)]
fn android_bundle(
    project: &Project,
    tools: &AndroidTools,
    work: &Path,
    out: &Path,
    has_res: bool,
    libraries: Option<&AndroidLibraries>,
    manifest: &Path,
    (keystore, alias, store_pass, key_pass): (&Path, &str, &str, &str),
    developer_key: bool,
    control: &Control,
    sink: Sink,
) -> Result<Published, String> {
    let bundletool = bundletool().ok_or("bundletool não encontrado (Ferramentas → Verificar ambiente baixa)")?;
    sink(Event::Step("Montando o AAB…".into()));
    let aapt2 = tools.build_tools.join(exe("aapt2"));
    let proto = work.join("proto.apk");
    let mut link = Command::new(&aapt2);
    link.arg("link").arg("--proto-format").arg("-o").arg(&proto).arg("--manifest").arg(manifest).arg("-I").arg(&tools.platform_jar);
    if let Some(l) = libraries {
        l.link(&mut link);
    }
    if has_res {
        link.arg("-R").arg(work.join("res.zip")).arg("--auto-add-overlay");
    }
    run_tool(&mut link, control, sink, LineKind::Tool)?;
    // O módulo: manifest/, dex/, lib/, res/, assets/, root/ e resources.pb.
    let module = work.join("base");
    std::fs::create_dir_all(&module).map_err(|e| e.to_string())?;
    let jar = tools.java.join(exe("jar"));
    run_tool(Command::new(&jar).arg("--extract").arg("--file").arg(&proto).current_dir(&module), control, sink, LineKind::Tool)?;
    std::fs::create_dir_all(module.join("manifest")).map_err(|e| e.to_string())?;
    std::fs::rename(module.join("AndroidManifest.xml"), module.join("manifest/AndroidManifest.xml")).map_err(|e| format!("manifesto: {e}"))?;
    std::fs::create_dir_all(module.join("dex")).map_err(|e| e.to_string())?;
    for name in dex_files(&work.join("dex")) {
        std::fs::copy(work.join("dex").join(&name), module.join("dex").join(&name)).map_err(|e| format!("{name}: {e}"))?;
    }
    copy_dir(&work.join("lib"), &module.join("lib"))?;
    for name in ["root", "assets"] {
        if work.join(name).is_dir() {
            copy_dir(&work.join(name), &module.join(name))?;
        }
    }
    // O modelo do ML Kit é lido direto do APK: não pode ir compactado.
    let config = work.join("BundleConfig.json");
    std::fs::write(&config, r#"{"compression":{"uncompressedGlob":["assets/**.tflite","assets/**.tfl","assets/**.lite"]}}"#).map_err(|e| e.to_string())?;
    let base_zip = work.join("base.zip");
    run_tool(Command::new(&jar).arg("--create").arg("--no-manifest").arg("--file").arg(&base_zip).arg("-C").arg(&module).arg("."), control, sink, LineKind::Tool)?;
    let aab = out.join(format!("{}-{}.aab", file_name(project.app_name()), project.version()));
    let _ = std::fs::remove_file(&aab);
    run_tool(
        Command::new(tools.java.join(exe("java")))
            .arg("-jar")
            .arg(&bundletool)
            .arg("build-bundle")
            .arg(format!("--modules={}", base_zip.display()))
            .arg(format!("--config={}", config.display()))
            .arg(format!("--output={}", aab.display())),
        control,
        sink,
        LineKind::Tool,
    )?;
    run_tool(
        Command::new(tools.java.join(exe("jarsigner")))
            .args(["-sigalg", "SHA256withRSA", "-digestalg", "SHA-256", "-keystore"])
            .arg(keystore)
            .args(["-storepass:env", "AYLIS_SIGN_STORE", "-keypass:env", "AYLIS_SIGN_KEY"])
            .arg(&aab)
            .arg(alias)
            .env("AYLIS_SIGN_STORE", store_pass)
            .env("AYLIS_SIGN_KEY", key_pass),
        control,
        sink,
        LineKind::Tool,
    )?;
    let _ = std::fs::remove_dir_all(work);
    sink(Event::Line(format!("{} ({})", aab.display(), size(&aab)), LineKind::Tool));
    if !developer_key {
        sink(Event::Line("Assinado com a chave de depuração: a Play Store recusa; configure a chave do desenvolvedor (Projeto → Opções).".into(), LineKind::Tool));
    }
    Ok(Published { main: aab, dir: out.to_path_buf() })
}

/// A chave de depuração do Android (criada na primeira vez, como o Android Studio faz).
fn debug_keystore(tools: &AndroidTools, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).ok_or("pasta do usuário")?;
    let keystore = home.join(".android/debug.keystore");
    if !keystore.is_file() {
        std::fs::create_dir_all(keystore.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        run_tool(
            Command::new(tools.java.join(exe("keytool")))
                .args(["-genkeypair", "-keystore"])
                .arg(&keystore)
                .args(["-storepass", "android", "-alias", "androiddebugkey", "-keypass", "android", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000"])
                .args(["-dname", "CN=Android Debug,O=Android,C=US"]),
            control,
            sink,
            LineKind::Tool,
        )?;
    }
    Ok(keystore)
}

pub(crate) fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// ---------------------------------------------------------------------------
// Web

/// O `Cargo.lock` que vale para o crate em `dir`: o dele ou o do workspace acima.
pub(crate) fn cargo_lock_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().map(|d| d.join("Cargo.lock")).find(|p| p.is_file())
}

/// O `wasm-bindgen` da mesma versão que o projeto usou: o formato do `.wasm` muda a cada
/// versão, e um projeto novo resolve a mais recente. A do PATH, se for igual; senão uma
/// instalada pelo aylis (uma vez por versão) na pasta de ferramentas dele.
fn wasm_bindgen_tool(crate_dir: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let wanted = cargo_lock_of(crate_dir).and_then(|lock| env::lock_version(&lock, "wasm-bindgen"));
    let Some(wanted) = wanted else { return Ok(PathBuf::from("wasm-bindgen")) };
    let installed = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|v| v.split_whitespace().nth(1).map(str::to_string));
    if installed.as_deref() == Some(wanted.as_str()) {
        return Ok(PathBuf::from("wasm-bindgen"));
    }
    let root = crate::dap::tools_dir().ok_or("sem pasta de ferramentas (LOCALAPPDATA/HOME)")?.join(format!("wasm-bindgen-{wanted}"));
    let tool = root.join("bin").join(exe("wasm-bindgen"));
    if !tool.is_file() {
        sink(Event::Step(format!("Instalando o wasm-bindgen {wanted}, a versão que o projeto usa (uma vez só)…")));
        run_tool(
            Command::new("cargo").args(["install", "wasm-bindgen-cli", "--version", &wanted, "--locked", "--root"]).arg(&root),
            control,
            sink,
            LineKind::Tool,
        )?;
    }
    if tool.is_file() { Ok(tool) } else { Err(format!("o wasm-bindgen {wanted} não ficou em {}", tool.display())) }
}

/// O perfil de release das compilações para o navegador: o wasm é baixado (no celular, pela
/// rede móvel) e compilado pelo navegador a cada visita nova, então o tamanho pesa mais que
/// alguns por cento de velocidade. LTO com uma unidade só tira o código que nenhum form usa,
/// `opt-level = "s"` otimiza para tamanho e `strip` tira os nomes das funções (a seção `name`,
/// só para depuração: 1,4 MB em cada wasm; a mensagem de um pânico continua com o arquivo e a
/// linha). Medido na família Standard das demonstrações: 6,6 → 3,7 MB (1,91 → 1,35 MB
/// comprimido); veja `medicoes/web_wasm.json`. Pelas variáveis do cargo, valendo também para
/// os projetos de fora (o `Cargo.toml` deles não muda) e sem mexer no release do desktop.
const WEB_RELEASE: [(&str, &str); 4] = [
    ("CARGO_PROFILE_RELEASE_LTO", "fat"),
    ("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),
    ("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s"),
    ("CARGO_PROFILE_RELEASE_STRIP", "symbols"),
];

/// [`WEB_RELEASE`] no formato do [`cargo`].
fn web_release_env<'a>() -> Vec<(&'a str, &'a Path)> {
    WEB_RELEASE.iter().map(|(k, v)| (*k, Path::new(*v))).collect()
}

/// Copia a pasta `from` (com as subpastas) para `to`; devolve quantos arquivos.
fn copy_tree(from: &Path, to: &Path) -> Result<usize, String> {
    let mut count = 0;
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(0) };
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in entries.flatten() {
        let (path, name) = (e.path(), e.file_name());
        if path.is_dir() {
            count += copy_tree(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name)).map_err(|e| format!("{}: {e}", path.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

fn web(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    sink(Event::Step("Compilando para WebAssembly…".into()));
    // O `.wasm` e o que o wasm-bindgen gera levam o nome da biblioteca (com `_`).
    let package = project.lib_name();
    let mut args = vec!["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown"];
    if !options.debug {
        args.push("--release");
    }
    let features = options.features.join(",");
    if !features.is_empty() {
        args.extend(["--features", features.as_str()]);
    }
    let crate_dir = options.crate_dir.clone().unwrap_or_else(|| project.code_dir());
    let envs = if options.debug { Vec::new() } else { web_release_env() };
    let built = cargo("cargo", &args, &crate_dir, &envs, control, sink)?;
    let wasm = built
        .artifacts
        .iter()
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|e| e == "wasm"))
        .cloned()
        .unwrap_or_else(|| crate::shared_target_dir().join("wasm32-unknown-unknown").join(profile(options)).join(format!("{package}.wasm")));
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    sink(Event::Step("Gerando o pacote web (wasm-bindgen)…".into()));
    run_tool(
        Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(out.join("pkg")).arg(&wasm),
        control,
        sink,
        LineKind::Tool,
    )?;
    // O ícone da aba (o `.ico` com 16/32/48 e o PNG) e o da tela inicial do celular.
    let mut favicon = String::new();
    if !project.publish.icon.is_empty() {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        crate::icons::web(&icon, out)?;
        favicon = WEB_ICON_LINKS.into();
    }
    let (js, wasm_file) = cache_web_page(out, &package)?;
    let preload = web_preload(&js, &wasm_file);
    let index = out.join("index.html");
    let html = format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title}</title>{favicon}{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: #f3f4f6; }}
    @media (prefers-color-scheme: dark) {{ html, body {{ background: #111; }} }}
    /* O form ocupa a janela do navegador (como no celular). */
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
  </style>
</head>
<body>
  <!-- Gerado pelo Aylis. Sirva esta pasta com qualquer servidor web (o .wasm não abre direto do disco). -->
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    wasm.aylis_start();
    {sw}
  </script>
</body>
</html>
"#,
        title = xml_escape(project.app_name()),
        sw = REGISTER_SERVICE_WORKER,
    );
    std::fs::write(&index, html).map_err(|e| e.to_string())?;
    // As pastas que ficaram fora do wasm (`publish.web_on_demand`): ao lado da página, onde o
    // `Ui::load_asset` do app as procura.
    for folder in aylis_build::web_on_demand(&project.dir()) {
        let (from, to) = (project.file(&folder), out.join(&folder));
        let copied = copy_tree(&from, &to)?;
        sink(Event::Line(format!("{folder}: {copied} arquivo(s) ao lado da página (baixados sob demanda)"), LineKind::Tool));
    }
    let wasm_out = out.join("pkg").join(&wasm_file);
    sink(Event::Line(format!("{} ({} de wasm)", out.display(), size(&wasm_out)), LineKind::Tool));
    Ok(Published { main: index, dir: out.to_path_buf() })
}

/// A IDE lite no navegador (o "Experimentar" da página do aylis): compila o `aylis-ide-web`
/// para WebAssembly e grava em `out` a página que a carrega (`index.html` e `pkg/`).
pub fn ide_web(out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let root = crate::aylis_root();
    let crate_dir = root.join("crates").join("aylis-ide-web");
    sink(Event::Step("Compilando a IDE lite para WebAssembly…".into()));
    let args = ["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", "--release"];
    let built = cargo("cargo", &args, &crate_dir, &web_release_env(), control, sink)?;
    let wasm = built
        .artifacts
        .iter()
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|e| e == "wasm"))
        .cloned()
        .ok_or("o cargo não entregou o .wasm da IDE")?;
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    sink(Event::Step("Gerando o pacote web (wasm-bindgen)…".into()));
    run_tool(Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(out.join("pkg")).arg(&wasm), control, sink, LineKind::Tool)?;
    let (js, wasm_file) = cache_web_page(out, "aylis_ide_web")?;
    let preload = web_preload(&js, &wasm_file);
    // O ícone da aba: o da IDE de desktop.
    let favicon = match std::fs::copy(root.join("crates").join("aylis-ide").join("resources").join("aylis-ide.ico"), out.join("favicon.ico")) {
        Ok(_) => "\n  <link rel=\"icon\" href=\"favicon.ico\" sizes=\"any\">",
        Err(_) => "",
    };
    let index = out.join("index.html");
    let html = format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Aylis — a IDE no navegador</title>{favicon}{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: #1e1f22; color: #c9ccd3; font: 15px system-ui, sans-serif; }}
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
    #carregando {{ position: fixed; inset: 0; display: grid; place-items: center; }}
  </style>
</head>
<body>
  <!-- Gerado pelo aylis-tool ide-web. Sirva esta pasta com qualquer servidor web. -->
  <div id="carregando">Carregando a IDE do Aylis…</div>
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    document.getElementById("carregando").remove();
    wasm.aylis_ide_start();
    {sw}
  </script>
</body>
</html>
"#,
        sw = REGISTER_SERVICE_WORKER,
    );
    std::fs::write(&index, html).map_err(|e| e.to_string())?;
    let wasm_out = out.join("pkg").join(&wasm_file);
    sink(Event::Line(format!("{} ({} de wasm)", out.display(), size(&wasm_out)), LineKind::Tool));
    Ok(index)
}

/// Uma família das demonstrações: a categoria da paleta, a pasta dela (`demos/<pasta>/`) e as
/// features do `aylis-demos` que as classes dela pedem.
pub struct DemoFamily {
    pub category: String,
    pub folder: String,
    pub features: Vec<&'static str>,
    pub classes: Vec<String>,
}

/// As famílias das demonstrações (as categorias da paleta com alguma classe que roda no
/// navegador), na ordem em que aparecem no `aylis::classes`.
pub fn demo_families() -> Vec<DemoFamily> {
    let facade = std::fs::read_to_string(crate::aylis_root().join("crates").join("aylis").join("src").join("lib.rs")).unwrap_or_default();
    let mut families: Vec<DemoFamily> = Vec::new();
    for (class, category) in aylis_build::class_categories(&facade) {
        if !aylis_build::demo_on_web(class) {
            continue;
        }
        let at = match families.iter().position(|f| f.category == category) {
            Some(i) => i,
            None => {
                families.push(DemoFamily { category: category.to_string(), folder: demo_folder(category), features: Vec::new(), classes: Vec::new() });
                families.len() - 1
            }
        };
        let family = &mut families[at];
        family.classes.push(class.to_string());
        if let Some(f) = aylis_build::demo_feature(class).filter(|f| !family.features.contains(f)) {
            family.features.push(f);
        }
    }
    families
}

/// A pasta de uma família: a categoria em minúsculas, com `-` no lugar dos espaços
/// ("Data Controls" → `data-controls`). A documentação monta o mesmo caminho.
pub fn demo_folder(category: &str) -> String {
    category.trim().to_lowercase().replace(' ', "-")
}

/// Os componentes de verdade da documentação: um wasm por família ([`demo_families`]), cada
/// um em `out/<pasta>/` com a página que o carrega (`index.html?class=Button&theme=dark`).
/// `only`: só as famílias com esses nomes (a categoria ou a pasta).
pub fn demos(out: &Path, only: &[String], control: &Control, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let crate_dir = crate::aylis_root().join("crates").join("aylis-demos");
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    let mut pages = Vec::new();
    let families = demo_families();
    for family in families.iter().filter(|f| only.is_empty() || only.iter().any(|o| o.eq_ignore_ascii_case(&f.category) || *o == f.folder)) {
        sink(Event::Step(format!("Compilando a família {} ({} componentes)…", family.category, family.classes.len())));
        let features = family.features.join(",");
        let mut args = vec!["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", "--release"];
        if !features.is_empty() {
            args.extend(["--features", features.as_str()]);
        }
        let mut envs = web_release_env();
        envs.push(("AYLIS_DEMO_FAMILY", Path::new(&family.category)));
        let built = cargo("cargo", &args, &crate_dir, &envs, control, sink)?;
        let wasm = built
            .artifacts
            .iter()
            .flat_map(|a| a.filenames.iter())
            .find(|f| f.extension().is_some_and(|e| e == "wasm"))
            .cloned()
            .ok_or("o cargo não entregou o .wasm das demonstrações")?;
        let dir = out.join(&family.folder);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        run_tool(Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(dir.join("pkg")).arg(&wasm), control, sink, LineKind::Tool)?;
        let (js, wasm_file) = cache_web_page(&dir, "aylis_demos")?;
        let preload = web_preload(&js, &wasm_file);
        let html = format!(
            r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Aylis — {category}</title>{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: var(--bg, #f3f4f6); color: #555; font: 14px system-ui, sans-serif; }}
    html.dark, html.dark body {{ background: var(--bg, #1e1f24); color: #9aa0ad; }}
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
    /* O skeleton até o componente desenhar: o mesmo do `WebView` com `skeleton` (a barra e o
       bloco, nas mesmas medidas e no mesmo tom), para a troca do canvas para o `<iframe>` não
       aparecer; aqui com um brilho passando (só CSS). */
    #carregando {{ position: fixed; inset: 0; z-index: 1; box-sizing: border-box; padding: clamp(8px, 8vmin, 24px); display: flex; flex-direction: column; gap: 14px; --osso: rgba(17,24,39,.07); --luz: rgba(17,24,39,.13); }}
    html.dark #carregando {{ --osso: rgba(230,232,239,.07); --luz: rgba(230,232,239,.13); }}
    #carregando b, #carregando i {{ display: block; background: linear-gradient(100deg, var(--osso) 30%, var(--luz) 50%, var(--osso) 70%); background-size: 200% 100%; animation: brilho 1.4s linear infinite; }}
    #carregando b {{ width: 45%; height: 14px; border-radius: 7px; }}
    #carregando i {{ flex: 1; border-radius: 10px; }}
    @keyframes brilho {{ from {{ background-position: 100% 0; }} to {{ background-position: -100% 0; }} }}
    @media (prefers-reduced-motion: reduce) {{ #carregando b, #carregando i {{ animation: none; }} }}
  </style>
  <script>
    // O tema e o fundo da página em volta (`bg`), antes do wasm chegar; com `fill=1` (o
    // componente como parte da página, o lingote do topo), o fundo da página.
    const q = new URLSearchParams(location.search);
    if (q.get("theme") !== "light") document.documentElement.classList.add("dark");
    const bg = q.get("bg");
    if (/^[0-9a-fA-F]{{6}}$/.test(bg || "")) document.documentElement.style.setProperty("--bg", '#' + bg);
    if (q.get("fill") === "1") document.documentElement.classList.add("fill");
  </script>
</head>
<body>
  <!-- Gerado pelo aylis-tool demos: a família {category} de componentes de verdade. -->
  <div id="carregando" role="progressbar" aria-label="Carregando"><b></b><i></i></div>
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    wasm.aylis_demo_start();
    // Sai depois do primeiro quadro do componente (antes, ficaria um instante só o fundo).
    requestAnimationFrame(() => requestAnimationFrame(() => document.getElementById("carregando").remove()));
    {sw}
  </script>
</body>
</html>
"#,
            category = xml_escape(&family.category),
            sw = REGISTER_SERVICE_WORKER,
        );
        let index = dir.join("index.html");
        std::fs::write(&index, html).map_err(|e| e.to_string())?;
        sink(Event::Line(format!("{} ({} de wasm)", dir.display(), size(&dir.join("pkg").join(&wasm_file))), LineKind::Tool));
        pages.push(index);
    }
    Ok(pages)
}

/// O service worker das páginas web: o `.js` e o `.wasm` (com o hash do conteúdo no nome)
/// saem do cache do navegador, sem perguntar ao servidor; o resto (o `index.html`, pequeno)
/// pergunta primeiro e cai no cache sem rede. Uma publicação nova muda o `index.html`, que
/// aponta para os nomes novos: só eles são baixados. Cada pasta (a página, a `ide/`) tem o
/// seu cache.
///
/// A página, o `.js` e o `.wasm` entram no cache já na instalação (`@FILES@`): a primeira
/// visita carrega tudo antes de o service worker existir, e sem isso a página nunca ia para o
/// cache (sem servidor, o F5 dava `ERR_FAILED`). O cache antigo só sai depois de o novo estar
/// completo, e a navegação acha a página guardada com query (`?class=Button`), com o
/// `index.html` no fim ou sem a barra final.
const SERVICE_WORKER: &str = r#"// Gerado pelo Aylis: guarda a página no navegador para abrir rápido (e sem rede).
const SCOPE = self.registration.scope;
const PREFIX = "aylis:" + SCOPE + ":";
const CACHE = PREFIX + "@VERSION@";
// A página (a pasta, com a barra no fim) e o que ela carrega antes de desenhar.
const PRECACHE = ["./", @FILES@];
// Com o hash no nome: o conteúdo nunca muda.
const IMMUTABLE = /-[0-9a-f]{10}\.(js|wasm)$/;

// A resposta sem a marca de redirecionamento: o navegador recusa uma resposta redirecionada
// para uma navegação (o ERR_FAILED).
async function clean(response) {
  if (!response.redirected) return response;
  return new Response(await response.blob(), { status: response.status, statusText: response.statusText, headers: response.headers });
}

// A chave de uma navegação: sem a query e, na página da pasta, sem o `index.html`.
function pageKey(url) {
  const key = new URL(url.href);
  key.search = "";
  key.hash = "";
  if (key.pathname.endsWith("/index.html")) key.pathname = key.pathname.slice(0, -"index.html".length);
  return key.href;
}

self.addEventListener("install", (event) => {
  // Sem rede (ou com um arquivo faltando) a instalação falha e o service worker anterior,
  // com o cache dele, continua valendo.
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    for (const file of PRECACHE) {
      const url = new URL(file, SCOPE).href;
      const response = await fetch(new Request(url, { cache: "reload" }));
      if (!response.ok) throw new Error(url + ": " + response.status);
      await cache.put(url, await clean(response));
    }
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    for (const key of await caches.keys()) {
      if (!key.startsWith(PREFIX) || key === CACHE) continue;
      // O que a página baixou depois (fontes, imagens, outras páginas) passa para o cache
      // novo, para continuar abrindo sem rede; o `.js` e o `.wasm` antigos não servem mais.
      const old = await caches.open(key);
      for (const request of await old.keys()) {
        if (IMMUTABLE.test(new URL(request.url).pathname) || (await cache.match(request))) continue;
        const response = await old.match(request);
        if (response) await cache.put(request, response);
      }
      await caches.delete(key);
    }
    await self.clients.claim();
  })());
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== location.origin) return;
  const navigate = request.mode === "navigate";
  const key = navigate ? pageKey(url) : request;
  event.respondWith((async () => {
    const cache = await caches.open(CACHE);
    if (IMMUTABLE.test(url.pathname)) {
      const hit = await cache.match(request);
      if (hit) return hit;
    }
    try {
      const response = await fetch(request);
      if (response.ok && response.type === "basic") {
        const copy = await clean(response.clone());
        event.waitUntil(cache.put(key, copy));
      }
      return response;
    } catch (error) {
      // Sem rede: a cópia guardada (deste cache ou, na troca de versão, de outro).
      const hit = (await cache.match(key)) || (await caches.match(key)) || (await caches.match(request, { ignoreSearch: true }));
      if (hit) return hit;
      // `/ide` sem a barra: o servidor redirecionaria para `/ide/`; sem ele, quem redireciona
      // é aqui, se a pasta estiver guardada.
      if (navigate && !url.pathname.endsWith("/") && !url.pathname.split("/").pop().includes(".")) {
        const folder = new URL(url.href);
        folder.pathname += "/";
        if (await caches.match(pageKey(folder))) return Response.redirect(folder.href, 302);
      }
      throw error;
    }
  })());
});

// Web Push (o componente PushNotifications): a mensagem vira uma linha para a página
// ("message\tid\ttítulo\ttexto\tdados JSON"). Com a página na frente, quem decide mostrar é
// ela; senão, a notificação aparece aqui (o navegador exige).
const field = (text) => String(text ?? "").replace(/[\t\r\n]/g, " ");
function pushLine(payload) {
  let p = {};
  try { p = JSON.parse(payload); } catch (_) { p = { body: payload }; }
  if (typeof p !== "object" || p === null) p = { body: String(payload) };
  const n = p.notification || {};
  const data = p.data && typeof p.data === "object" ? p.data : {};
  return [field(p.id), field(p.title ?? n.title), field(p.body ?? n.body), JSON.stringify(data)].join("\t");
}

self.addEventListener("push", (event) => {
  const line = pushLine(event.data ? event.data.text() : "");
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    for (const w of windows) w.postMessage({ aylis_push: "message\t" + line });
    if (windows.some((w) => w.focused || w.visibilityState === "visible")) return;
    const [, title, body] = line.split("\t");
    await self.registration.showNotification(title || self.registration.scope, { body, data: { aylis_push: line } });
  })());
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const line = (event.notification.data && event.notification.data.aylis_push) || "";
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    if (windows.length) {
      const w = windows[0];
      w.postMessage({ aylis_push: "opened\t" + line });
      if ("focus" in w) await w.focus();
    } else {
      await self.clients.openWindow(self.registration.scope + "?aylis_push=" + encodeURIComponent(line));
    }
  })());
});
"#;

/// Deixa a página web rápida de abrir de novo: põe o hash do conteúdo no nome do `.js` e do
/// `.wasm` (só mudam de nome quando mudam), apaga os de publicações anteriores e grava o
/// `sw.js` ([`SERVICE_WORKER`]). Devolve os nomes novos (em `pkg/`).
fn cache_web_page(out: &Path, package: &str) -> Result<(String, String), String> {
    use sha2::{Digest, Sha256};
    let pkg = out.join("pkg");
    let (js, wasm) = (pkg.join(format!("{package}.js")), pkg.join(format!("{package}_bg.wasm")));
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(&wasm).map_err(|e| format!("{}: {e}", wasm.display()))?);
    hasher.update(std::fs::read(&js).map_err(|e| format!("{}: {e}", js.display()))?);
    let hash: String = hasher.finalize().iter().take(5).map(|b| format!("{b:02x}")).collect();
    let (js_name, wasm_name) = (format!("{package}-{hash}.js"), format!("{package}_bg-{hash}.wasm"));
    if let Ok(entries) = std::fs::read_dir(&pkg) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let old = (name.starts_with(&format!("{package}-")) && name.ends_with(".js")) || (name.starts_with(&format!("{package}_bg-")) && name.ends_with(".wasm"));
            if old {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    std::fs::rename(&js, pkg.join(&js_name)).map_err(|e| e.to_string())?;
    std::fs::rename(&wasm, pkg.join(&wasm_name)).map_err(|e| e.to_string())?;
    std::fs::write(out.join("sw.js"), service_worker(&hash, &js_name, &wasm_name)).map_err(|e| e.to_string())?;
    Ok((js_name, wasm_name))
}

/// O texto do `sw.js` desta publicação: a versão do cache e o que entra nele na instalação.
fn service_worker(hash: &str, js: &str, wasm: &str) -> String {
    SERVICE_WORKER.replace("@VERSION@", hash).replace("@FILES@", &format!("\"./pkg/{js}\", \"./pkg/{wasm}\""))
}

/// O ícone da aba do navegador e o da tela inicial do celular ([`crate::icons::web`]).
const WEB_ICON_LINKS: &str = "\n  <link rel=\"icon\" href=\"favicon.ico\" sizes=\"any\">\n  <link rel=\"icon\" type=\"image/png\" href=\"icon.png\">\n  <link rel=\"apple-touch-icon\" href=\"icon-192.png\">";

/// As linhas do `<head>` que começam a baixar o `.js` e o `.wasm` junto com a página.
fn web_preload(js: &str, wasm: &str) -> String {
    format!("\n  <link rel=\"modulepreload\" href=\"./pkg/{js}\">\n  <link rel=\"preload\" href=\"./pkg/{wasm}\" as=\"fetch\" type=\"application/wasm\" crossorigin>")
}

/// Liga o service worker (só em https ou no localhost; fora deles, o navegador ignora).
pub(crate) const REGISTER_SERVICE_WORKER: &str = r#"if ("serviceWorker" in navigator) navigator.serviceWorker.register("sw.js").catch(() => {});"#;

// ---------------------------------------------------------------------------
// iOS

fn ios(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    if !cfg!(target_os = "macos") {
        return Err("o app de iOS só é gerado num Mac (o Xcode é obrigatório)".into());
    }
    let store = options.ios_store || options.ios_upload;
    let device = options.ios_device || store;
    if store && (options.unsigned || options.debug) {
        return Err("o app da App Store é sempre assinado e de release (sem --no-sign nem --debug)".into());
    }
    let push = aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "PushNotifications");
    let domains = project.publish.ios.domains()?;
    // O iPhone: o certificado e o perfil antes de compilar (sem eles, não adianta esperar). Com
    // `--no-sign` (`unsigned`), o `.ipa` sai sem a assinatura da Apple, para outra ferramenta
    // assinar com o Apple ID de quem instala (o Sideloadly; a máquina macOS do GitHub, que não
    // tem o certificado de ninguém).
    let unsigned = device && options.unsigned;
    let signing = if device && !unsigned {
        let s = crate::ios_device::signing(&project.identifier(), options.ios_udid.as_deref().filter(|_| !store), push, store)?;
        if !domains.is_empty() && !s.profile.associated_domains {
            return Err(format!("o perfil {} não tem a capacidade Associated Domains, que os domínios associados do projeto pedem: ligue-a no identificador do app, no site da Apple, e baixe o perfil de novo", s.profile.name));
        }
        sink(Event::Line(format!("Assinatura: {} · perfil {} (vence em {})", s.identity.name, s.profile.name, s.profile.expires), LineKind::Tool));
        Some(s)
    } else {
        None
    };
    // O que a loja recusaria, conferido antes de compilar.
    let toolchain = if store {
        if project.publish.icon.is_empty() {
            return Err("a App Store exige o ícone do app: escolha um em Projeto → Publicar".into());
        }
        crate::app_store::versions(aylis_build::version_core(project.version()), options.ios_build.as_deref())?;
        Some(crate::app_store::Toolchain::installed()?)
    } else {
        None
    };
    let key = if options.ios_upload { Some(crate::app_store::Key::configured()?) } else { None };
    let triple = if device {
        "aarch64-apple-ios"
    } else if std::env::consts::ARCH == "aarch64" {
        "aarch64-apple-ios-sim"
    } else {
        "x86_64-apple-ios"
    };
    sink(Event::Step(format!("Compilando para iOS ({triple})…")));
    let package = project.bin_name();
    let libraries = ios_libraries(project, triple, control, sink)?;
    let minimum = if libraries.is_some() { crate::ios_libs::MINIMUM_IOS } else { crate::ios_device::MINIMUM_IOS };
    let mut args = vec![if libraries.is_some() { "rustc" } else { "build" }, "--bin", package.as_str(), "--target", triple];
    if !options.debug {
        args.push("--release");
    }
    if let Some(l) = &libraries {
        args.push("--");
        args.extend(l.link.iter().map(String::as_str));
    }
    let built = cargo("cargo", &args, &project.code_dir(), &[("IPHONEOS_DEPLOYMENT_TARGET", Path::new(minimum))], control, sink)?;
    let bin = built.artifacts.iter().find_map(|a| a.executable.clone()).ok_or("o cargo não informou o executável")?;
    let app = out.join(format!("{}.app", file_name(project.app_name())));
    // Sem restos de uma publicação anterior (a assinatura cobre tudo o que está no `.app`).
    let _ = std::fs::remove_dir_all(&app);
    std::fs::create_dir_all(&app).map_err(|e| e.to_string())?;
    std::fs::copy(&bin, app.join(&package)).map_err(|e| e.to_string())?;
    if let Some(l) = &libraries {
        crate::ios_libs::add_bundles(&app, l)?;
    }
    let icon = !project.publish.icon.is_empty();
    let mut plist = ios_info_plist(project, &package, device, icon, push, minimum)?;
    if let Some(toolchain) = &toolchain {
        plist = store_plist(&plist, aylis_build::version_core(project.version()), options.ios_build.as_deref(), toolchain)?;
        std::fs::write(app.join(crate::app_store::PRIVACY_FILE), crate::app_store::privacy_manifest(&project.dir())?).map_err(|e| e.to_string())?;
    }
    std::fs::write(app.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    // O ícone: o catálogo do Xcode, compilado pelo `actool` para dentro do `.app` (o
    // `Assets.car`). Falhando, o app sai com o ícone padrão, e não sem app.
    if icon {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        let assets = out.join("Assets.xcassets");
        crate::icons::ios(&icon, &assets)?;
        let mut actool = Command::new("xcrun");
        actool
            .arg("actool")
            .arg(&assets)
            .arg("--compile")
            .arg(&app)
            .args(["--platform", if device { "iphoneos" } else { "iphonesimulator" }])
            .args(["--minimum-deployment-target", minimum, "--app-icon", "AppIcon", "--target-device", "iphone", "--target-device", "ipad"])
            .arg("--output-partial-info-plist")
            .arg(out.join("actool-info.plist"));
        if let Err(e) = run_tool(&mut actool, control, sink, LineKind::Tool) {
            if store {
                return Err(format!("o ícone não foi compilado ({e}), e a App Store recusa o app sem ele"));
            }
            sink(Event::Line(format!("o ícone não foi compilado ({e}); o app fica com o ícone padrão"), LineKind::Tool));
        }
    }
    if unsigned {
        // Só a assinatura "ad hoc" (o selo do conteúdo): quem instala troca pela dele, com os
        // direitos do perfil dele.
        run_tool(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app), control, sink, LineKind::Tool)?;
        let ipa = out.join(format!("{}.ipa", file_name(project.app_name())));
        crate::ios_device::write_ipa(&app, &package, &ipa)?;
        sink(Event::Line(format!("{} ({}; sem a assinatura da Apple: assine e instale com o Sideloadly e um Apple ID)", ipa.display(), size(&ipa)), LineKind::Tool));
        return Ok(Published { main: ipa, dir: out.to_path_buf() });
    }
    let Some(signing) = signing else {
        // O simulador aceita assinatura "ad hoc". O push (o `PushNotifications`): o direito
        // `aps-environment`, sem o qual o iOS recusa o registro.
        let mut sign = Command::new("codesign");
        sign.args(["--force", "--sign", "-"]);
        if push {
            let entitlements = out.join("entitlements.plist");
            std::fs::write(&entitlements, IOS_PUSH_ENTITLEMENTS).map_err(|e| e.to_string())?;
            sign.arg("--entitlements").arg(&entitlements);
        }
        run_tool(sign.arg(&app), control, sink, LineKind::Tool)?;
        sink(Event::Line(format!("{} (para o simulador; para o iPhone, publique com --device)", app.display()), LineKind::Tool));
        return Ok(Published { main: app, dir: out.to_path_buf() });
    };
    // O iPhone: o perfil dentro do `.app`, os direitos tirados dele e o certificado da máquina.
    sink(Event::Step(if store { "Assinando para a App Store…" } else { "Assinando para o iPhone…" }.into()));
    std::fs::copy(&signing.profile.path, app.join("embedded.mobileprovision")).map_err(|e| e.to_string())?;
    let entitlements = out.join("entitlements.plist");
    std::fs::write(&entitlements, crate::ios_device::entitlements(&signing.profile, &project.identifier(), push, &domains)).map_err(|e| e.to_string())?;
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--timestamp=none", "--generate-entitlement-der", "--sign", &signing.identity.sha1]).arg("--entitlements").arg(&entitlements).arg(&app);
    run_tool(&mut sign, control, sink, LineKind::Tool)?;
    let ipa = out.join(format!("{}.ipa", file_name(project.app_name())));
    crate::ios_device::write_ipa(&app, &package, &ipa)?;
    sink(Event::Line(format!("{} ({})", ipa.display(), size(&ipa)), LineKind::Tool));
    if let Some(key) = key {
        sink(Event::Step("Enviando ao App Store Connect…".into()));
        crate::app_store::upload(&ipa, &key, control, sink)?;
        sink(Event::Line("enviado: a Apple processa e o app aparece no TestFlight do App Store Connect; a revisão da loja se pede lá".into(), LineKind::Tool));
    }
    Ok(Published { main: if store { ipa } else { app }, dir: out.to_path_buf() })
}

/// As bibliotecas do ML Kit que os forms pedem ([`crate::ios_libs`]), com os argumentos do ligador já
/// no formato do rustc; `None`: nenhuma, ou o simulador sem ML Kit.
fn ios_libraries(project: &Project, triple: &str, control: &Control, sink: Sink) -> Result<Option<crate::ios_libs::Prepared>, String> {
    let forms = project.dir().join("forms");
    let roots = crate::ios_libs::roots(&aylis_build::used_classes(&forms), &component_enums(&forms, "MlKitOcr", "script"));
    if roots.is_empty() {
        return Ok(None);
    }
    let Some(sdk) = crate::ios_libs::Sdk::of(triple)? else {
        sink(Event::Line("⚠ o ML Kit do Google não tem versão para o simulador neste Mac (processador da Apple): o app sai sem ele, e esses componentes respondem com erro; num iPhone (--device), funcionam".into(), LineKind::Tool));
        return Ok(None);
    };
    let root = crate::shared_target_dir().join("ios-libs");
    let mut prepared = crate::ios_libs::prepare(&roots, &sdk, &root, control, &mut |text| sink(Event::Step(text)))?;
    prepared.link = prepared.link.iter().flat_map(|a| ["-C".to_string(), format!("link-arg={a}")]).collect();
    Ok(Some(prepared))
}

/// O `Info.plist` de loja: o do iPhone, com o número da compilação e os dados do Xcode.
fn store_plist(plist: &str, version: &str, build: Option<&str>, toolchain: &crate::app_store::Toolchain) -> Result<String, String> {
    let (version, build) = crate::app_store::versions(version, build)?;
    let key = |build: &str| format!("<key>CFBundleVersion</key><string>{build}</string>");
    let end = plist.rfind("</dict>").ok_or("o Info.plist sem o fim")?;
    Ok(format!("{}{}{}", &plist[..end], toolchain.plist(), &plist[end..]).replace(&key(&version), &key(&build)))
}

/// O `Info.plist` do app de iOS: o simulador ou o iPhone (`device`), com o ícone do catálogo,
/// as orientações, as permissões e o push. O `CADisableMinimumFrameDurationOnPhone` libera os
/// 120 Hz: sem ele, o iPhone segura todo app em 60, mesmo na tela que vai além.
///
/// Os modos em segundo plano saem do que os forms usam: a chamada (`SystemCall`, ou o
/// `WakeAppAction` por um `PushTrigger`) pede o `voip` e o `audio`, e o `MediaSession`, o `audio`
/// (o som continua com a tela bloqueada). As chaves próprias do projeto
/// (`publish.ios.info_plist`) entram no fim.
fn ios_info_plist(project: &Project, package: &str, device: bool, icon: bool, push: bool, minimum: &str) -> Result<String, String> {
    let forms = project.dir().join("forms");
    let classes = aylis_build::used_classes(&forms);
    let uses = |name: &str| classes.iter().any(|c| c == name);
    let mut extra = ios_orientation_plist(project.orientation(), &form_orientations(project));
    extra += &ios_usage_plist(&device_needs(&forms), uses("SaveDialog"));
    let ios = &project.publish.ios;
    if !ios.local_network_usage.trim().is_empty() {
        extra += &format!("  <key>NSLocalNetworkUsageDescription</key><string>{}</string>\n", xml_escape(ios.local_network_usage.trim()));
    }
    let calls = uses("SystemCall") || (uses("PushTrigger") && uses("WakeAppAction"));
    let mut modes: Vec<String> = Vec::new();
    for (wanted, mode) in [(push, "remote-notification"), (calls, "voip"), (calls || uses("MediaSession"), "audio")] {
        if wanted {
            modes.push(mode.into());
        }
    }
    for own in ios.info_plist.get("UIBackgroundModes").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()) {
        if !modes.iter().any(|m| m == own) {
            modes.push(own.into());
        }
    }
    if !modes.is_empty() {
        let modes: String = modes.iter().map(|m| format!("<string>{}</string>", xml_escape(m))).collect();
        extra += &format!("  <key>UIBackgroundModes</key><array>{modes}</array>\n");
    }
    // Os direitos do projeto (`publish.copyright`), como no `.exe`.
    if !project.publish.copyright.trim().is_empty() {
        extra += &format!("  <key>NSHumanReadableCopyright</key><string>{}</string>\n", xml_escape(project.publish.copyright.trim()));
    }
    if icon {
        extra += "  <key>CFBundleIconName</key><string>AppIcon</string>\n  <key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconName</key><string>AppIcon</string></dict></dict>\n  <key>CFBundleIcons~ipad</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconName</key><string>AppIcon</string></dict></dict>\n";
    }
    let mut plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{package}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleSupportedPlatforms</key><array><string>{platform}</string></array>
  <key>MinimumOSVersion</key><string>{minimum}</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>CADisableMinimumFrameDurationOnPhone</key><true/>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
{extra}</dict>
</plist>
"#,
        id = project.identifier(),
        name = xml_escape(project.app_name()),
        // O iOS aceita só números na versão (a beta vai como a parte de antes do `-`).
        version = aylis_build::version_core(project.version()),
        platform = if device { "iPhoneOS" } else { "iPhoneSimulator" },
    );
    let mut own = String::new();
    for (key, value) in ios.info_plist.iter().filter(|(k, _)| *k != "UIBackgroundModes") {
        if key.trim().is_empty() || plist.contains(&format!("<key>{}</key>", xml_escape(key))) {
            return Err(format!("publish.ios.info_plist: a chave '{key}' já é escrita pelo Aylis (veja as Opções do projeto e o componente Permissions)"));
        }
        own += &format!("  <key>{}</key>{}\n", xml_escape(key), plist_xml(value).ok_or_else(|| format!("publish.ios.info_plist: '{key}' não tem valor"))?);
    }
    if let Some(end) = plist.rfind("</dict>") {
        plist.insert_str(end, &own);
    }
    Ok(plist)
}

/// Um valor JSON no XML do `Info.plist`; o nulo não existe lá.
fn plist_xml(value: &serde_json::Value) -> Option<String> {
    use serde_json::Value;
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => if *b { "<true/>" } else { "<false/>" }.into(),
        Value::Number(n) if n.is_f64() => format!("<real>{n}</real>"),
        Value::Number(n) => format!("<integer>{n}</integer>"),
        Value::String(s) => format!("<string>{}</string>", xml_escape(s)),
        Value::Array(items) => format!("<array>{}</array>", items.iter().map(plist_xml).collect::<Option<String>>()?),
        Value::Object(map) => {
            let items = map.iter().map(|(k, v)| Some(format!("<key>{}</key>{}", xml_escape(k), plist_xml(v)?))).collect::<Option<String>>()?;
            format!("<dict>{items}</dict>")
        }
    })
}

/// Os direitos do app de iOS com o `PushNotifications` (o APNs de desenvolvimento).
const IOS_PUSH_ENTITLEMENTS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>aps-environment</key><string>development</string>
</dict>
</plist>
"#;

// ---------------------------------------------------------------------------

/// Tamanho de um arquivo para mostrar (`3,4 MB`).
pub fn size(path: &Path) -> String {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) as f64;
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / 1024.0 / 1024.0).replace('.', ",")
    } else {
        format!("{:.0} KB", bytes / 1024.0)
    }
}

/// Algum form do projeto liga o traçado de raios do 3D (`"ray_traced": true`).
pub fn uses_ray_tracing(project: &Project) -> bool {
    project.forms.iter().any(|f| {
        std::fs::read_to_string(project.dir().join(&f.file)).is_ok_and(|text| {
            let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            compact.contains("\"ray_traced\":true")
        })
    })
}

/// O compilador DXC (`dxcompiler.dll` e, se estiver junto, o `dxil.dll`) que o traçado de
/// raios do 3D precisa no Direct3D 12: o de `AYLIS_DXC`, o do Vulkan SDK ou o do Windows SDK
/// (o mais novo), na mesma ordem em que o 3D procura.
pub fn dxc_files() -> Vec<PathBuf> {
    const FILE: &str = "dxcompiler.dll";
    let env = std::env::var_os("AYLIS_DXC").map(PathBuf::from);
    let tools = crate::dap::tools_dir().map(|d| d.join("dxc/bin/x64").join(FILE));
    let vulkan = std::env::var_os("VULKAN_SDK").map(|d| PathBuf::from(d).join("Bin").join(FILE));
    let kits = std::env::var_os("ProgramFiles(x86)").and_then(|p| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(PathBuf::from(p).join("Windows Kits/10/bin")).ok()?.flatten().map(|e| e.path().join("x64").join(FILE)).filter(|p| p.is_file()).collect();
        found.sort();
        found.pop()
    });
    let Some(dxc) = [env, tools, vulkan, kits].into_iter().flatten().find(|p| p.is_file()) else { return Vec::new() };
    let dxil = dxc.with_file_name("dxil.dll");
    if dxil.is_file() { vec![dxc, dxil] } else { vec![dxc] }
}

/// O pacote do Linux do app (`crate::app_linux`, no formato de `publish.linux.installer`), com
/// a linha de como instalar nas mensagens.
fn linux_package(project: &Project, files: &[(String, PathBuf)], main: &str, out: &Path, sink: Sink) -> Result<PathBuf, String> {
    use aylis_project::LinuxInstaller;
    let kind = project.publish.linux.kind();
    let what = match kind {
        LinuxInstaller::Deb => ".deb",
        LinuxInstaller::Rpm => ".rpm",
        LinuxInstaller::AppImage => "AppImage",
        LinuxInstaller::Flatpak => "Flatpak",
    };
    sink(Event::Step(format!("Montando o pacote {what}…")));
    let package = crate::app_linux::build(project, files, main, out)?;
    let file = package.file_name().unwrap_or_default().to_string_lossy().to_string();
    let how = match kind {
        LinuxInstaller::Deb => format!("instale com: sudo apt install ./{file}"),
        LinuxInstaller::Rpm => format!("instale com: sudo dnf install ./{file}"),
        LinuxInstaller::AppImage => format!("rode com: chmod +x {file} && ./{file}"),
        LinuxInstaller::Flatpak => format!("instale com: flatpak install --user {file}"),
    };
    sink(Event::Line(format!("{} ({}; {how})", package.display(), size(&package)), LineKind::Tool));
    // O AppImage se atualiza pelo `Updater` (o arquivo inteiro): o manifesto ao lado dele.
    if kind == LinuxInstaller::AppImage && aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "Updater") {
        let manifest = write_update_manifest(project, &package, &[], None)?;
        sink(Event::Line(format!("{} (suba junto com o AppImage)", manifest.display()), LineKind::Tool));
    }
    Ok(package)
}

/// Publicar sem instalador no Linux, com `publish.linux.menu_shortcut`: o atalho no menu deste
/// usuário apontando para o executável publicado. Uma falha só avisa (o app já foi publicado).
fn linux_menu_shortcut(project: &Project, exe: &Path, sink: Sink) {
    if !cfg!(target_os = "linux") || !project.publish.linux.menu_shortcut {
        return;
    }
    match crate::app_linux::user_shortcut(project, exe) {
        Ok(path) => sink(Event::Line(format!("Atalho no menu: {}", path.display()), LineKind::Tool)),
        Err(e) => sink(Event::Line(format!("⚠ o atalho no menu não foi gravado: {e}"), LineKind::Tool)),
    }
}

/// O `+crt-static` (`publish.windows.static_crt`) com o Skia no Windows: o rust-skia não publica
/// o Skia já compilado com o runtime estático, então vale o pacote do Aylis
/// ([`crate::skia_static`]), instalado aqui na primeira vez. Se ele não vier, a saída é compilar o
/// Skia do código-fonte ([`static_crt_renderer`]).
fn static_crt_skia(project: &Project, control: &Control, sink: Sink) -> Result<(), String> {
    use aylis_project::render::{Platform, RenderChoice};
    use crate::skia_static::PACKAGE;
    if !cfg!(all(windows, target_arch = "x86_64")) || !project.publish.windows.static_crt || project.render().get(Platform::Windows) == RenderChoice::D2d || crate::toolpacks::installed_dir(PACKAGE).is_some() {
        return Ok(());
    }
    sink(Event::Step("Instalando o Skia com o runtime do Visual C++ dentro…".into()));
    env::install_package(PACKAGE, control, sink).or_else(|e| {
        control.check()?;
        static_crt_renderer(project).map_err(|need| format!("{need}\n(o pacote {PACKAGE} não foi instalado: {e})"))
    })
}

/// Sem o Skia estático pronto, o `skia-bindings` compila o Skia do código-fonte, o que pede o LLVM e
/// demora. Sem o LLVM, a publicação para antes de compilar, com o motivo e o que fazer; o Direct2D
/// não tem isso.
pub fn static_crt_renderer(project: &Project) -> Result<(), String> {
    use aylis_project::render::{Platform, RenderChoice};
    if !cfg!(windows) || !project.publish.windows.static_crt || project.render().get(Platform::Windows) == RenderChoice::D2d {
        return Ok(());
    }
    let llvm = std::env::var_os("LIBCLANG_PATH").map(PathBuf::from).into_iter().chain([PathBuf::from("C:/Program Files/LLVM/bin")]).any(|d| d.join("clang-cl.exe").is_file() || d.join("libclang.dll").is_file());
    if llvm {
        return Ok(());
    }
    Err("o runtime do Visual C++ dentro do .exe (Projeto → Windows) com o Skia obriga a compilar o Skia do código-fonte, \
         porque não há o Skia pronto com o runtime estático, e isso pede o LLVM (clang-cl), que não foi achado. \
         Use o Direct2D no Windows (Projeto → Opções → Renderizador), instale o LLVM (demora na primeira compilação) \
         ou desligue a opção."
        .into())
}

/// O pacote de ferramenta com o runtime de versão fixa do WebView2 (o `.cab` da Microsoft,
/// x64), com versão e SHA-256 fixos no `resources/packages.lock.json`.
pub const WEBVIEW2_FIXED_PACKAGE: &str = "webview2-fixed";

/// Com `publish.windows.webview2 = fixed`, o runtime de versão fixa do WebView2 na pasta
/// `WebView2` ao lado do executável (o pacote [`WEBVIEW2_FIXED_PACKAGE`], instalado na primeira
/// vez); o app aponta o WebView2 para ela ao abrir. Devolve a pasta, que os instaladores levam
/// inteira. Com o do Windows (o padrão), nada.
fn webview2_fixed_runtime(project: &Project, dir: &Path, control: &Control, sink: Sink) -> Result<Option<PathBuf>, String> {
    if !cfg!(windows) || project.publish.windows.webview2_runtime() != aylis_project::WebView2Runtime::Fixed {
        return Ok(None);
    }
    let runtime = match crate::toolpacks::installed_dir(WEBVIEW2_FIXED_PACKAGE) {
        Some(found) => found,
        // O pacote entra no manifesto com o SHA-256 fixado; até lá, quem quer a versão fixa
        // extrai o `.cab` da Microsoft na pasta ao lado do executável.
        None if crate::toolpacks::Manifest::embedded().package(WEBVIEW2_FIXED_PACKAGE).is_none() => {
            return Err(format!(
                "o runtime de versão fixa do WebView2 ainda não está nos pacotes de ferramentas desta versão do Aylis. Use o do Windows \
                 (Projeto → Windows → WebView2) ou extraia o .cab da Microsoft (expand <arquivo.cab> -F:* <pasta>) na pasta {} ao lado do executável: o app usa a que estiver lá.",
                aylis_project::WEBVIEW2_FIXED_DIR
            ));
        }
        None => {
            sink(Event::Step("Instalando o runtime de versão fixa do WebView2…".into()));
            env::install_package(WEBVIEW2_FIXED_PACKAGE, control, sink)?;
            crate::toolpacks::installed_dir(WEBVIEW2_FIXED_PACKAGE).ok_or("o runtime de versão fixa do WebView2 não ficou instalado")?
        }
    };
    if !runtime.join("msedgewebview2.exe").is_file() {
        return Err(format!("o pacote {WEBVIEW2_FIXED_PACKAGE} não tem o msedgewebview2.exe ({})", runtime.display()));
    }
    let dest = dir.join(aylis_project::WEBVIEW2_FIXED_DIR);
    let _ = std::fs::remove_dir_all(&dest);
    crate::copy_dir(&runtime, &dest)?;
    sink(Event::Line(
        format!("O runtime de versão fixa do WebView2 ao lado do executável ({}): o app usa este, e atualizá-lo é republicar.", aylis_project::WEBVIEW2_FIXED_DIR),
        LineKind::Tool,
    ));
    Ok(Some(dest))
}

/// No Windows, o runtime do Visual C++ ao lado do executável: sem ele, o app não abre numa
/// máquina que não tem o Visual Studio nem o redistribuível (testado num Windows limpo em 20/11).
/// Com `publish.windows.static_crt`, o runtime já vai dentro do `.exe` e nada é copiado.
fn visual_cpp_runtime(project: &Project, dir: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    visual_cpp_runtime_for(project, dir, if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }, sink)
}

/// O [`visual_cpp_runtime`] da arquitetura `arch` (`x64`, `arm64`: o Windows ARM64).
fn visual_cpp_runtime_for(project: &Project, dir: &Path, arch: &str, sink: Sink) -> Result<Vec<PathBuf>, String> {
    if project.publish.windows.static_crt {
        sink(Event::Line("O runtime do Visual C++ vai dentro do executável (+crt-static): nenhuma DLL ao lado.".into(), LineKind::Tool));
        return Ok(Vec::new());
    }
    let copied = crate::vcruntime::copy_beside_for(dir, arch)?;
    if copied.is_empty() {
        sink(Event::Line(
            format!("O runtime do Visual C++ ({}) não foi achado: o app só abre onde o redistribuível do Visual C++ estiver instalado.", crate::vcruntime::DLLS.join(", ")),
            LineKind::Tool,
        ));
    } else {
        sink(Event::Line(format!("O runtime do Visual C++ ao lado do executável ({})", crate::vcruntime::DLLS.join(", ")), LineKind::Tool));
    }
    Ok(copied)
}

/// No Windows, com o traçado de raios ligado em algum form: o DXC vai ao lado do
/// executável (sem ele, o app desenha o 3D sem raios). Devolve os arquivos copiados.
fn ray_tracing_dlls(project: &Project, dir: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    if !cfg!(windows) || !uses_ray_tracing(project) {
        return Ok(Vec::new());
    }
    let files = dxc_files();
    if files.is_empty() {
        sink(Event::Line("Traçado de raios: o compilador DXC (dxcompiler.dll) não foi achado; o app publicado desenha o 3D sem raios. Instale o Vulkan SDK ou o Windows SDK, ou aponte AYLIS_DXC para ele.".into(), LineKind::Tool));
        return Ok(Vec::new());
    }
    let mut copied = Vec::new();
    for f in files {
        let dest = dir.join(f.file_name().unwrap_or_default());
        std::fs::copy(&f, &dest).map_err(|e| format!("{}: {e}", f.display()))?;
        sink(Event::Line(format!("{} (traçado de raios, {})", dest.display(), size(&dest)), LineKind::Tool));
        copied.push(dest);
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O valor de uma propriedade em todos os forms, também no componente dentro de outro.
    #[test]
    fn a_property_is_read_from_all_the_forms() {
        let dir = std::env::temp_dir().join(format!("aylis-forms-enums-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.json"), r#"{"root":{"class":"Form","children":[{"class":"Panel","children":[{"class":"MlKitProvider","models":"play_services"}]}]}}"#).unwrap();
        std::fs::write(dir.join("sub/b.json"), r#"{"root":{"class":"Form","children":[{"class":"MlKitProvider"},{"class":"Edit","models":"x"}]}}"#).unwrap();
        assert_eq!(component_enums(&dir, "MlKitProvider", "models"), ["play_services"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Os modelos das bibliotecas entram no APK já montado, sem compressão (o Android os abre direto).
    #[test]
    fn the_models_go_into_the_apk_uncompressed() {
        let dir = std::env::temp_dir().join(format!("aylis-apk-assets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let apk = dir.join("app.apk");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&apk).unwrap());
        zip.start_file("classes.dex", zip::write::SimpleFileOptions::default()).unwrap();
        zip.finish().unwrap();
        let assets = dir.join("assets/pose");
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::write(assets.join("m.tflite"), [7u8; 4096]).unwrap();
        std::fs::write(assets.join("m.json"), [b' '; 4096]).unwrap();
        add_assets(&apk, &dir.join("assets")).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&apk).unwrap()).unwrap();
        assert!(zip.by_name("classes.dex").is_ok());
        assert_eq!(zip.by_name("assets/pose/m.tflite").unwrap().compression(), zip::CompressionMethod::Stored);
        assert_eq!(zip.by_name("assets/pose/m.json").unwrap().compression(), zip::CompressionMethod::Deflated);
        drop(zip);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn android_abis_come_from_the_publish_then_the_project() {
        let base = std::env::temp_dir().join(format!("aylis_abis_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Abis").unwrap();
        let mut options = Options::new(Target::Android);
        let names = |p: &Project, o: &Options| android_abis(p, o).map(|v| v.iter().map(|(a, _)| *a).collect::<Vec<_>>());
        assert_eq!(names(&project, &options).unwrap(), ["arm64-v8a", "x86_64"]);
        project.publish.android.abis = vec!["arm64-v8a".into(), "armeabi-v7a".into()];
        assert_eq!(names(&project, &options).unwrap(), ["arm64-v8a", "armeabi-v7a"]);
        options.abis = vec!["x86_64".into()];
        assert_eq!(names(&project, &options).unwrap(), ["x86_64"], "o publicar (o Executar: a do aparelho) manda");
        options.abis = vec!["mips".into()];
        assert!(names(&project, &options).unwrap_err().contains("armeabi-v7a"), "a mensagem diz as aceitas");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Sem servidor, a página abria nos primeiros F5 e depois dava `ERR_FAILED` (conferência de
    /// 08/11): ela nunca ia para o cache. Agora entra na instalação, e o cache antigo só sai na
    /// ativação, com o novo pronto.
    #[test]
    fn the_service_worker_keeps_the_page_for_offline_use() {
        let sw = service_worker("0123456789", "app-0123456789.js", "app_bg-0123456789.wasm");
        assert!(!sw.contains('@'), "nada sem substituir: {sw}");
        assert!(sw.contains(r#"const PRECACHE = ["./", "./pkg/app-0123456789.js", "./pkg/app_bg-0123456789.wasm"];"#));
        let install = &sw[sw.find("\"install\"").unwrap()..sw.find("\"activate\"").unwrap()];
        assert!(install.contains("event.waitUntil") && install.contains("cache.put") && !install.contains("caches.delete"), "a instalação guarda e não apaga");
        assert!(sw[sw.find("\"activate\"").unwrap()..].contains("caches.delete"), "o antigo sai na ativação");
        // A navegação acha a página com query, com `index.html` e sem a barra final.
        assert!(sw.contains("key.search = \"\"") && sw.contains("/index.html") && sw.contains("Response.redirect"));
        assert!(sw.contains("response.redirected"), "resposta redirecionada não serve para navegação");
        // O JavaScript tem de ser válido (com o Node instalado).
        let file = std::env::temp_dir().join(format!("aylis_sw_{}.js", std::process::id()));
        std::fs::write(&file, &sw).unwrap();
        if let Ok(out) = Command::new("node").arg("--check").arg(&file).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        }
        let _ = std::fs::remove_file(&file);
    }

    /// A orientação do projeto (14/11) no manifesto do Android, com cada valor; `any` (ou vazio)
    /// sai sem o atributo.
    #[test]
    fn the_project_orientation_goes_to_the_android_manifest() {
        let base = std::env::temp_dir().join(format!("aylis_orientation_android_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Gira").unwrap();
        for (value, attribute) in [
            ("", None),
            ("any", None),
            ("portrait", Some("portrait")),
            ("landscape", Some("landscape")),
            ("sensor_portrait", Some("sensorPortrait")),
            ("sensor_landscape", Some("sensorLandscape")),
        ] {
            project.orientation = value.into();
            let manifest = android_manifest_preview(&project).unwrap();
            match attribute {
                Some(a) => assert!(manifest.contains(&format!("android:screenOrientation=\"{a}\"")), "{value}: {manifest}"),
                None => assert!(!manifest.contains("screenOrientation"), "{value}: {manifest}"),
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `targetSdk` sem escolha é o 36 (o que a Play Store exige desde 31/08/2026); o projeto
    /// ainda escolhe outro, e o `minSdk` fica no 26.
    #[test]
    fn the_android_manifest_targets_sdk_36_by_default() {
        let base = std::env::temp_dir().join(format!("aylis_target_sdk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Alvo").unwrap();
        assert_eq!(ANDROID_TARGET_SDK, 36);
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains(r#"<uses-sdk android:minSdkVersion="26" android:targetSdkVersion="36" />"#), "{manifest}");
        assert!(manifest.contains(r#"android:enableOnBackInvokedCallback="true""#), "{manifest}");
        project.publish.android.target_sdk = 32;
        project.publish.android.min_sdk = 28;
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains(r#"<uses-sdk android:minSdkVersion="28" android:targetSdkVersion="32" />"#), "{manifest}");
        assert!(!manifest.contains("enableOnBackInvokedCallback"), "{manifest}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A cor da janela inicial: o tema do app só entra com uma cor escolhida, e a que falta
    /// (a do claro ou a do escuro) é a outra.
    #[test]
    fn the_first_window_takes_the_project_colors() {
        let base = std::env::temp_dir().join(format!("aylis_window_color_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Cor").unwrap();
        let read = |file: &str| std::fs::read_to_string(base.join("w/res").join(file)).unwrap();
        assert!(!android_window_theme(&project, &base.join("w")).unwrap());
        assert!(android_manifest_preview(&project).unwrap().contains("Theme.DeviceDefault.NoActionBar\""));
        project.publish.android.window_color = "#F4F6FA".into();
        project.publish.android.window_color_dark = "#101418".into();
        assert!(android_window_theme(&project, &base.join("w")).unwrap());
        assert!(android_manifest_preview(&project).unwrap().contains("android:theme=\"@style/AylisTheme\""));
        assert!(read("values/aylis_window.xml").contains("#F4F6FA") && read("values-night/aylis_window.xml").contains("#101418"));
        assert!(!read("values/aylis_theme.xml").contains("Splash") && read("values-v31/aylis_theme.xml").contains("windowSplashScreenBackground"));
        project.publish.android.window_color_dark.clear();
        project.publish.android.fullscreen = true;
        android_window_theme(&project, &base.join("w")).unwrap();
        assert!(read("values-night/aylis_window.xml").contains("#F4F6FA") && read("values/aylis_theme.xml").contains("NoActionBar.Fullscreen"));
        project.publish.android.window_color = "azul".into();
        assert!(android_manifest_preview(&project).unwrap_err().contains("#RRGGBB"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `Info.plist` do iPhone tem o que a instalação num aparelho confere (a plataforma, a
    /// versão mínima, a família) e o ícone do catálogo; o do simulador diz o simulador.
    #[test]
    fn the_ios_plist_of_the_device_and_of_the_simulator() {
        let dir = std::env::temp_dir().join(format!("aylis-ios-plist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = aylis_project::create_at(&dir, "Meu App").unwrap();
        let device = crate::ios_device::parse_plist(&ios_info_plist(&project, "meu_app", true, true, false, crate::ios_device::MINIMUM_IOS).unwrap()).unwrap();
        assert_eq!(device["CFBundleExecutable"], "meu_app");
        assert_eq!(device["CFBundleIdentifier"], project.identifier().as_str());
        assert_eq!(device["CFBundleSupportedPlatforms"][0], "iPhoneOS");
        assert_eq!(device["MinimumOSVersion"], crate::ios_device::MINIMUM_IOS);
        assert_eq!(device["UIDeviceFamily"], serde_json::json!([1, 2]));
        assert_eq!(device["CADisableMinimumFrameDurationOnPhone"], true, "sem ela, o iPhone de 120 Hz fica em 60");
        assert_eq!(device["CFBundleIcons"]["CFBundlePrimaryIcon"]["CFBundleIconName"], "AppIcon");
        let sim = crate::ios_device::parse_plist(&ios_info_plist(&project, "meu_app", false, false, true, crate::ios_libs::MINIMUM_IOS).unwrap()).unwrap();
        assert_eq!(sim["CFBundleSupportedPlatforms"][0], "iPhoneSimulator");
        assert!(sim.get("CFBundleIconName").is_none());
        assert_eq!(sim["UIBackgroundModes"][0], "remote-notification");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O texto da rede local, as chaves próprias e os modos em segundo plano dos componentes.
    #[test]
    fn the_info_plist_takes_the_local_network_and_the_projects_own_keys() {
        let dir = std::env::temp_dir().join(format!("aylis-ios-own-plist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut project = aylis_project::create_at(&dir, "Meu App").unwrap();
        let plist = |p: &Project, push| ios_info_plist(p, "meu_app", true, false, push, "14.0").map(|t| crate::ios_device::parse_plist(&t).unwrap());
        let plain = plist(&project, false).unwrap();
        assert!(plain.get("NSLocalNetworkUsageDescription").is_none() && plain.get("UIBackgroundModes").is_none());

        let options = r#"{"local_network_usage": "Acha a impressora & o caixa", "info_plist": {"NSBonjourServices": ["_ipp._tcp"], "UIStatusBarHidden": true, "Limite": 3, "Dados": {"a": 1.5}, "UIBackgroundModes": ["location", "voip"]}}"#;
        project.publish.ios = serde_json::from_str(options).unwrap();
        std::fs::create_dir_all(dir.join("forms")).unwrap();
        std::fs::write(dir.join("forms/frmChamada.json"), r#"{"aylis": 1, "root": {"class": "Form", "name": "frmChamada", "children": [{"class": "SystemCall", "name": "call"}]}}"#).unwrap();
        let own = plist(&project, true).unwrap();
        assert_eq!(own["NSLocalNetworkUsageDescription"], "Acha a impressora & o caixa");
        assert_eq!(own["NSBonjourServices"], serde_json::json!(["_ipp._tcp"]));
        assert_eq!((&own["UIStatusBarHidden"], &own["Dados"]["a"]), (&serde_json::json!(true), &serde_json::json!(1.5)));
        assert_eq!(own["UIBackgroundModes"], serde_json::json!(["remote-notification", "voip", "audio", "location"]));

        project.publish.ios.info_plist.insert("CFBundleIdentifier".into(), "outro".into());
        assert!(plist(&project, false).unwrap_err().contains("CFBundleIdentifier"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O `Info.plist` de loja troca só o número da compilação e ganha os dados do Xcode.
    #[test]
    fn the_store_plist_has_the_build_and_the_xcode() {
        let dir = std::env::temp_dir().join(format!("aylis-store-plist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut project = aylis_project::create_at(&dir, "Meu App").unwrap();
        project.publish.version = "1.2.0".into();
        let toolchain = crate::app_store::Toolchain { sdk: "26.2".into(), sdk_build: "23C52".into(), xcode: "26.3".into(), xcode_build: "17C529".into(), macos_build: "24G90".into() };
        let text = store_plist(&ios_info_plist(&project, "meu_app", true, true, false, crate::ios_device::MINIMUM_IOS).unwrap(), aylis_build::version_core(project.version()), Some("7"), &toolchain).unwrap();
        let plist = crate::ios_device::parse_plist(&text).unwrap();
        assert_eq!(plist["CFBundleShortVersionString"], "1.2.0");
        assert_eq!(plist["CFBundleVersion"], "7");
        assert_eq!(plist["DTSDKName"], "iphoneos26.2");
        assert_eq!(plist["CFBundleSupportedPlatforms"][0], "iPhoneOS");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O `Info.plist` do iOS: as orientações do projeto e as dos forms com orientação própria
    /// (o iOS só gira para as declaradas), no iPhone e no iPad.
    #[test]
    fn the_project_and_form_orientations_go_to_the_ios_plist() {
        use aylis_core::ScreenOrientation as O;
        let keys = |plist: &str, key: &str| -> Vec<String> {
            let start = plist.find(&format!("<key>{key}</key><array>")).unwrap_or_else(|| panic!("sem {key}: {plist}")) + key.len() + 18;
            let end = start + plist[start..].find("</array>").unwrap();
            plist[start..end].split("</string>").filter_map(|s| s.strip_prefix("<string>UIInterfaceOrientation")).map(str::to_string).collect()
        };
        let phone = |p: &str| keys(p, "UISupportedInterfaceOrientations");
        let pad = |p: &str| keys(p, "UISupportedInterfaceOrientations~ipad");
        let plist = ios_orientation_plist(O::Any, &[]);
        assert_eq!(phone(&plist), ["Portrait", "LandscapeLeft", "LandscapeRight"]);
        assert_eq!(pad(&plist), ["Portrait", "PortraitUpsideDown", "LandscapeLeft", "LandscapeRight"]);
        assert!(!plist.contains("UIRequiresFullScreen"), "com todas, o iPad divide a tela");
        let plist = ios_orientation_plist(O::Portrait, &[]);
        assert_eq!((phone(&plist), pad(&plist)), (vec!["Portrait".to_string()], vec!["Portrait".to_string()]));
        assert!(plist.contains("<key>UIRequiresFullScreen</key><true/>"));
        assert_eq!(phone(&ios_orientation_plist(O::Landscape, &[])), ["LandscapeRight"]);
        assert_eq!(phone(&ios_orientation_plist(O::SensorPortrait, &[])), ["Portrait", "PortraitUpsideDown"]);
        assert_eq!(phone(&ios_orientation_plist(O::SensorLandscape, &[])), ["LandscapeLeft", "LandscapeRight"]);
        // Um app em pé com um form deitado: o do projeto primeiro, o do form junto.
        assert_eq!(phone(&ios_orientation_plist(O::Portrait, &[O::SensorLandscape])), ["Portrait", "LandscapeLeft", "LandscapeRight"]);

        // As orientações próprias vêm dos forms (o `project` não conta).
        let base = std::env::temp_dir().join(format!("aylis_orientation_ios_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Video").unwrap();
        project.add_form("frmVideo", "Vídeo").unwrap();
        let entry = project.forms.iter().find(|f| f.name == "frmVideo").unwrap().file.clone();
        std::fs::write(project.file(&entry), r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmVideo", "orientation": "sensor_landscape" } }"#).unwrap();
        assert_eq!(form_orientations(&project), [O::SensorLandscape]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O pacote com hífen (o RTSPlayer, item 24): o Android carrega a biblioteca que o cargo
    /// gravou, `librtsplayer_app.so`, e não `librtsplayer-app.so`.
    #[test]
    fn the_android_manifest_loads_the_library_with_an_underscore() {
        let base = std::env::temp_dir().join(format!("aylis_hyphen_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "RTSPlayer").unwrap();
        let cargo = project.code_dir().join("Cargo.toml");
        let old = format!("name = \"{}\"", project.package_name());
        std::fs::write(&cargo, std::fs::read_to_string(&cargo).unwrap().replace(&old, "name = \"rtsplayer-app\"")).unwrap();
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains("android:name=\"android.app.lib_name\" android:value=\"rtsplayer_app\""), "{manifest}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn device_components_declare_permissions_and_usage_texts() {
        let base = std::env::temp_dir().join(format!("aylis_device_needs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Fotos").unwrap();
        let dir = project.dir().join("forms");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("principal.json"),
            r#"{ "root": { "class": "Form", "children": [
                { "class": "Permissions", "permissions": ["camera", "location"], "reasons": [{ "permission": "camera", "reason": "Para a foto & o perfil" }] },
                { "class": "CameraView" } ] } }"#,
        )
        .unwrap();
        std::fs::write(dir.join("sub/outro.json"), r#"{ "root": { "class": "Biometrics", "reason": "Entrar no app" } }"#).unwrap();
        let needs = device_needs(&dir);
        project.publish.android.permissions = vec!["CALL_PHONE".into(), "android.permission.CAMERA".into()];
        project.publish.android.deep_links = vec!["https://loja.com/pedido".into(), "fotos://".into()];
        project.orientation = "portrait".into();
        std::fs::create_dir_all(project.dir().join("android")).unwrap();
        std::fs::write(project.file(ANDROID_MANIFEST_EXTRA), r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"><queries><package android:name="com.whatsapp" /></queries><application><meta-data android:name="x" android:value="1" /></application></manifest>"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("CALL_PHONE") && manifest.contains("screenOrientation=\"portrait\""), "{manifest}");
        assert!(manifest.contains("android:host=\"loja.com\"") && manifest.contains("android:scheme=\"fotos\"") && manifest.contains("autoVerify"));
        // Um `UrlScheme` ligado vira mais um prefixo que abre o app (o mesmo dos `deep_links`
        // não repete).
        std::fs::write(dir.join("links.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "UrlScheme", "scheme": "pedidos", "active": true }, { "class": "UrlScheme", "scheme": "fotos", "active": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("android:scheme=\"pedidos\""), "{manifest}");
        assert_eq!(manifest.matches("android:scheme=\"fotos\"").count(), 1, "{manifest}");
        assert!(manifest.contains("<queries>") && manifest.contains("android:name=\"x\""), "o XML a mais entra");
        assert!(merge_manifest_extra(&manifest, "<manifest><queries>").is_err(), "XML quebrado dá erro");
        // Os atributos do `<application>`: um novo e um no lugar do gerado, só nele.
        let extra = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"><application android:usesCleartextTraffic="true" android:label="A &gt; B" /></manifest>"#;
        let changed = merge_manifest_extra(&manifest, extra).unwrap();
        let doc = roxmltree::Document::parse(&changed).unwrap();
        let app = doc.descendants().find(|n| n.has_tag_name("application")).unwrap();
        let value = |name: &str| app.attribute(("http://schemas.android.com/apk/res/android", name));
        assert_eq!((value("usesCleartextTraffic"), value("label"), value("hasCode")), (Some("true"), Some("A > B"), Some("true")), "{changed}");
        assert_eq!(merge_manifest_extra(&changed, extra).unwrap(), changed, "de novo, nada muda");
        assert!(merge_manifest_extra(&manifest, r#"<manifest><application usesCleartextTraffic="true" /></manifest>"#).unwrap_err().contains("android:"));
        assert_eq!(manifest.matches("android.permission.CAMERA").count(), 1, "sem repetir: {manifest}");
        assert!(manifest.contains("ACCESS_FINE_LOCATION") && manifest.contains("ACCESS_COARSE_LOCATION"));
        assert!(manifest.contains("USE_BIOMETRIC"));
        assert!(manifest.contains("android.hardware.camera.any"));
        // O link (e o toque no ícone) chega ao app aberto; sem AppLink, sem SEND.
        assert!(manifest.contains("launchMode=\"singleTask\"") && !manifest.contains("action.SEND"));
        // O provedor dos arquivos (a imagem copiada) vai sempre, fechado; com o on_shared, o app
        // entra na lista de compartilhar.
        std::fs::write(dir.join("links.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "AppLink", "name": "lnk", "on_shared": "recebido" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Files") && manifest.contains("android:authorities=\"dev.aylis.fotos.aylis.files\""), "{manifest}");
        assert!(manifest.contains("action.SEND\"") && manifest.contains("action.SEND_MULTIPLE"));
        // O BackgroundService: o serviço do tipo, as permissões e o boot (keep_alive).
        std::fs::write(dir.join("servico.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "BackgroundService", "name": "svc", "kind": "location", "keep_alive": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Background") && manifest.contains("foregroundServiceType=\"location\""), "{manifest}");
        assert!(manifest.contains("FOREGROUND_SERVICE_LOCATION") && manifest.contains("RECEIVE_BOOT_COMPLETED") && manifest.contains("AylisActivity$Boot"));
        // O Phone de app de telefone e a notificação de tela cheia.
        std::fs::write(dir.join("fone.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "Phone", "name": "fone", "dialer_app": true }, { "class": "Notification", "name": "n", "full_screen": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Calls") && manifest.contains("android.intent.action.DIAL") && manifest.contains("READ_CALL_LOG"), "{manifest}");
        assert!(manifest.contains("USE_FULL_SCREEN_INTENT") && manifest.contains("CALL_PHONE"));
        // O push do FCM: o receiver das mensagens, a permissão do c2dm e o Play Services visível.
        assert!(!manifest.contains("AylisActivity$Push"));
        std::fs::write(dir.join("push.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "PushNotifications", "name": "push" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Push") && manifest.contains("com.google.android.c2dm.intent.RECEIVE") && manifest.contains("c2dm.permission.SEND"), "{manifest}");
        assert!(manifest.contains("com.google.android.c2dm.permission.RECEIVE") && manifest.contains("<package android:name=\"com.google.android.gms\" />"));
        assert!(manifest.contains("POST_NOTIFICATIONS"));
        // As ações: o receiver dos botões e a tela cheia do WakeAppAction.
        assert!(!manifest.contains("AylisActivity$Actions"));
        std::fs::write(dir.join("acoes.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "PushTrigger", "name": "t" }, { "class": "WakeAppAction", "name": "w" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Actions") && manifest.contains("android.permission.VIBRATE"), "{manifest}");
        let plist = ios_usage_plist(&needs, true);
        assert!(plist.contains("<key>NSCameraUsageDescription</key><string>Para a foto &amp; o perfil</string>"), "{plist}");
        assert!(plist.contains("NSLocationWhenInUseUsageDescription"), "sem texto: um genérico");
        assert!(plist.contains("<key>NSFaceIDUsageDescription</key><string>Entrar no app</string>"));
        assert!(plist.contains("UIFileSharingEnabled"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `PictureInPicture` num form (numa subpasta também) marca a activity com o
    /// `supportsPictureInPicture`; sem ele, a activity fica sem. O `configChanges` tem o tamanho
    /// e o layout da tela (a activity não reinicia ao entrar nem ao sair da janela pequena).
    #[test]
    fn picture_in_picture_goes_to_the_manifest() {
        let base = std::env::temp_dir().join(format!("aylis_pip_manifest_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Video").unwrap();
        let dir = project.dir().join("forms");
        let manifest = android_manifest(&project, "video", false).unwrap();
        assert!(!manifest.contains("supportsPictureInPicture"), "{manifest}");
        let changes = manifest.split("android:configChanges=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or_default().to_string();
        for needed in ["screenSize", "smallestScreenSize", "screenLayout", "orientation"] {
            assert!(changes.split('|').any(|c| c == needed), "falta {needed} no configChanges: {changes}");
        }
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/chamada.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "PictureInPicture", "name": "pip", "auto_enter": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "video", false).unwrap();
        let activity = manifest.split("<activity").nth(1).and_then(|r| r.split('>').next()).unwrap_or_default().to_string();
        assert!(activity.contains("android:supportsPictureInPicture=\"true\""), "{manifest}");
        roxmltree::Document::parse(&manifest).expect("XML válido");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `SystemCall` num form (numa subpasta também) declara o `ConnectionService` que só o
    /// Telecom liga, o receiver dos botões da chamada e as permissões (a conta autogerenciada e a
    /// notificação em tela cheia); sem ele, nada disso.
    #[test]
    fn system_call_goes_to_the_manifest() {
        let base = std::env::temp_dir().join(format!("aylis_system_call_manifest_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Conversa").unwrap();
        let dir = project.dir().join("forms");
        let manifest = android_manifest(&project, "conversa", false).unwrap();
        assert!(!manifest.contains("CallService") && !manifest.contains("MANAGE_OWN_CALLS"), "{manifest}");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/chamada.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "SystemCall", "name": "call", "account_label": "Conversa" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "conversa", false).unwrap();
        let doc = roxmltree::Document::parse(&manifest).expect("XML válido");
        let android = "http://schemas.android.com/apk/res/android";
        let service = doc
            .descendants()
            .find(|n| n.has_tag_name("service") && n.attribute((android, "name")) == Some("dev.aylis.AylisActivity$CallService"))
            .expect("o ConnectionService no manifesto");
        assert_eq!(service.attribute((android, "permission")), Some("android.permission.BIND_TELECOM_CONNECTION_SERVICE"));
        assert_eq!(service.attribute((android, "exported")), Some("true"));
        assert!(service.descendants().any(|n| n.has_tag_name("action") && n.attribute((android, "name")) == Some("android.telecom.ConnectionService")));
        let receiver = doc
            .descendants()
            .find(|n| n.has_tag_name("receiver") && n.attribute((android, "name")) == Some("dev.aylis.AylisActivity$CallActions"))
            .expect("o receiver dos botões da chamada");
        assert_eq!(receiver.attribute((android, "exported")), Some("false"));
        let required = android_required_permissions(&project);
        for permission in ["MANAGE_OWN_CALLS", "POST_NOTIFICATIONS", "USE_FULL_SCREEN_INTENT", "VIBRATE"] {
            assert!(manifest.contains(&format!("android.permission.{permission}")), "falta {permission}: {manifest}");
            assert!(required.iter().any(|(p, _)| *p == format!("android.permission.{permission}")), "{required:?}");
        }
        // O modo discador (o `Calls`) é outra coisa: o SystemCall não o declara.
        assert!(!manifest.contains("AylisActivity$Calls\""), "{manifest}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `BackgroundService` no manifesto: os tipos de todos os forms juntos (`kind` com `|` ou
    /// a lista), a permissão de cada tipo, o `specialUse` com o motivo na propriedade do
    /// serviço, e o tipo desconhecido recusado. O push ganha o aviso da troca do token.
    #[test]
    fn the_camera_recording_asks_for_the_microphone_unless_turned_off() {
        let base = std::env::temp_dir().join(format!("aylis_camera_mic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Camera").unwrap();
        let form = project.dir().join("forms").join("principal.json");
        let mic = |project: &Project| android_required_permissions(project).iter().any(|(n, _)| n == "android.permission.RECORD_AUDIO");
        // `record_audio` ligado por padrão, fora do form gravado.
        std::fs::write(&form, r#"{ "root": { "class": "Form", "children": [ { "class": "CameraView", "name": "cam" } ] } }"#).unwrap();
        assert!(mic(&project));
        std::fs::write(&form, r#"{ "root": { "class": "Form", "children": [ { "class": "CameraView", "name": "cam", "record_audio": false } ] } }"#).unwrap();
        assert!(!mic(&project));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn background_service_types_go_to_the_manifest() {
        let base = std::env::temp_dir().join(format!("aylis_fgs_types_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "Chat").unwrap();
        let dir = project.dir().join("forms");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("principal.json"),
            r#"{ "root": { "class": "Form", "children": [
                { "class": "BackgroundService", "name": "conexao", "kind": "specialUse", "special_use_reason": "Conexão própria do chat & chamadas", "keep_alive": true },
                { "class": "PushNotifications", "name": "push" } ] } }"#,
        )
        .unwrap();
        std::fs::write(dir.join("sub/chamada.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "BackgroundService", "name": "chamada", "kind": ["phoneCall", "microphone", "camera"] } ] } }"#).unwrap();
        let needs = background_service(&dir).unwrap();
        assert_eq!(needs.kinds, ["specialUse", "phoneCall", "microphone", "camera"]);
        assert!(needs.keep_alive);
        let manifest = android_manifest(&project, "chat", false).unwrap();
        assert!(manifest.contains("foregroundServiceType=\"specialUse|phoneCall|microphone|camera\""), "{manifest}");
        for permission in ["FOREGROUND_SERVICE_SPECIAL_USE", "FOREGROUND_SERVICE_PHONE_CALL", "FOREGROUND_SERVICE_MICROPHONE", "FOREGROUND_SERVICE_CAMERA", "RECEIVE_BOOT_COMPLETED"] {
            assert!(manifest.contains(&format!("android.permission.{permission}\"")), "falta {permission}: {manifest}");
        }
        assert!(!manifest.contains("FOREGROUND_SERVICE_DATA_SYNC"), "o specialUse não cai mais no dataSync: {manifest}");
        assert!(
            manifest.contains("<property android:name=\"android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE\" android:value=\"Conexão própria do chat &amp; chamadas\" />"),
            "{manifest}"
        );
        // O token trocado pelo Play Services chega ao receiver do push.
        assert!(manifest.contains("com.google.android.c2dm.intent.REGISTRATION"), "{manifest}");
        // Um texto com `|`, sem tipo (o padrão) e o tipo que não existe.
        std::fs::write(dir.join("sub/chamada.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "BackgroundService", "name": "chamada", "kind": "phoneCall|microphone" }, { "class": "BackgroundService", "name": "sinc" } ] } }"#).unwrap();
        assert_eq!(background_service(&dir).unwrap().kinds, ["specialUse", "phoneCall", "microphone", "dataSync"]);
        std::fs::write(dir.join("sub/chamada.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "BackgroundService", "name": "chamada", "kind": "phoneCall|telepatia" } ] } }"#).unwrap();
        let e = android_manifest(&project, "chat", false).unwrap_err();
        assert!(e.contains("telepatia") && e.contains("phoneCall"), "{e}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Um `.aar` de teste: o `classes.jar` (vazio), um `.jar` em `libs/`, as `.so` de duas
    /// arquiteturas e um recurso.
    fn fake_aar(path: &Path, classes_jar: &[u8]) {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [
            ("AndroidManifest.xml", b"<manifest/>".as_slice()),
            ("classes.jar", classes_jar),
            ("libs/extra.jar", b"PK".as_slice()),
            ("jni/arm64-v8a/libnativo.so", b"ELF-arm64".as_slice()),
            ("jni/x86/libnativo.so", b"ELF-x86".as_slice()),
            ("res/values/values.xml", b"<resources/>".as_slice()),
            ("../fora.jar", b"PK".as_slice()),
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    /// O código Java do app: as fontes de `android/java`, os `.jar` e os `.aar` de
    /// `android/libs` (o `classes.jar`, os `.jar` de `libs/` e as `.so` só das arquiteturas do
    /// APK; o recurso fica de fora com aviso, e o caminho com `..` é ignorado), as `.so` soltas
    /// de `android/libs/<abi>`; e a recusa em projeto não confiado.
    #[test]
    fn android_app_code_collects_sources_jars_and_aar_contents() {
        let base = std::env::temp_dir().join(format!("aylis_app_code_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (java, libs, work) = (base.join("android/java"), base.join("android/libs"), base.join("work"));
        std::fs::create_dir_all(java.join("com/exemplo")).unwrap();
        std::fs::create_dir_all(libs.join("x86_64")).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        let lines = std::cell::RefCell::new(Vec::new());
        let mut sink = |e: Event| {
            if let Event::Line(l, _) = e {
                lines.borrow_mut().push(l);
            }
        };
        // Sem nada: nem pergunta a confiança.
        let code = collect_app_code(&java, &libs, || panic!("sem código, sem perguntar"), &work, &["arm64-v8a"], &mut sink).unwrap();
        assert!(code.sources.is_empty() && code.jars.is_empty());
        std::fs::write(java.join("com/exemplo/Ponte.java"), "package com.exemplo; public class Ponte {}").unwrap();
        std::fs::write(libs.join("webrtc.jar"), b"PK").unwrap();
        std::fs::write(libs.join("x86_64/libsolta.so"), b"ELF").unwrap();
        fake_aar(&libs.join("telecom.aar"), b"PK");
        let e = collect_app_code(&java, &libs, || false, &work, &["arm64-v8a"], &mut sink).unwrap_err();
        assert!(e.contains("confiado"), "{e}");
        let code = collect_app_code(&java, &libs, || true, &work, &["arm64-v8a", "x86_64"], &mut sink).unwrap();
        assert_eq!(code.sources, [java.join("com/exemplo/Ponte.java")]);
        let names: Vec<String> = code.jars.iter().map(|j| j.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, ["webrtc.jar", "classes.jar", "libs_extra.jar"]);
        assert_eq!(std::fs::read(work.join("lib/arm64-v8a/libnativo.so")).unwrap(), b"ELF-arm64");
        assert!(!work.join("lib/x86").exists(), "só as arquiteturas do APK");
        assert_eq!(std::fs::read(work.join("lib/x86_64/libsolta.so")).unwrap(), b"ELF");
        assert!(!base.join("fora.jar").exists() && !work.join("fora.jar").exists());
        assert!(lines.borrow().iter().any(|l| l.contains("telecom.aar") && l.contains("res/")), "{:?}", lines.borrow());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `javac` e o `d8` de verdade: a fonte do app usa uma classe de um `.jar` e outra de um
    /// `.aar`, e as três chegam ao `classes.dex` junto com a `AylisActivity` (o `FindClass` do
    /// JNI acha). Sem o SDK do Android ou o JDK, pula.
    #[test]
    fn app_java_and_libraries_reach_the_dex() {
        let Ok(tools) = android_tools() else {
            eprintln!("[aylis-skip] sem o SDK do Android ou o JDK: pulado");
            return;
        };
        let base = std::env::temp_dir().join(format!("aylis_app_dex_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (java, libs, work, lib_src) = (base.join("android/java"), base.join("android/libs"), base.join("work"), base.join("lib_src"));
        for d in [java.join("com/exemplo"), libs.clone(), work.clone(), lib_src.join("org/webrtc"), lib_src.join("androidx/telecom")] {
            std::fs::create_dir_all(d).unwrap();
        }
        // As duas bibliotecas, compiladas aqui: a do `.jar` e a do `.aar`.
        std::fs::write(lib_src.join("org/webrtc/PeerConnectionFactory.java"), "package org.webrtc; public class PeerConnectionFactory { public static int init() { return 1; } }").unwrap();
        std::fs::write(lib_src.join("androidx/telecom/CallsManager.java"), "package androidx.telecom; public class CallsManager { public static int calls() { return 2; } }").unwrap();
        let control = Control::default();
        let build_jar = |name: &str, source: &str, jar: &Path| {
            let out = lib_src.join(format!("out_{name}"));
            std::fs::create_dir_all(&out).unwrap();
            run_tool(Command::new(tools.java.join(exe("javac"))).args(["-source", "8", "-target", "8", "-nowarn", "-d"]).arg(&out).arg(lib_src.join(source)), &control, &mut |_| {}, LineKind::Tool).unwrap();
            run_tool(Command::new(tools.java.join(exe("jar"))).arg("--create").arg("--file").arg(jar).arg("-C").arg(&out).arg("."), &control, &mut |_| {}, LineKind::Tool).unwrap();
        };
        build_jar("webrtc", "org/webrtc/PeerConnectionFactory.java", &libs.join("libwebrtc.jar"));
        let telecom = lib_src.join("telecom.jar");
        build_jar("telecom", "androidx/telecom/CallsManager.java", &telecom);
        fake_aar(&libs.join("core-telecom.aar"), &std::fs::read(&telecom).unwrap());
        // A do aparelho: compila com ela, e ela não vai no APK.
        std::fs::create_dir_all(lib_src.join("com/fabricante")).unwrap();
        std::fs::write(lib_src.join("com/fabricante/Leitor.java"), "package com.fabricante; public class Leitor { public static int codigo() { return 3; } }").unwrap();
        let device = lib_src.join("leitor.jar");
        build_jar("leitor", "com/fabricante/Leitor.java", &device);
        std::fs::create_dir_all(base.join("android/libs-compile")).unwrap();
        fake_aar(&base.join("android/libs-compile/leitor.aar"), &std::fs::read(&device).unwrap());
        let compile_only: Vec<PathBuf> = compile_only_jars(&base.join("android/libs-compile"), &work).unwrap().into_iter().filter(|j| !j.ends_with("libs_extra.jar")).collect();
        assert_eq!(compile_only.len(), 1);
        // O `libs/extra.jar` do `.aar` de teste não é um jar de verdade: fora, para o `d8`.
        let code = collect_app_code(&java, &libs, || true, &work, &["x86_64"], &mut |_| {}).unwrap();
        let code = AndroidAppCode { jars: code.jars.into_iter().filter(|j| !j.ends_with("libs_extra.jar")).collect(), ..code };
        std::fs::write(
            java.join("com/exemplo/Ponte.java"),
            "package com.exemplo; public class Ponte { public static int start() { return org.webrtc.PeerConnectionFactory.init() + androidx.telecom.CallsManager.calls() + com.fabricante.Leitor.codigo(); } }",
        )
        .unwrap();
        let code = AndroidAppCode { sources: vec![java.join("com/exemplo/Ponte.java")], compile_only, ..code };
        android_activity_dex(&tools, &work, &code, None, &control, &mut |_| {}).unwrap();
        let dex: Vec<u8> = dex_files(&work.join("dex")).iter().flat_map(|n| std::fs::read(work.join("dex").join(n)).unwrap()).collect();
        let text = String::from_utf8_lossy(&dex);
        for class in ["Ldev/aylis/AylisActivity;", "Lcom/exemplo/Ponte;", "Lorg/webrtc/PeerConnectionFactory;", "Landroidx/telecom/CallsManager;"] {
            assert!(text.contains(class), "{class} não está no dex");
        }
        // O nome do fonte só vai com a classe compilada: a do aparelho é só citada.
        assert!(text.contains("Ponte.java") && !text.contains("Leitor.java"), "a biblioteca só de compilar não vai no dex");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `.wxs` com o WebView2 de versão fixa (as `CustomAction` do `icacls`) e a pasta `dados/`
    /// compila no `wix build` de verdade; sem o WiX na máquina, pula. Que a permissão é dada de
    /// fato só se confere instalando num Windows 10 (testes-em-dispositivos).
    #[test]
    fn the_msi_with_the_fixed_webview2_builds_with_wix() {
        let Some(wix) = wix() else {
            eprintln!("[aylis-skip] sem o WiX: pulado");
            return;
        };
        let base = std::env::temp_dir().join(format!("aylis_wix_build_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base.join("proj"), "Loja").unwrap();
        let app = base.join("Loja");
        std::fs::create_dir_all(app.join("dados")).unwrap();
        std::fs::create_dir_all(app.join(aylis_project::WEBVIEW2_FIXED_DIR)).unwrap();
        std::fs::write(app.join("Loja.exe"), b"MZ").unwrap();
        std::fs::write(app.join("dados").join("ajuda.exe"), b"MZ").unwrap();
        std::fs::write(app.join(aylis_project::WEBVIEW2_FIXED_DIR).join("msedgewebview2.exe"), b"MZ").unwrap();
        let exe = app.join("Loja.exe");
        let extra = beside_exe(&app, &exe).unwrap();
        let wxs = wix_source(&project, &exe, &extra);
        assert!(wxs.contains("icacls"), "o teste é do .wxs com o WebView2 fixo");
        let wxs_path = base.join("instalador.wxs");
        std::fs::write(&wxs_path, &wxs).unwrap();
        let msi = base.join("Loja.msi");
        let run = wix_command(&wix).unwrap().arg("build").arg(&wxs_path).arg("-arch").arg("x64").arg("-o").arg(&msi).output().unwrap();
        let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(run.status.success(), "{log}
{wxs}");
        assert!(msi.is_file(), "o .msi: {log}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `.msi` de um serviço registra, inicia, para e tira o serviço (o `ServiceInstall` e o
    /// `ServiceControl` do WiX, com o `--service` que o SCM chama), sem atalho no menu; compila
    /// no `wix build` de verdade (sem o WiX, só o texto). Instalar de fato pede administrador
    /// (testes-em-dispositivos).
    #[test]
    fn the_service_msi_registers_the_service() {
        let base = std::env::temp_dir().join(format!("aylis_wix_service_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create_kind(&base.join("proj"), "Coletor", aylis_project::ProjectKind::Service).unwrap();
        project.service.description = "Coleta as leituras & grava".into();
        let exe = base.join("coletor.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let wxs = wix_source(&project, &exe, &[]);
        let name = project.service_name();
        assert!(wxs.contains(&format!(r#"<ServiceInstall Id="AylisService" Name="{name}" DisplayName="Coletor" Description="Coleta as leituras &amp; grava" Type="ownProcess" Start="auto" ErrorControl="normal" Arguments="--service""#)), "{wxs}");
        assert!(wxs.contains(&format!(r#"<ServiceControl Id="AylisServiceControl" Name="{name}" Start="install" Stop="both" Remove="uninstall" Wait="yes" />"#)), "{wxs}");
        assert!(!wxs.contains("StartMenu") && !wxs.contains("<Shortcut"), "sem atalho: {wxs}");
        // Início manual: registra sem iniciar.
        project.service.start = aylis_project::ServiceStart::Manual;
        let manual = wix_source(&project, &exe, &[]);
        assert!(manual.contains(r#"Start="demand""#) && !manual.contains(r#"Start="install""#), "{manual}");
        project.service.start = aylis_project::ServiceStart::Auto;
        if let Some(wix) = wix() {
            // Com o runtime do Visual C++ ao lado (DLLs com versão, um componente cada: juntas no
            // do executável, o WiX recusava com o WIX0368).
            let extra = crate::vcruntime::copy_beside_for(&base, "x64").unwrap_or_default();
            let wxs = wix_source(&project, &exe, &extra);
            assert_eq!(wxs.matches("<Component Id=\"Extra").count(), extra.len(), "{wxs}");
            let wxs_path = base.join("instalador.wxs");
            std::fs::write(&wxs_path, &wxs).unwrap();
            let msi = base.join("Coletor.msi");
            let run = wix_command(&wix).unwrap().arg("build").arg(&wxs_path).arg("-arch").arg("x64").arg("-o").arg(&msi).output().unwrap();
            let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
            assert!(run.status.success(), "{log}\n{wxs}");
            assert!(msi.is_file(), "o .msi: {log}");
        } else {
            eprintln!("sem o WiX: só o texto do .wxs");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
