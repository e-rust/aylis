//! Recursos do aparelho: [`Permissions`] (consultar e pedir permissões) e [`Biometrics`]
//! (digital, rosto, Windows Hello). Não visuais; quem fala com o sistema é a plataforma
//! (`Services::permissions`, `Services::biometrics`).
//!
//! | Plataforma | Permissões | Biometria |
//! |---|---|---|
//! | Android | as do sistema (a pergunta na tela), declaradas no manifesto pela publicação | `BiometricPrompt` |
//! | iOS | as do sistema, com os textos de `reasons` no Info.plist | `LocalAuthentication` (Touch ID, Face ID) |
//! | Navegador | a Permissions API (`navigator.permissions`) e a pergunta do navegador | WebAuthn com o autenticador do aparelho |
//! | Windows | liberadas (o Windows controla nas configurações de privacidade) | Windows Hello |
//! | macOS, Linux | liberadas | ainda sem (responde `none`) |

use aylis_core::platform::{BiometricResult, Biometry, Permission, PermissionState};
use aylis_core::prop::PropKind;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, MethodInfo, PropEnum, PropValue, Ui, properties};

use crate::records::record_event;

/// O registro de um motivo (o `reasons` do [`Permissions`]).
pub const PERMISSION_REASON: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "PermissionReason",
    fields: &[("permission", PropKind::Enum(<Permission as PropEnum>::NAMES)), ("reason", PropKind::String)],
};

/// Por que o app usa uma permissão (o texto que o iOS mostra ao pedir).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct PermissionReason {
    pub permission: String,
    pub reason: String,
}

/// O registro de uma resposta (um item do [`PermissionResult`]).
pub const PERMISSION_ANSWER: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "PermissionAnswer",
    fields: &[("permission", PropKind::Enum(<Permission as PropEnum>::NAMES)), ("state", PropKind::Enum(<PermissionState as PropEnum>::NAMES))],
};

/// O registro do `on_result` do [`Permissions`].
pub const PERMISSION_RESULT: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "PermissionResult", fields: &[("answers", PropKind::RecordList(&PERMISSION_ANSWER))] };

/// A resposta do sistema a uma permissão pedida.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct PermissionAnswer {
    #[serde(with = "enum_name")]
    pub permission: Permission,
    #[serde(with = "enum_name")]
    pub state: PermissionState,
}

/// O que o `on_result` do [`Permissions`] leva: cada permissão pedida com a resposta.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct PermissionResult {
    pub answers: Vec<PermissionAnswer>,
}

impl PermissionResult {
    /// A resposta para `permission` (`None`: não foi pedida).
    pub fn state(&self, permission: Permission) -> Option<PermissionState> {
        self.answers.iter().find(|a| a.permission == permission).map(|a| a.state)
    }

    /// Todas as pedidas foram liberadas (nenhuma resposta: `false`, o que mexe em segurança
    /// nasce fechado).
    pub fn all_granted(&self) -> bool {
        !self.answers.is_empty() && self.answers.iter().all(|a| a.state == PermissionState::Granted)
    }
}

record_event!(PermissionResult, PERMISSION_RESULT);

/// Um enum do Aylis no JSON pelo nome (`"camera"`, `"granted"`).
mod enum_name {
    use aylis_core::PropEnum;

    pub fn serialize<E: PropEnum, S: serde::Serializer>(value: &E, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(value.name())
    }

    pub fn deserialize<'de, E: PropEnum, D: serde::Deserializer<'de>>(d: D) -> Result<E, D::Error> {
        let name = <String as serde::Deserialize>::deserialize(d)?;
        E::from_name(name.trim()).ok_or_else(|| serde::de::Error::custom(format!("valor desconhecido: {name}")))
    }
}

/// O registro do `on_shared` do [`AppLink`].
pub const SHARED_CONTENT: aylis_core::RecordInfo =
    aylis_core::RecordInfo { name: "SharedContent", fields: &[("text", PropKind::String), ("files", PropKind::List)] };

/// O que outro app compartilhou com este (o `on_shared`): um texto ou arquivos (os caminhos
/// das cópias que o app pode ler).
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct SharedContent {
    pub text: String,
    pub files: Vec<String>,
}

