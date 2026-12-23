//! O app de iOS na App Store (e no TestFlight), direto do Mac: o que o pacote de loja tem a
//! mais que o do iPhone ligado, e o envio ao App Store Connect.
//!
//! `aylis-tool publish app.aylisproj --target ios --store` grava o `.ipa` de loja; com
//! `--upload`, também o envia. O envio só acontece pedido: publicar não manda nada para fora.
//!
//! - **A assinatura**: o certificado "Apple Distribution" e o perfil "App Store Connect" (sem
//!   aparelhos e sem depurador), escolhidos por [`crate::ios_device::signing`].
//! - **O `Info.plist`**: a loja recusa o app sem os dados do Xcode e do SDK que o Xcode
//!   escreveria ([`Toolchain::plist`]).
//! - **O manifesto de privacidade** ([`privacy_manifest`]): os motivos das APIs que a biblioteca
//!   padrão do Rust e o Aylis chamam. O app que coleta dados põe o dele na pasta do projeto.
//! - **O envio** pelo `altool` do Xcode, com uma chave da API do App Store Connect ([`Key`]).
//!   A chave (`AuthKey_<id>.p8`) fica na máquina, fora do projeto: o Aylis guarda só o caminho.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ios_device::setting;
use crate::process::{Control, Event, LineKind, Sink, run_lines};

/// O identificador da chave da API (App Store Connect → Usuários e acesso → Integrações).
pub const KEY_ID: &str = "asc_key_id";
/// O Issuer ID, da mesma página.
pub const ISSUER_ID: &str = "asc_issuer_id";
/// O arquivo da chave (`AuthKey_<id>.p8`). Vazio: as pastas em que o `altool` procura.
pub const KEY_FILE: &str = "asc_key_file";

/// O SDK do iOS mais antigo que a App Store aceita (desde 28/04/2026).
pub const MINIMUM_SDK: u32 = 26;

/// O manifesto de privacidade do app, na pasta do projeto, no lugar do padrão.
pub const PRIVACY_FILE: &str = "PrivacyInfo.xcprivacy";

/// O Xcode e o SDK desta máquina, como o `Info.plist` os diz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toolchain {
    pub sdk: String,
    pub sdk_build: String,
    pub xcode: String,
    pub xcode_build: String,
    /// A compilação do macOS.
    pub macos_build: String,
}

impl Toolchain {
    /// Pergunta ao Xcode escolhido (`xcode-select`).
    pub fn installed() -> Result<Self, String> {
        let ask = |program: &str, args: &[&str]| {
            crate::env::output(program, args)
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .ok_or_else(|| format!("{program} {} não respondeu: instale o Xcode, abra-o uma vez e escolha-o com xcode-select", args.join(" ")))
        };
        let (xcode, xcode_build) = parse_xcode_version(&ask("xcodebuild", &["-version"])?)?;
        let found = Self {
            sdk: ask("xcrun", &["--sdk", "iphoneos", "--show-sdk-version"])?,
            sdk_build: ask("xcrun", &["--sdk", "iphoneos", "--show-sdk-build-version"])?,
            xcode,
            xcode_build,
            macos_build: ask("sw_vers", &["-buildVersion"])?,
        };
        found.check()?;
        Ok(found)
    }

    /// A App Store aceita este SDK?
    fn check(&self) -> Result<(), String> {
        let major: u32 = self.sdk.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
        if major < MINIMUM_SDK {
            return Err(format!("a App Store exige o SDK do iOS {MINIMUM_SDK} ou mais novo, e o deste Mac é o {} (Xcode {}): atualize o Xcode", self.sdk, self.xcode));
        }
        Ok(())
    }

    /// As chaves que o Xcode escreveria no `Info.plist`.
    pub fn plist(&self) -> String {
        [
            ("BuildMachineOSBuild", self.macos_build.clone()),
            ("DTCompiler", "com.apple.compilers.llvm.clang.1_0".into()),
            ("DTPlatformName", "iphoneos".into()),
            ("DTPlatformVersion", self.sdk.clone()),
            ("DTPlatformBuild", self.sdk_build.clone()),
            ("DTSDKName", format!("iphoneos{}", self.sdk)),
            ("DTSDKBuild", self.sdk_build.clone()),
            ("DTXcode", xcode_number(&self.xcode)),
            ("DTXcodeBuild", self.xcode_build.clone()),
        ]
        .iter()
        .map(|(key, value)| format!("  <key>{key}</key><string>{value}</string>\n"))
        .collect()
    }
}