record_event!(SharedContent, SHARED_CONTENT);

impl SharedContent {
    /// O que a plataforma entrega (`Incoming::Shared`): os caminhos absolutos separados por
    /// `;` (as cópias dos arquivos) ou o texto. Um texto que só tenha caminhos absolutos passa
    /// por arquivos: o Android não diz qual dos dois veio.
    pub fn from_platform(text: &str) -> SharedContent {
        let parts: Vec<&str> = text.split(';').filter(|p| !p.is_empty()).collect();
        let is_path = |p: &str| !p.contains('\n') && (p.starts_with('/') || p.get(1..3) == Some(":\\"));
        if !parts.is_empty() && parts.iter().all(|p| is_path(p)) {
            SharedContent { text: String::new(), files: parts.into_iter().map(str::to_string).collect() }
        } else {
            SharedContent { text: text.to_string(), files: Vec::new() }
        }
    }
}

/// Consulta e pede as permissões do aparelho (câmera, microfone, localização, notificações,
/// fotos, contatos, agenda, bluetooth).
///
/// `permissions` lista as que o app usa (`camera;location`): a publicação as declara no
/// AndroidManifest e no Info.plist, e [`Permissions::request_all`] pede todas. No iOS cada
/// uma precisa de um texto que diz por que o app a usa: `reasons` (`[{"permission":
/// "camera", "reason": "Para a foto do perfil"}, {"permission": "location", "reason": "Para
/// achar a loja mais perto"}]`).
///
/// ```no_run
/// # use aylis_core::Ui; use aylis_core::platform::Permission; use aylis_controls_device::Permissions;
/// # let mut ui = Ui::new(); let perm = ui.find("prmApp").unwrap();
/// if Permissions::state(&ui, Permission::Camera) != aylis_core::platform::PermissionState::Granted {
///     // a resposta chega no on_result: {"answers": [{"permission": "camera", "state": "granted"}]}
///     Permissions::request(&mut ui, perm, &[Permission::Camera]);
/// }
/// ```
#[derive(Default)]
pub struct Permissions {
    /// As permissões que o app usa, separadas por `;` (`camera;location`): a publicação as
    /// declara e o `request_all` pede todas.
    pub permissions: String,
    /// Por que o app usa cada uma (o iOS mostra ao pedir), em JSON ([`PERMISSION_REASON`]):
    /// `[{"permission": "camera", "reason": "Para a foto do perfil"}]`.
    pub reasons: String,
}

impl Permissions {
    /// Este sistema tem permissões para pedir (o celular, o Windows com a câmera e o microfone).
    /// Sem elas (o desktop sem o serviço), o `state` diz liberada e o `request` responde
    /// liberada sem perguntar: o `supported` separa esse "liberada" do de verdade.
    pub fn supported(ui: &Ui) -> bool {
        ui.services().permissions.is_some()
    }

    /// A situação de uma permissão agora. Sem o serviço da plataforma (desktop), liberada.
    pub fn state(ui: &Ui, permission: Permission) -> PermissionState {
        ui.services().permissions.as_ref().map_or(PermissionState::Granted, |s| s.state(permission))
    }

    /// Pede as permissões (o sistema pergunta só as que ainda não foram respondidas). A
    /// resposta chega no `on_result` do componente `id` ([`PermissionResult`]: `{"answers":
    /// [{"permission": "camera", "state": "granted"}]}`).
    pub fn request(ui: &mut Ui, id: ComponentId, permissions: &[Permission]) {
        let poster = ui.poster();
        let done = Box::new(move |answers: Vec<(Permission, PermissionState)>| {
            poster.post(move |ui| {
                let result = PermissionResult { answers: answers.into_iter().map(|(permission, state)| PermissionAnswer { permission, state }).collect() };
                ui.fire(id, "on_result", &EventArgs::Text(serde_json::to_string(&result).unwrap_or_default()));
            });
        });
        match ui.services_mut().permissions.as_mut() {
            Some(service) => service.request(permissions.to_vec(), done),
            None => done(permissions.iter().map(|&p| (p, PermissionState::Granted)).collect()),
        }
    }