/// A saída do `xcodebuild -version`: `Xcode 26.3` e `Build version 17C529`.
pub fn parse_xcode_version(text: &str) -> Result<(String, String), String> {
    let find = |prefix: &str| text.lines().find_map(|l| l.trim().strip_prefix(prefix)).map(|v| v.trim().to_string());
    find("Xcode ").zip(find("Build version ")).ok_or_else(|| format!("não entendi a versão do Xcode: {}", text.trim()))
}

/// A versão do Xcode como o `DTXcode` a escreve: `26.4.1` → `2641`, `26.3` → `2630`.
pub fn xcode_number(version: &str) -> String {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    let (major, minor, patch) = (next(), next(), next());
    format!("{major:02}{minor}{patch}")
}

/// A versão e o número da compilação do `Info.plist` de loja. A Apple aceita de um a três
/// números em cada um, e cada envio da mesma versão precisa de um número de compilação novo
/// (`build`, o `--build`); sem ele, vale a própria versão.
pub fn versions(version: &str, build: Option<&str>) -> Result<(String, String), String> {
    let valid = |v: &str| (1..=3).contains(&v.split('.').count()) && v.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if !valid(version) {
        return Err(format!("a App Store aceita a versão com até três números (1.2.3), e a do projeto é {version}"));
    }
    let build = build.unwrap_or(version).trim();
    if !valid(build) {
        return Err(format!("o número da compilação ({build}) tem de ter de um a três números separados por ponto (--build 42)"));
    }
    Ok((version.to_string(), build.to_string()))
}

/// O manifesto de privacidade: o do projeto, se existe, ou o padrão. O padrão declara só os
/// motivos das APIs que o Rust e o Aylis usam, sem rastreamento nem coleta: o que o app coleta
/// só o autor dele sabe.
pub fn privacy_manifest(project_dir: &Path) -> Result<String, String> {
    let own = project_dir.join(PRIVACY_FILE);
    if !own.is_file() {
        return Ok(DEFAULT_PRIVACY.to_string());
    }
    let text = std::fs::read_to_string(&own).map_err(|e| format!("{}: {e}", own.display()))?;
    crate::ios_device::parse_plist(&text).map_err(|e| format!("{}: {e}", own.display()))?;
    Ok(text)
}

/// Datas de arquivos da própria pasta (C617.1), o relógio desde a partida para medir intervalos
/// (35F9.1), o espaço livre antes de gravar (E174.1) e as preferências do próprio app (CA92.1).
const DEFAULT_PRIVACY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>NSPrivacyTracking</key><false/>
  <key>NSPrivacyTrackingDomains</key><array/>
  <key>NSPrivacyCollectedDataTypes</key><array/>
  <key>NSPrivacyAccessedAPITypes</key>
  <array>
    <dict>
      <key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryFileTimestamp</string>
      <key>NSPrivacyAccessedAPITypeReasons</key><array><string>C617.1</string></array>
    </dict>
    <dict>
      <key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategorySystemBootTime</string>
      <key>NSPrivacyAccessedAPITypeReasons</key><array><string>35F9.1</string></array>
    </dict>
    <dict>
      <key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryDiskSpace</string>
      <key>NSPrivacyAccessedAPITypeReasons</key><array><string>E174.1</string></array>
    </dict>
    <dict>
      <key>NSPrivacyAccessedAPIType</key><string>NSPrivacyAccessedAPICategoryUserDefaults</string>
      <key>NSPrivacyAccessedAPITypeReasons</key><array><string>CA92.1</string></array>
    </dict>
  </array>
</dict>
</plist>
"#;

// ---------------------------------------------------------------------------
// O envio

/// A chave da API do App Store Connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: String,
    pub issuer: String,
    /// A pasta do `AuthKey_<id>.p8` (`None`: o `altool` procura nas dele).
    pub dir: Option<PathBuf>,
}