    /// Quem negou a permissão: a política da empresa (`true`) ou o usuário (`false`). Só com ela
    /// negada; `false` onde o sistema não diz (no Windows, diz).
    pub fn denied_by_policy(ui: &Ui, permission: Permission) -> bool {
        ui.services().permissions.as_ref().and_then(|s| s.denied_by_policy(permission)).unwrap_or(false)
    }

    /// Abre a tela do sistema em que o usuário libera a permissão (no Windows, a de "Privacidade
    /// e segurança" certa).
    pub fn open_settings(ui: &mut Ui, permission: Permission) -> Result<(), String> {
        match ui.services_mut().permissions.as_mut() {
            Some(service) => service.open_settings(permission),
            None => Err(aylis_core::messages::t("As configurações de permissão não existem neste sistema.")),
        }
    }

    /// Pede todas as de `permissions`.
    pub fn request_all(ui: &mut Ui, id: ComponentId) {
        let list = ui.get::<Permissions>(id).map(|p| Permission::parse_list(&p.permissions)).unwrap_or_default();
        Self::request(ui, id, &list);
    }

    /// O texto de `reasons` para uma permissão (vazio se não houver).
    pub fn reason(&self, permission: Permission) -> String {
        crate::records::parse_list::<PermissionReason>(&self.reasons)
            .into_iter()
            .find(|r| Permission::parse(&r.permission) == Some(permission))
            .map(|r| r.reason.trim().to_string())
            .unwrap_or_default()
    }
}

impl Component for Permissions {
    fn class_name(&self) -> &'static str {
        "Permissions"
    }

    properties! {
        permissions: String as List => "Behavior",
        reasons: String as RecordList(&PERMISSION_REASON) => "Behavior";
        events: on_result: PermissionResult
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("state", &[PropKind::Enum(<aylis_core::platform::Permission as aylis_core::PropEnum>::NAMES)], Some(PropKind::Enum(<aylis_core::platform::PermissionState as aylis_core::PropEnum>::NAMES)))
                .params(&["permission"])
                .types(&["Permission"], "PermissionState"),
            MethodInfo::new("request", &[PropKind::Enum(<aylis_core::platform::Permission as aylis_core::PropEnum>::NAMES)], Some(PropKind::Bool)).params(&["permission"]).types(&["Permission"], ""),
            MethodInfo::new("request_all", &[], Some(PropKind::Bool)),
            MethodInfo::new("supported", &[], Some(PropKind::Bool)),
            MethodInfo::new("denied_by_policy", &[PropKind::Enum(<aylis_core::platform::Permission as aylis_core::PropEnum>::NAMES)], Some(PropKind::Bool)).params(&["permission"]).types(&["Permission"], ""),
            MethodInfo::new("open_settings", &[PropKind::Enum(<aylis_core::platform::Permission as aylis_core::PropEnum>::NAMES)], None).params(&["permission"]).types(&["Permission"], ""),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        match method {
            "supported" => Ok(PropValue::Bool(Self::supported(ctx.ui))),
            "state" => {
                let p = Permission::parse(&text(0)).ok_or_else(|| format!("permissão desconhecida: {}", text(0)))?;
                Ok(PropValue::String(Self::state(ctx.ui, p).name().to_string()))
            }
            "request" | "request_all" => {
                // O pedido usa os serviços do Ui: sai depois deste evento, pela fila.
                let id = ctx.id;
                // Um nome errado (`camara`) é erro: aceito, a lista ficava vazia e o
                // `all_granted` dizia que tudo foi liberado.
                let names = if method == "request" { text(0) } else { self.permissions.clone() };
                if let Some(bad) = names.split([';', ',']).map(str::trim).find(|n| !n.is_empty() && Permission::parse(n).is_none()) {
                    return Err(format!("permissão desconhecida: {bad}"));
                }
                let list = Permission::parse_list(&names);
                ctx.ui.poster().post(move |ui| Permissions::request(ui, id, &list));
                Ok(PropValue::Bool(true))
            }
            "denied_by_policy" | "open_settings" => {
                let p = Permission::parse(&text(0)).ok_or_else(|| format!("permissão desconhecida: {}", text(0)))?;
                if method == "denied_by_policy" {
                    return Ok(PropValue::Bool(Self::denied_by_policy(ctx.ui, p)));
                }
                Self::open_settings(ctx.ui, p)?;
                Ok(PropValue::Null)
            }
            _ => Err(format!("Permissions não tem o método '{method}'")),
        }
    }
}

/// A biometria do aparelho: a digital ou o rosto no celular, o Windows Hello, o
/// autenticador do aparelho no navegador. [`Biometrics::authenticate`] mostra a verificação
/// do sistema com `reason`; o resultado chega em `on_success`, `on_fail` (com o motivo) ou
/// `on_cancel`. Com `allow_device_credential`, o PIN ou o padrão do aparelho também valem.
#[derive(Default)]
pub struct Biometrics {
    /// O texto que a verificação do sistema mostra (por que o app pede a biometria).
    pub reason: String,
    /// O PIN, o padrão ou a senha do aparelho também valem, além da biometria.
    pub allow_device_credential: bool,
}

impl Biometrics {
    /// O tipo de biometria disponível (`Biometry::None` sem nenhuma cadastrada).
    pub fn availability(ui: &Ui) -> Biometry {
        ui.services().biometrics.as_ref().map_or(Biometry::None, |s| s.availability())
    }

    pub fn available(ui: &Ui) -> bool {
        Self::availability(ui) != Biometry::None
    }

    /// Pede a verificação (o texto é o `reason` do componente).
    pub fn authenticate(ui: &mut Ui, id: ComponentId) {
        let (reason, allow) = match ui.get::<Biometrics>(id) {
            Some(b) => (b.reason.clone(), b.allow_device_credential),
            None => return,
        };
        let reason = if reason.trim().is_empty() { ui.tr("Confirme que é você") } else { reason };
        let poster = ui.poster();
        let done = Box::new(move |result: BiometricResult| {
            poster.post(move |ui| match result {
                BiometricResult::Success => {
                    ui.fire(id, "on_success", &EventArgs::None);
                }
                BiometricResult::Cancelled => {
                    ui.fire(id, "on_cancel", &EventArgs::None);
                }
                BiometricResult::Failed(why) => {
                    ui.fire(id, "on_fail", &EventArgs::Text(why));
                }
            });
        });
        match ui.services_mut().biometrics.as_mut() {
            Some(service) => service.authenticate(&reason, allow, done),
            None => done(BiometricResult::Failed(aylis_core::messages::t("este aparelho não tem biometria"))),
        }
    }
}

impl Component for Biometrics {
    fn class_name(&self) -> &'static str {
        "Biometrics"
    }

    properties! {
        reason: String => "Behavior",
        allow_device_credential: bool => "Behavior";
        events: on_success: (), on_fail: String, on_cancel: ()
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("availability", &[], Some(PropKind::Enum(<aylis_core::platform::Biometry as aylis_core::PropEnum>::NAMES))).types(&[], "Biometry"),
            MethodInfo::new("available", &[], Some(PropKind::Bool)),
            MethodInfo::new("authenticate", &[], Some(PropKind::Bool)),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "availability" => Ok(PropValue::String(Self::availability(ctx.ui).name().to_string())),
            "available" => Ok(PropValue::Bool(Self::available(ctx.ui))),
            "authenticate" => {
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| Biometrics::authenticate(ui, id));
                Ok(PropValue::Bool(true))
            }
            _ => Err(format!("Biometrics não tem o método '{method}'")),
        }
    }
}