impl Key {
    /// A chave das Opções (`tools.json`) ou das variáveis `AYLIS_ASC_KEY_ID`,
    /// `AYLIS_ASC_ISSUER_ID` e `AYLIS_ASC_KEY_FILE`.
    pub fn configured() -> Result<Self, String> {
        Self::from_values(setting(KEY_ID, "AYLIS_ASC_KEY_ID"), setting(ISSUER_ID, "AYLIS_ASC_ISSUER_ID"), setting(KEY_FILE, "AYLIS_ASC_KEY_FILE"))
    }

    fn from_values(id: Option<String>, issuer: Option<String>, file: Option<String>) -> Result<Self, String> {
        let (Some(id), Some(issuer)) = (id, issuer) else {
            return Err("para enviar, falta a chave da API do App Store Connect: crie uma em Usuários e acesso → Integrações (acesso App Manager), guarde o AuthKey_<id>.p8 em ~/.appstoreconnect/private_keys e informe AYLIS_ASC_KEY_ID e AYLIS_ASC_ISSUER_ID (ou asc_key_id e asc_issuer_id no tools.json)".into());
        };
        // O `altool` acha a chave pelo nome do arquivo, e não pelo caminho.
        let dir = match file {
            None => None,
            Some(file) => {
                let path = PathBuf::from(&file);
                let expected = format!("AuthKey_{id}.p8");
                if path.file_name().is_none_or(|n| n.to_string_lossy() != expected) {
                    return Err(format!("o arquivo da chave tem de se chamar {expected} (o nome com que a Apple o baixa), e não {file}"));
                }
                if !path.is_file() {
                    return Err(format!("a chave {file} não existe"));
                }
                path.parent().map(Path::to_path_buf)
            }
        };
        Ok(Self { id, issuer, dir })
    }
}

/// Envia o `.ipa` ao App Store Connect. Dá certo só com a confirmação do `altool`.
pub fn upload(ipa: &Path, key: &Key, control: &Control, sink: Sink) -> Result<(), String> {
    let mut lines = Vec::new();
    let code = run_lines(&mut upload_command(ipa, key), control, |line, _| {
        lines.push(line.clone());
        sink(Event::Line(line, LineKind::Tool));
    })?;
    upload_result(code, &lines)
}

fn upload_command(ipa: &Path, key: &Key) -> Command {
    let mut command = Command::new("xcrun");
    // O `--upload-app` e os nomes antigos das opções servem no Xcode 16 e no 26.
    command.args(["altool", "--upload-app", "--type", "ios", "--file"]).arg(ipa).args(["--apiKey", &key.id, "--apiIssuer", &key.issuer]);
    if let Some(dir) = &key.dir {
        command.env("API_PRIVATE_KEYS_DIR", dir);
    }
    command
}

/// O `altool` do Xcode 26 pode sair com 0 depois de falhar: o que vale é o que ele escreveu.
fn upload_result(code: Option<i32>, lines: &[String]) -> Result<(), String> {
    let confirmed = lines.iter().any(|l| {
        let l = l.to_ascii_uppercase();
        l.contains("UPLOAD SUCCEEDED") || l.contains("NO ERRORS UPLOADING")
    });
    if code == Some(0) && confirmed {
        return Ok(());
    }
    let errors: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| l.to_ascii_uppercase().contains("ERROR:")).collect();
    if !errors.is_empty() {
        return Err(format!("a Apple recusou o envio:\n{}", errors.join("\n")));
    }
    match code {
        Some(0) => Err("o altool terminou sem confirmar o envio: confira no App Store Connect antes de enviar de novo".into()),
        Some(code) => Err(format!("o envio falhou (altool, código {code})")),
        None => Err("o envio foi interrompido".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toolchain(sdk: &str) -> Toolchain {
        Toolchain { sdk: sdk.into(), sdk_build: "23C52".into(), xcode: "26.3".into(), xcode_build: "17C529".into(), macos_build: "24G90".into() }
    }

    #[test]
    fn the_xcode_and_the_sdk_go_to_the_plist() {
        assert_eq!(parse_xcode_version("Xcode 26.3\nBuild version 17C529\n").unwrap(), ("26.3".into(), "17C529".into()));
        assert!(parse_xcode_version("xcode-select: error").is_err());
        assert_eq!(xcode_number("26.3"), "2630");
        assert_eq!(xcode_number("26.4.1"), "2641");
        assert_eq!(xcode_number("9.4"), "0940");
        let text = toolchain("26.2").plist();
        assert!(text.contains("<key>DTSDKName</key><string>iphoneos26.2</string>"), "{text}");
        assert!(text.contains("<key>DTPlatformName</key><string>iphoneos</string>") && text.contains("<key>DTXcode</key><string>2630</string>"));
    }

    #[test]
    fn an_old_sdk_stops_before_compiling() {
        assert!(toolchain("26.0").check().is_ok());
        assert!(toolchain("18.5").check().unwrap_err().contains("26"));
    }

    #[test]
    fn the_build_number_follows_the_rules_of_apple() {
        assert_eq!(versions("1.2.3", None).unwrap(), ("1.2.3".into(), "1.2.3".into()));
        assert_eq!(versions("1.2.3", Some("42")).unwrap().1, "42");
        assert!(versions("1.2.3.4", None).is_err());
        for bad in ["", "1.", "1.0-beta", "1.2.3.4"] {
            assert!(versions("1.0", Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_privacy_manifest_of_the_project_wins() {
        let dir = std::env::temp_dir().join(format!("aylis-privacy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let default = crate::ios_device::parse_plist(&privacy_manifest(&dir).unwrap()).unwrap();
        assert_eq!(default["NSPrivacyAccessedAPITypes"].as_array().unwrap().len(), 4);
        let own = "<plist version=\"1.0\"><dict><key>NSPrivacyTracking</key><true/></dict></plist>";
        std::fs::write(dir.join(PRIVACY_FILE), own).unwrap();
        assert_eq!(privacy_manifest(&dir).unwrap(), own);
        std::fs::write(dir.join(PRIVACY_FILE), "quebrado").unwrap();
        assert!(privacy_manifest(&dir).unwrap_err().contains(PRIVACY_FILE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_key_is_found_by_the_name_of_the_file() {
        let some = |s: &str| Some(s.to_string());
        assert!(Key::from_values(some("ABC"), None, None).unwrap_err().contains("AYLIS_ASC_ISSUER_ID"));
        assert!(Key::from_values(some("ABC"), some("iss"), some("outra.p8")).unwrap_err().contains("AuthKey_ABC.p8"));
        assert!(Key::from_values(some("ABC"), some("iss"), some("nao-existe/AuthKey_ABC.p8")).unwrap_err().contains("não existe"));
        let key = Key { id: "ABC".into(), issuer: "iss".into(), dir: Some("chaves".into()) };
        let command = upload_command(Path::new("Meu App.ipa"), &key);
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        assert_eq!(args, ["altool", "--upload-app", "--type", "ios", "--file", "Meu App.ipa", "--apiKey", "ABC", "--apiIssuer", "iss"]);
        assert!(command.get_envs().any(|(k, v)| k == "API_PRIVATE_KEYS_DIR" && v.is_some_and(|v| v == "chaves")));
    }

    /// O Xcode 26 sai com 0 mesmo recusado; sem a confirmação, nunca é dado como enviado.
    #[test]
    fn only_the_confirmation_counts_as_sent() {
        let lines = |t: &str| t.lines().map(str::to_string).collect::<Vec<_>>();
        assert!(upload_result(Some(0), &lines("UPLOAD SUCCEEDED with no errors\nDelivery UUID: 1")).is_ok());
        assert!(upload_result(Some(0), &lines("No errors uploading 'App.ipa'.")).is_ok());
        let refused = upload_result(Some(0), &lines("Running altool\nERROR: Validation failed (409) Missing Info.plist value")).unwrap_err();
        assert!(refused.contains("Validation failed"), "{refused}");
        assert!(upload_result(Some(0), &lines("Running altool")).unwrap_err().contains("sem confirmar"));
        assert!(upload_result(Some(1), &[]).is_err() && upload_result(None, &[]).is_err());
    }
}