/// Fala com outros apps: abre um endereço (`https:`, `mailto:`, `tel:`, `geo:`) ou outro
/// app, compartilha texto e arquivos pela folha do sistema e pede algo a outro app
/// (`request`, com a resposta em `on_result`). Também recebe o que chega de fora: `on_link`
/// (o link que abriu o app, dos `deep_links` do projeto) e `on_shared` (o que outro app
/// compartilhou com este, um [`SharedContent`]: o texto ou os arquivos). Com o `on_shared` num
/// form, a publicação do Android põe o app na lista de compartilhar.
///
/// | Plataforma | Abrir endereço | Abrir app | Compartilhar | Pedir | Receber |
/// |---|---|---|---|---|---|
/// | Android | `ACTION_VIEW` | pelo pacote | `ACTION_SEND` | `Intent` com resposta | links e compartilhar |
/// | Windows, macOS, Linux | o programa padrão | executável ou nome registrado | não | não | o link na linha de comando |
///
/// `reveal(path)` abre a pasta do arquivo com ele selecionado ("mostrar na pasta"; Windows,
/// macOS e Linux) e `move_to_trash(paths)` manda para a Lixeira.
/// | Navegador | na mesma aba (relativo) ou noutra | não | `navigator.share` | não | não |
///
/// Parado, não gasta: o que chega de fora acorda a tela pelo aviso da plataforma
/// ([`aylis_core::platform::on_incoming`]); o timer só roda uma vez, logo depois de criado,
/// para pegar o que chegou antes (o link que abriu o app).
#[derive(Default)]
pub struct AppLink {
    /// Já pediu o aviso do que chega de fora (o timer parou).
    listening: bool,
}

/// Entrega ao `AppLink` `id` o que está na fila (o `on_link` e o `on_shared`).
fn deliver_incoming(ui: &mut Ui, id: ComponentId) {
    if !ui.contains(id) {
        return;
    }
    for item in aylis_core::platform::take_incoming() {
        match item {
            aylis_core::platform::Incoming::Link(url) => {
                ui.fire(id, "on_link", &EventArgs::Text(url));
            }
            aylis_core::platform::Incoming::Shared(text) => {
                let shared = SharedContent::from_platform(&text);
                ui.fire(id, "on_shared", &EventArgs::Text(serde_json::to_string(&shared).unwrap_or_default()));
            }
        }
    }
}

impl AppLink {
    /// Abre `url` no app que cuida dele.
    pub fn open_url(ui: &mut Ui, url: &str) -> Result<(), String> {
        match ui.services_mut().links.as_mut() {
            Some(service) => service.open_url(url),
            None => Err(aylis_core::messages::t("abrir endereços não existe aqui")),
        }
    }

    /// Abre outro app (o pacote no Android; o executável ou o nome registrado no desktop).
    pub fn open_app(ui: &mut Ui, app: &str) -> Result<(), String> {
        match ui.services_mut().links.as_mut() {
            Some(service) => service.open_app(app),
            None => Err(aylis_core::messages::t("abrir outro app não existe aqui")),
        }
    }

    /// Manda os arquivos e pastas para a Lixeira do sistema (o usuário pode restaurar). Para no
    /// primeiro que falha, com o caminho no erro (os anteriores já foram). Windows, macOS e Linux
    /// com a feature `trash` do `aylis`; no celular e no navegador, o erro.
    pub fn move_to_trash(ui: &mut Ui, paths: &[String]) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        match ui.services_mut().links.as_mut() {
            Some(service) => service.move_to_trash(paths),
            None => Err(aylis_core::messages::t("a Lixeira não existe aqui")),
        }
    }

    /// Abre a pasta de `path` no gerenciador de arquivos, com ele selecionado ("mostrar na
    /// pasta"): o Explorer no Windows, o Finder no macOS e o `FileManager1` no Linux (sem ele, a
    /// pasta). No celular e no navegador, o erro.
    pub fn reveal(ui: &mut Ui, path: &str) -> Result<(), String> {
        match ui.services_mut().links.as_mut() {
            Some(service) => service.reveal(path),
            None => Err(aylis_core::messages::t("mostrar na pasta não existe aqui")),
        }
    }

    /// Compartilha `text` e os arquivos `files` pela folha do sistema.
    pub fn share(ui: &mut Ui, text: &str, files: &[String]) -> Result<(), String> {
        match ui.services_mut().links.as_mut() {
            Some(service) => service.share(text, files),
            None => Err(aylis_core::messages::t("compartilhar não existe aqui")),
        }
    }

    /// Pede `action` a outro app; a resposta chega no `on_result` do componente `id` (ou o
    /// motivo, no `on_error`).
    pub fn request(ui: &mut Ui, id: ComponentId, action: &str, data: &str) {
        let poster = ui.poster();
        let done = Box::new(move |result: Result<String, String>| {
            poster.post(move |ui| {
                let (event, text) = match result {
                    Ok(text) => ("on_result", text),
                    Err(e) => ("on_error", e),
                };
                ui.fire(id, event, &EventArgs::Text(text));
            });
        });
        match ui.services_mut().links.as_mut() {
            Some(service) => service.request(action, data, done),
            None => done(Err(aylis_core::messages::t("pedir a outro app não existe aqui"))),
        }
    }
}

// Sem propriedades, só eventos: o `get_prop` gerado não tem casos.
#[allow(unreachable_code)]
impl Component for AppLink {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "AppLink"
    }

    properties! {
        ;
        events: on_link: String, on_shared: SharedContent, on_result: String, on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("open_url", &[PropKind::String], Some(PropKind::Bool)).params(&["url"]),
            MethodInfo::new("open_app", &[PropKind::String], Some(PropKind::Bool)).params(&["uri"]),
            MethodInfo::new("share", &[PropKind::String, PropKind::String], Some(PropKind::Bool)).params(&["text", "files"]),
            MethodInfo::new("request", &[PropKind::String, PropKind::String], Some(PropKind::Bool)).params(&["action", "data"]),
            MethodInfo::new("move_to_trash", &[PropKind::List], None).params(&["paths"]),
            MethodInfo::new("reveal", &[PropKind::String], None).params(&["path"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        // A Lixeira responde na hora: o erro diz qual caminho falhou.
        if method == "move_to_trash" {
            let paths = path_list(args.first());
            AppLink::move_to_trash(ctx.ui, &paths)?;
            return Ok(PropValue::Null);
        }
        // Responde na hora também: o arquivo que não existe é erro de quem chamou.
        if method == "reveal" {
            let path = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            AppLink::reveal(ctx.ui, &path)?;
            return Ok(PropValue::Null);
        }
        let text = |i: usize| args.get(i).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        // Os serviços são do Ui: o pedido sai logo depois deste evento, pela fila; um erro
        // chega no `on_error`.
        let (id, name, a, b) = (ctx.id, method.to_string(), text(0), text(1));
        let run = move |ui: &mut Ui| {
            let result = match name.as_str() {
                "open_url" => AppLink::open_url(ui, &a),
                "open_app" => AppLink::open_app(ui, &a),
                "share" => AppLink::share(ui, &a, &b.split(';').filter(|f| !f.is_empty()).map(str::to_string).collect::<Vec<_>>()),
                _ => {
                    AppLink::request(ui, id, &a, &b);
                    Ok(())
                }
            };
            if let Err(e) = result {
                ui.fire(id, "on_error", &EventArgs::Text(e));
            }
        };
        match method {
            "open_url" | "open_app" | "share" | "request" => {
                ctx.ui.poster().post(run);
                Ok(PropValue::Bool(true))
            }
            _ => Err(format!("AppLink não tem o método '{method}'")),
        }
    }

    // O que chega de fora fica numa fila até um `AppLink` pegar (o app aberto pelo link ainda
    // não tinha o form quando ele chegou).

}

impl aylis_core::Timed for AppLink {
    /// Só a primeira vez, logo depois de criado: depois o aviso da plataforma acorda a tela.
    fn timer_interval(&self) -> Option<f64> {
        (!self.listening).then_some(0.05)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        self.listening = true;
        let (id, poster) = (ctx.id, ctx.ui.poster());
        aylis_core::platform::on_incoming(move || poster.post(move |ui| deliver_incoming(ui, id)));
        // O que chegou antes (o link que abriu o app), depois deste evento.
        ctx.ui.poster().post(move |ui| deliver_incoming(ui, id));
    }
}

/// Os caminhos de um argumento: a lista com `;` entre eles (o `PropKind::List`) ou um JSON
/// `["a", "b"]` (o caminho que tem `;`).
fn path_list(value: Option<&PropValue>) -> Vec<String> {
    match value {
        Some(PropValue::String(text)) if text.trim_start().starts_with('[') => serde_json::from_str::<Vec<String>>(text).unwrap_or_default(),
        Some(PropValue::String(text)) => text.split(';').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}
