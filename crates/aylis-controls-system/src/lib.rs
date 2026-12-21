//! # aylis-controls-system
//!
//! Os componentes não visuais que não dependem de janela nem de desenho: rodam no app de janela e
//! também no console e no serviço, que levam só este crate (sem os controles, o renderizador e a
//! camada de janelas).
//!
//! | Componente | O que é |
//! |---|---|
//! | [`Timer`], [`FrameTimer`] | um evento a cada intervalo ou a cada quadro |
//! | [`DataModule`] | o contêiner dos componentes não visuais |
//! | [`ApplicationEvents`] | os eventos da aplicação inteira |
//! | [`ServiceEvents`] | o ciclo de um serviço do sistema |
//! | [`EventInterceptor`] | vê (e recusa) os eventos antes dos handlers |
//! | [`BusyWatcher`] | o que fazer enquanto o backend está ocupado |
//! | [`FolderWatcher`] | avisa quando os arquivos de uma pasta mudam (feature `folder-watcher`) |
//! | [`ProcessWatcher`] | avisa quando um programa abre ou fecha; [`processes`] lista os que rodam |
//!
//! O `aylis-controls-base` junta estes aos controles; um componente novo entra aqui quando não
//! cria outro controle nem abre janela.

use aylis_core::{Component, ComponentId, EventArgs, EventCtx, PropEnum, TimerPrecision, Ui, properties};

mod folder_watcher;
pub use folder_watcher::{FOLDER_CHANGE, FOLDER_CHANGE_EVENT, FolderChange, FolderChangeEvent, FolderChangeKind, FolderWatcher};
mod processes;
pub use processes::{PROCESS_INFO, ProcessInfo, ProcessWatcher, processes};
mod gpus;
#[cfg(target_os = "linux")]
pub use gpus::gpus_in;
pub use gpus::{GPU_INFO, GpuInfo, gpus, vendor_name};
mod resources;
pub use resources::{RESOURCE_USAGE_RECORD, ResourceUsage, resource_usage};

/// Registra as classes deste crate, para poderem ser criadas por nome.
pub fn register(ui: &mut Ui) {
    ui.register_class::<DataModule>("Standard");
    ui.register_class::<Timer>("System");
    ui.register_class::<FrameTimer>("System");
    ui.register_class::<ApplicationEvents>("System");
    ui.register_class::<ServiceEvents>("System");
    ui.register_class::<EventInterceptor>("System");
    ui.register_class::<BusyWatcher>("System");
    ui.register_class::<FolderWatcher>("System");
    ui.register_class::<ProcessWatcher>("System");
}

// ---------------------------------------------------------------------------
// Timer

/// Dispara `on_timer` a cada `interval` milissegundos enquanto `enabled`.
/// Não visual. Parado, não gasta nada: a plataforma dorme até o próximo tique.
///
/// `precision` diz quanto pode atrasar: `normal` (o relógio do sistema; no Windows, degraus
/// de ~15,6 ms), `high` (~1 ms) ou `exact` (abaixo de 0,1 ms, esperando ativo no fim).
/// `background` conta numa thread própria, sem esperar o laço da tela (que pode estar
/// ocupado); o `on_timer` continua chegando na tela. `drift` é quanto o último disparo
/// atrasou, em milissegundos. Com o form fechado, o timer para e volta a contar quando o form
/// abre de novo; `run_hidden` faz ele continuar disparando escondido.
pub struct Timer {
    /// O intervalo entre os disparos do `on_timer`, em milissegundos.
    pub interval: u32,
    /// Contando; desligado, parado e sem gastar nada.
    pub enabled: bool,
    /// Quanto o disparo pode atrasar: `normal` (o relógio do sistema, ~15,6 ms no Windows),
    /// `high` (~1 ms) ou `exact` (abaixo de 0,1 ms, gastando CPU no fim da espera).
    pub precision: TimerPrecision,
    /// Conta numa thread própria, sem depender do laço da tela estar livre; o `on_timer`
    /// continua chegando na tela.
    pub background: bool,
    /// Dispara uma vez e se desliga (`enabled` volta a `false`); ligar de novo conta outra vez.
    pub one_shot: bool,
    /// Continua disparando com o form fechado (um relógio de fundo, uma sincronização).
    /// Desligado (o padrão), o timer para quando o form fecha e volta a contar quando ele abre
    /// de novo.
    pub run_hidden: bool,
    drift: f64,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl Timer {
    pub fn new(interval_ms: u32) -> Self {
        Self { interval: interval_ms, enabled: true, precision: TimerPrecision::Normal, background: false, one_shot: false, run_hidden: false, drift: 0.0 }
    }

    /// Recomeça a contar o intervalo a partir de agora (o próximo disparo fica a um intervalo
    /// inteiro), ligando o timer se estava desligado.
    pub fn restart(ui: &mut Ui, id: ComponentId) {
        let _ = ui.set_prop(id, "enabled", true);
        ui.restart_timer(id);
    }

    /// Liga ou desliga pelo código.
    pub fn set_enabled(ui: &mut Ui, id: ComponentId, enabled: bool) {
        let _ = ui.set_prop(id, "enabled", enabled);
    }

    /// Quanto o último disparo atrasou, em milissegundos.
    pub fn drift(&self) -> f64 {
        self.drift
    }

    // Só leitura: o Object Inspector mostra, gravar não muda nada.
    fn set_drift(&mut self, _: f64) {}
}

impl Component for Timer {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "Timer"
    }

    properties! {
        interval: u32 as Duration => "Behavior",
        enabled: bool => "Behavior",
        precision: TimerPrecision => "Behavior",
        background: bool => "Behavior",
        one_shot: bool => "Behavior",
        run_hidden: bool => "Behavior";
        events: on_timer: ();
        computed: drift: f64 => drift / set_drift
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        const METHODS: &[aylis_core::MethodInfo] = &[aylis_core::MethodInfo::new("restart", &[], None)];
        METHODS
    }

    /// `restart()`: recomeça a contar o intervalo agora (o relatório do Tabernáculo, P10).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        match method {
            "restart" => {
                self.enabled = true;
                // O componente está fora do `Ui` durante o método: o agendamento vem depois.
                let id = ctx.id;
                ctx.ui.poster().post(move |ui| ui.restart_timer(id));
                Ok(aylis_core::PropValue::Null)
            }
            _ => Err(format!("Timer não tem o método '{method}'")),
        }
    }

}

impl aylis_core::Timed for Timer {
    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if self.one_shot {
            self.enabled = false;
        }
        ctx.fire("on_timer", EventArgs::None);
    }

    fn timer_interval(&self) -> Option<f64> {
        (self.enabled && self.interval > 0).then(|| f64::from(self.interval) / 1000.0)
    }

    fn timer_precision(&self) -> TimerPrecision {
        self.precision
    }

    fn timer_background(&self) -> bool {
        self.background
    }

    fn timer_stops_when_closed(&self) -> bool {
        !self.run_hidden
    }

    fn timer_late(&mut self, late: f64) {
        self.drift = late * 1000.0;
    }
}

// ---------------------------------------------------------------------------
// FrameTimer

/// Um evento a cada quadro do monitor (`on_frame`, com os segundos desde o anterior), para a
/// animação que o app desenha: como o `Timer`, mas no ritmo da tela, e só enquanto ligado
/// (desligado, o laço dorme; começa desligado). O relatório do Tabernáculo, P05.
#[derive(Default)]
pub struct FrameTimer {
    /// Dispara o `on_frame` a cada quadro; desligado (o começo), o laço dorme.
    pub enabled: bool,
    last: Option<f64>,
}

impl FrameTimer {
    /// Liga pelo código (o primeiro quadro vem a seguir).
    pub fn set_enabled(ui: &mut Ui, id: ComponentId, enabled: bool) {
        let _ = ui.set_prop(id, "enabled", enabled);
    }
}

impl Component for FrameTimer {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "FrameTimer"
    }

    properties! {
        enabled: bool => "Behavior";
        events: on_frame: f64
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "enabled" && self.enabled {
            self.last = None;
            ctx.ui.request_frames(ctx.id);
        }
    }

}

impl aylis_core::Timed for FrameTimer {
    fn frame(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        if !self.enabled {
            self.last = None;
            return false;
        }
        let now = ctx.ui.time();
        let dt = self.last.map_or(0.0, |last| (now - last).max(0.0));
        self.last = Some(now);
        ctx.fire("on_frame", EventArgs::Value(aylis_core::PropValue::Float(dt)));
        true
    }
}

// ---------------------------------------------------------------------------
// DataModule

/// Um contêiner só de componentes não visuais e da regra de negócio, fora da tela:
/// conexões, ClientDataSets, Timers, diálogos... É uma raiz
/// como um form, mas nunca abre janela. Os forms que usam um DataModule o declaram em
/// `"uses"` no layout e falam com os componentes dele pelo caminho (`dmDados.cdsClientes`);
/// o aplicativo cria os DataModules antes dos forms. `on_create` dispara depois de carregado.
#[derive(Default)]
pub struct DataModule {
    /// Um número livre para o código.
    pub tag: i64,
}

impl Component for DataModule {
    fn class_name(&self) -> &'static str {
        "DataModule"
    }

    properties! {
        tag: i64 => "Misc";
        events: on_create: ()
    }
}

// ---------------------------------------------------------------------------
// ApplicationEvents

/// Os eventos da aplicação inteira, num componente
/// não visual de qualquer form: `on_key_down` e `on_key_press` recebem as teclas antes de todos
/// (antes do form com `key_preview` e do controle com foco; engolir ou trocar a tecla vale
/// como lá), e `on_exception` recebe todo erro de handler e de componente (o
/// [`ExceptionEvent`]): com ele ligado, a caixa de erro padrão não aparece. Com o
/// `single_instance` do projeto, `on_second_instance` recebe a lista de argumentos de outra
/// abertura do app (que sai logo depois) antes de a janela vir para a frente, e pode recusar
/// (o erro do handler): o app trata a abertura sem mostrar nada. O form em que a tecla chegou
/// está no `form` do `KeyEvent`. `on_notification` recebe o toque numa notificação quando o
/// componente que a mostrou não está vivo, ou quando o app abriu pelo toque (sem janela ainda):
/// recusar (ou responder `open_window = false`) faz o app não abrir a janela.
///
/// Os métodos do app inteiro, para todas as linguagens: `start_with_login()` e
/// `set_start_with_login(on, arguments)` (o app abre sozinho quando o usuário entra no sistema,
/// com os argumentos dados; a decisão é do app, que costuma pôr a opção nas preferências),
/// `release_single_instance()` (solta a trava do `single_instance` antes de o app relançar a si
/// mesmo, na atualização) e `send_to_first_instance(arguments)` (na segunda abertura, a lista
/// que vai para a primeira no lugar da linha de comando; no `on_create` de um DataModule do
/// início). Em Rust, também direto: `ui.set_start_with_login_args(on, &args)`,
/// `ui.release_single_instance()`, `aylis_core::platform::send_to_first_instance(args)`.
///
/// O sistema, por aviso (sem intervalo; o que o sistema não informa fica no padrão):
/// - `on_suspend` e `on_resume`: o computador vai dormir e voltou;
/// - `on_idle` (com `idle_threshold`, em segundos): `true` quando o computador fica esse tempo
///   sem uso, em qualquer programa, e `false` quando alguém volta; `idle_seconds()` lê agora;
/// - `on_appearance_change` (`light`/`dark`) e `appearance()`; com `theme_mode: system`, o tema
///   acompanha o sistema (a versão clara ou escura da família do tema);
/// - `reduced_motion` (`system`, o padrão: o que a acessibilidade do sistema pede; `reduced`;
///   `full`): as transições e o `Lottie` do Aylis respeitam; `system_reduced_motion()` lê o do
///   sistema;
/// - `glass_effect` (`system`, o padrão: sem desfoque com a transparência reduzida no sistema;
///   `blur`; `translucent`): o vidro dos temas (o iOS 26); sem o desfoque, a rolagem por baixo
///   dele custa menos;
/// - `dialogs_in_window`: as caixas de mensagem como um cartão dentro da janela;
/// - `window_icon`: o ícone das janelas, trocado com o app aberto;
/// - `on_do_not_disturb_change` e `do_not_disturb()` (o "não perturbe", o modo de foco);
/// - `on_network_change` e `network_state()` (`none`, `local` ou `internet`);
/// - `on_zoom_change` (o zoom do app mudou: as teclas, a roda, o `set_zoom`) e
///   `set_zoom_limits(min, max)`;
/// - `on_devices_change`: um aparelho entrou ou saiu (USB, áudio, câmera), com a rajada de
///   avisos juntada num evento só (~500 ms). No Windows, pelo `WM_DEVICECHANGE`; no Linux, pelo
///   uevent do kernel (som, câmera, entrada, USB, discos, rede, Bluetooth); no macOS, no celular
///   e no navegador, não dispara (quem precisa confere a lista);
/// - `on_crash_report`: o app quebrou da última vez (um pânico que derrubou o processo) e o
///   relatório ficou no disco ([`aylis_core::crash`]): chega no início seguinte, um por
///   relatório, e o app decide (mostrar, mandar ao suporte, ignorar). Entregue, sai do disco.
/// - `on_session_ending` e `on_session_end`: o sistema vai desligar, reiniciar ou sair da conta.
///   Os dois rodam na hora, dentro do aviso do sistema. O `on_session_ending` pergunta: recusar (o
///   erro do handler) segura o desligamento, e a mensagem do erro aparece na tela do Windows que
///   lista os apps que o seguram (o usuário ainda pode forçar); o backend que responde depois não
///   segura. O `on_session_end` é a última chance de gravar (o Windows dá uns 5 s). No Windows,
///   os dois; no Linux, o `on_session_end` no desligamento (o `PrepareForShutdown` do logind, com o
///   app segurando o desligamento até o handler acabar) e no `SIGTERM` do fim da sessão (sair
///   da conta em qualquer área de trabalho: o app encerra depois do handler, no máximo 5 s), e
///   os dois ao sair da conta no GNOME, no Cinnamon e no MATE (o gerenciador de sessão
///   pergunta); no macOS, a conferir; no celular e no navegador, não disparam. O serviço e o console recebem o `on_stop` do `ServiceEvents`.
///
/// O administrador: `is_elevated()` (o processo roda como administrador; no Windows, o UAC; no
/// Linux, o root) e `relaunch_elevated(arguments)` (reabre o app como administrador, com o UAC,
/// e encerra este; a instância única é solta antes. Recusado o UAC, ou fora do Windows, o erro, e
/// o app continua aberto).
#[derive(Default)]
pub struct ApplicationEvents {
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
    /// Depois de quantos segundos sem uso do computador o `on_idle` avisa (0: desligado).
    pub idle_threshold: f64,
    /// O tema: o do projeto (o padrão), claro, escuro ou o do sistema.
    pub theme_mode: aylis_core::ThemeMode,
    /// O movimento das animações do Aylis: o do sistema (o padrão), reduzido ou completo.
    pub reduced_motion: aylis_core::MotionPreference,
    /// O vidro dos temas: como o sistema pede (o padrão), sempre desfocado ou só translúcido.
    pub glass_effect: aylis_core::GlassEffect,
    /// As caixas de mensagem (o `MessageDialog`, o `message_dlg`, o `confirm`, o `prompt`) abrem
    /// como um cartão no meio da janela ativa, com o resto dela escurecido, em vez de uma janela à
    /// parte. Só essa janela espera a resposta; o clique no fundo não fecha, e o Esc vale como
    /// Cancelar ou Não. Sem janela à vista, ou numa pequena demais, continua a janela à parte.
    pub dialogs_in_window: bool,
    /// O ícone das janelas do app (a barra de título e a de tarefas), de um arquivo do projeto:
    /// trocado com o app aberto, vale para todas e para as que abrirem; vazio, o do projeto. Não
    /// muda o do executável nem o do atalho. Só no Windows e no Linux com X11; no macOS, no
    /// Wayland, no celular e no navegador, sem efeito.
    pub window_icon: String,
}

impl Component for ApplicationEvents {
    fn class_name(&self) -> &'static str {
        "ApplicationEvents"
    }

    properties! {
        tag: i64 => "Misc",
        idle_threshold: f64 => "Behavior",
        theme_mode: aylis_core::ThemeMode => "Appearance",
        reduced_motion: aylis_core::MotionPreference => "Appearance",
        glass_effect: aylis_core::GlassEffect => "Appearance",
        dialogs_in_window: bool => "Appearance",
        window_icon: String => "Appearance";
        events: on_key_down: aylis_core::KeyEvent, on_key_press, on_exception: ExceptionEvent, on_terminate: (), on_second_instance: Vec<String>, on_notification: NotificationEvent,
            on_suspend: (), on_resume: (), on_idle: bool, on_appearance_change: String, on_do_not_disturb_change: bool,
            on_network_change: aylis_core::NetworkState, on_zoom_change: f64, on_devices_change: (), on_session_ending: (), on_session_end: (), on_crash_report: CrashReportEvent
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if ctx.ui.design_mode() {
            return;
        }
        match name {
            "idle_threshold" => ctx.ui.set_idle_threshold(self.idle_threshold),
            "theme_mode" => ctx.ui.set_theme_mode(self.theme_mode),
            "reduced_motion" => ctx.ui.set_motion_preference(self.reduced_motion),
            "glass_effect" => ctx.ui.set_glass_effect(self.glass_effect),
            "dialogs_in_window" => ctx.ui.set_dialogs_in_window(self.dialogs_in_window),
            "window_icon" => {
                let file = self.window_icon.trim();
                let bytes = ctx.ui.services().resources.as_ref().filter(|_| !file.is_empty()).and_then(|r| r.read(file));
                ctx.ui.set_window_icon(bytes);
            }
            _ => {}
        }
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("start_with_login", &[], Some(PropKind::Bool)),
            MethodInfo::new("set_start_with_login", &[PropKind::Bool, PropKind::List], None).params(&["on", "arguments"]),
            MethodInfo::new("release_single_instance", &[], None),
            MethodInfo::new("send_to_first_instance", &[PropKind::List], None).params(&["arguments"]),
            MethodInfo::new("idle_seconds", &[], Some(PropKind::Float)),
            MethodInfo::new("appearance", &[], Some(PropKind::String)),
            MethodInfo::new("system_reduced_motion", &[], Some(PropKind::Bool)),
            MethodInfo::new("do_not_disturb", &[], Some(PropKind::Bool)),
            MethodInfo::new("network_state", &[], Some(PropKind::Enum(<aylis_core::NetworkState as aylis_core::PropEnum>::NAMES))).types(&[], "NetworkState"),
            MethodInfo::new("set_zoom_limits", &[PropKind::Float, PropKind::Float], None).params(&["min", "max"]),
            MethodInfo::new("is_elevated", &[], Some(PropKind::Bool)),
            MethodInfo::new("relaunch_elevated", &[PropKind::List], None).params(&["arguments"]),
            MethodInfo::new("disk_space", &[PropKind::String], Some(PropKind::Record(&DISK_SPACE_RECORD))).params(&["path"]),
            MethodInfo::new("resource_usage", &[], Some(PropKind::Record(&RESOURCE_USAGE_RECORD))),
            MethodInfo::new("gpus", &[], Some(PropKind::RecordList(&GPU_INFO))),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        Ok(match method {
            "start_with_login" => PropValue::Bool(ctx.ui.start_with_login()),
            "set_start_with_login" => {
                let on = args.first().and_then(|v| v.to_bool().ok()).ok_or("set_start_with_login pede true ou false")?;
                let arguments = args.get(1).map(list_arg).unwrap_or_default();
                ctx.ui.set_start_with_login_args(on, &arguments)?;
                PropValue::Null
            }
            "send_to_first_instance" => {
                ctx.ui.send_to_first_instance(args.first().map(list_arg).unwrap_or_default());
                PropValue::Null
            }
            "release_single_instance" => {
                ctx.ui.release_single_instance();
                PropValue::Null
            }
            "idle_seconds" => PropValue::Float(ctx.ui.idle_seconds()),
            "appearance" => PropValue::String(aylis_core::system_state::appearance_name(ctx.ui.system_appearance()).into()),
            "system_reduced_motion" => PropValue::Bool(ctx.ui.system_reduced_motion()),
            "do_not_disturb" => PropValue::Bool(ctx.ui.do_not_disturb()),
            "network_state" => PropValue::Enum(aylis_core::PropEnum::name(ctx.ui.network_state()).into()),
            "set_zoom_limits" => {
                let num = |i: usize| args.get(i).and_then(|v| v.to_f64().ok()).ok_or("set_zoom_limits pede o mínimo e o máximo");
                ctx.ui.set_zoom_limits(num(0)? as f32, num(1)? as f32);
                PropValue::Null
            }
            "is_elevated" => PropValue::Bool(ctx.ui.is_elevated()),
            "relaunch_elevated" => {
                ctx.ui.relaunch_elevated(&args.first().map(list_arg).unwrap_or_default())?;
                PropValue::Null
            }
            "disk_space" => {
                let path = args.first().map(|v| v.to_str().unwrap_or_default()).unwrap_or_default();
                let space = disk_space(std::path::Path::new(&path))?;
                PropValue::String(space.to_json())
            }
            "resource_usage" => PropValue::String(resource_usage().to_json()),
            "gpus" => PropValue::String(serde_json::to_string(&gpus()).unwrap_or_default()),
            _ => return Err(format!("ApplicationEvents não tem o método '{method}'")),
        })
    }
}

// ---------------------------------------------------------------------------
// ServiceEvents

/// O ciclo de um projeto de serviço (o `kind: service`), num componente não visual do
/// DataModule principal: `on_start` quando o serviço começa (o
/// sistema, ou o Executar da IDE, que roda como console), `on_stop` quando o sistema manda parar
/// (ou Ctrl+C no console; depois dele o programa termina), `on_pause` e `on_continue` quando o
/// sistema pausa e retoma (só com `allow_pause`; o systemd e o launchd não pausam). Recusar no
/// `on_start` (o erro do handler) encerra o serviço com erro. Quem chama é o
/// `aylis::service::run`; num app de janela, nada dispara.
#[derive(Default)]
pub struct ServiceEvents {
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
    /// O serviço aceita pausar e continuar (no Windows; o systemd e o launchd não pausam).
    pub allow_pause: bool,
}

impl Component for ServiceEvents {
    fn class_name(&self) -> &'static str {
        "ServiceEvents"
    }

    properties! {
        tag: i64 => "Misc",
        allow_pause: bool => "Behavior";
        events: on_start: (), on_stop: (), on_pause: (), on_continue: ()
    }
}

/// Uma lista de textos que chega num método: o JSON de uma lista (`["a", "b;c"]`, cada item
/// inteiro, como os clientes mandam) ou o texto separado por `;`.
fn list_arg(value: &aylis_core::PropValue) -> Vec<String> {
    let text = value.to_str().unwrap_or_default();
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    if text.starts_with('[') {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(text) {
            return list;
        }
    }
    text.split(';').map(str::to_string).collect()
}

/// O erro que o `on_exception` do `ApplicationEvents` recebe (o [`aylis_core::Exception`]
/// no evento: o núcleo manda o JSON com estes campos).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ExceptionEvent {
    /// A mensagem (a do `panic!`, a da exceção do backend).
    pub message: String,
    /// Onde: o caminho do componente (`frmPedido.btnSalvar`), vazio se não se sabe.
    pub path: String,
    /// O evento ou o método que estava rodando (`on_click`, `paint`), vazio se não se sabe.
    pub event: String,
}

/// O registro do [`ExceptionEvent`] no acesso tipado.
/// O espaço do disco de um caminho (o `ApplicationEvents.disk_space`), em bytes: `available`, o
/// que o app pode usar (sem a reserva do sistema e as cotas); `free`, o livre de verdade;
/// `total`, o tamanho do disco.
pub const DISK_SPACE_RECORD: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "DiskSpace",
    fields: &[("available", aylis_core::PropKind::Float), ("free", aylis_core::PropKind::Float), ("total", aylis_core::PropKind::Float)],
};

/// O espaço do disco de um caminho, em bytes (veja [`DISK_SPACE_RECORD`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskSpace {
    pub available: u64,
    pub free: u64,
    pub total: u64,
}

impl DiskSpace {
    /// Em JSON, como o `invoke` devolve.
    pub fn to_json(&self) -> String {
        format!("{{\"available\":{},\"free\":{},\"total\":{}}}", self.available, self.free, self.total)
    }
}

/// O espaço do disco em que fica `path` (uma pasta ou um arquivo que exista; senão, o erro). No
/// navegador, o erro: não há disco.
pub fn disk_space(path: &std::path::Path) -> Result<DiskSpace, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // O Windows responde pelo disco da letra mesmo sem o caminho; o Linux recusa. Igual nos
        // dois: o caminho tem de existir.
        if !path.exists() {
            return Err(aylis_core::messages::t("não existe: {path}").replace("{path}", &path.display().to_string()));
        }
        let stats = fs4::statvfs(path).map_err(|e| aylis_core::messages::t("o espaço do disco de {path}: {error}").replace("{path}", &path.display().to_string()).replace("{error}", &e.to_string()))?;
        Ok(DiskSpace { available: stats.available_space(), free: stats.free_space(), total: stats.total_space() })
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        Err(aylis_core::messages::t("o navegador não tem disco"))
    }
}

pub const EXCEPTION_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "ExceptionEvent",
    fields: &[("message", aylis_core::PropKind::String), ("path", aylis_core::PropKind::String), ("event", aylis_core::PropKind::String)],
};

impl aylis_core::EventValue for ExceptionEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&EXCEPTION_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

/// O relatório de travamento que o `on_crash_report` recebe ([`aylis_core::crash::CrashReport`]
/// no evento).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CrashReportEvent {
    /// O arquivo do relatório (já apagado quando o evento chega: guarde o texto, se quiser).
    pub file: String,
    /// Quando quebrou (o horário local).
    pub time: String,
    /// A versão do app que quebrou.
    pub version: String,
    /// O sistema e a arquitetura.
    pub system: String,
    /// A thread que quebrou.
    pub thread: String,
    /// A mensagem do pânico.
    pub message: String,
    /// Onde (`arquivo.rs:linha:coluna`).
    pub location: String,
    /// A pilha de chamadas.
    pub backtrace: String,
}

pub const CRASH_REPORT_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "CrashReportEvent",
    fields: &[
        ("file", aylis_core::PropKind::String),
        ("time", aylis_core::PropKind::String),
        ("version", aylis_core::PropKind::String),
        ("system", aylis_core::PropKind::String),
        ("thread", aylis_core::PropKind::String),
        ("message", aylis_core::PropKind::String),
        ("location", aylis_core::PropKind::String),
        ("backtrace", aylis_core::PropKind::String),
    ],
};

impl aylis_core::EventValue for CrashReportEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&CRASH_REPORT_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

impl From<ExceptionEvent> for aylis_core::Exception {
    fn from(e: ExceptionEvent) -> Self {
        aylis_core::Exception { message: e.message, path: e.path, event: e.event }
    }
}

// ---------------------------------------------------------------------------
// EventInterceptor

/// Onde um `EventInterceptor` vale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterceptScope {
    /// Só os componentes do form onde ele está.
    #[default]
    Form,
    /// Os componentes de todos os forms.
    Application,
}

impl PropEnum for InterceptScope {
    const NAMES: &'static [&'static str] = &["form", "application"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Form, Self::Application].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Recebe num lugar só os eventos de qualquer componente do form (ou da aplicação, com
/// `scope = application`), antes do handler: `on_intercept` traz o form, o componente, o
/// evento, os argumentos e o handler ligado, e pode cancelar (`ui.cancel_event()`
/// ou a exceção com mensagem); `after_intercept` roda depois do handler.
/// `events` e `classes` filtram (nomes separados por `;`; vazio = todos, menos os contínuos,
/// como mover o mouse). Veja `aylis_core` (`intercept.rs`) para a ordem e o backend remoto.
pub struct EventInterceptor {
    /// Onde vale: `form` (só os componentes do form dele) ou `application` (todos os forms).
    pub scope: InterceptScope,
    /// Os eventos interceptados, separados por `;` (`on_click;on_change`); vazio: todos, menos
    /// os contínuos (como mover o mouse).
    pub events: String,
    /// As classes interceptadas, separadas por `;` (`Button;Edit`); vazio: todas.
    pub classes: String,
    /// Intercepta; desligado, os eventos passam direto.
    pub enabled: bool,
    /// Um número livre para o código (não muda nada).
    pub tag: i64,
}

impl Default for EventInterceptor {
    fn default() -> Self {
        Self { scope: InterceptScope::Form, events: String::new(), classes: String::new(), enabled: true, tag: 0 }
    }
}

impl Component for EventInterceptor {
    fn class_name(&self) -> &'static str {
        "EventInterceptor"
    }

    properties! {
        scope: InterceptScope => "Behavior",
        events: String as List => "Behavior",
        classes: String as List => "Behavior",
        enabled: bool => "Behavior",
        tag: i64 => "Misc";
        events: on_intercept, after_intercept
    }
}

// ---------------------------------------------------------------------------
// BusyWatcher

/// O que a tela mostra enquanto o backend está ocupado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BusyAction {
    /// O cursor de espera e, depois de uns 3 s, o indicador do aylis.
    #[default]
    Default,
    /// O `busy_form` (um form com o progresso, a animação, o que for).
    Form,
    /// Nada visível (a entrada continua recusada, com `block_input`).
    None,
}

impl PropEnum for BusyAction {
    const NAMES: &'static [&'static str] = &["default", "form", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Form, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A espera pelo backend em outro processo (não visual, no form principal): o que a tela faz
/// quando um handler do backend passa do `delay` sem terminar. Sem ele, o padrão é o cursor de
/// espera e, depois de uns 3 s, um indicador discreto. Conveniência para quem não pôs o
/// trabalho pesado numa thread (veja `docs/threads.md`). `on_busy_start` roda antes de
/// mostrar (recusar, `ui.refuse("")`, pula o `busy_form`) e `on_busy_end` depois de esconder,
/// do lado da tela (em Rust ou no próprio `busy_form`).
pub struct BusyWatcher {
    /// Quanto esperar antes de mostrar, em milissegundos.
    pub delay: i64,
    /// O que mostrar enquanto espera: `default` (o cursor de espera e, depois de uns 3 s, o
    /// indicador), `form` (o `busy_form`) ou `none` (nada visível).
    pub action: BusyAction,
    /// O form mostrado com `action = form`.
    pub busy_form: Option<ComponentId>,
    /// Recusa o clique (e guarda as teclas) enquanto o backend está ocupado.
    pub block_input: bool,
    /// O `busy_form` fica pelo menos isto à mostra (sem piscar), em milissegundos.
    pub min_visible: i64,
}

impl Default for BusyWatcher {
    fn default() -> Self {
        Self { delay: 1000, action: BusyAction::Default, busy_form: None, block_input: true, min_visible: 300 }
    }
}

impl Component for BusyWatcher {
    fn class_name(&self) -> &'static str {
        "BusyWatcher"
    }

    properties! {
        delay: i64 [min(0.0), max(3600000.0)] => "Behavior",
        action: BusyAction => "Behavior",
        busy_form: Option<ComponentId> => "Behavior",
        block_input: bool => "Behavior",
        min_visible: i64 [min(0.0), max(3600000.0)] => "Behavior";
        events: on_busy_start: (), on_busy_end: ()
    }
}

// ---------------------------------------------------------------------------
// Os registros dos eventos

/// O registro que um evento leva no `args`: o JSON no `Text` (ou num valor texto).
fn from_event<T: serde::de::DeserializeOwned>(args: &EventArgs) -> Option<T> {
    match args {
        EventArgs::Text(t) | EventArgs::Value(aylis_core::PropValue::String(t)) => serde_json::from_str(t).ok(),
        _ => None,
    }
}

/// O valor de um campo no [`NotificationEvent`].
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NotificationInputValue {
    pub id: String,
    pub value: String,
}

/// O registro do [`NotificationInputValue`].
pub const NOTIFICATION_INPUT_VALUE: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationInputValue",
    fields: &[("id", aylis_core::PropKind::String), ("value", aylis_core::PropKind::String)],
};

/// O toque numa notificação (o `on_click` e o `on_action` da `Notification`, o
/// `on_notification` do `ApplicationEvents`): qual notificação (`id`, o que o `show` devolveu, e
/// a `tag` do app), o botão (`action`; vazio no corpo), o caminho do componente que mostrou e
/// os campos preenchidos.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NotificationEvent {
    pub id: i64,
    pub tag: String,
    pub action: String,
    pub component: String,
    pub inputs: Vec<NotificationInputValue>,
}

impl NotificationEvent {
    /// O valor do campo `id` (vazio se não veio).
    pub fn input(&self, id: &str) -> &str {
        self.inputs.iter().find(|i| i.id == id).map_or("", |i| i.value.as_str())
    }
}

/// O registro do [`NotificationEvent`] no acesso tipado.
pub const NOTIFICATION_EVENT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationEvent",
    fields: &[
        ("id", aylis_core::PropKind::Int),
        ("tag", aylis_core::PropKind::String),
        ("action", aylis_core::PropKind::String),
        ("component", aylis_core::PropKind::String),
        ("inputs", aylis_core::PropKind::RecordList(&NOTIFICATION_INPUT_VALUE)),
    ],
};

impl aylis_core::EventValue for NotificationEvent {
    const ARG: aylis_core::EventArg = aylis_core::EventArg::Value(aylis_core::PropKind::Record(&NOTIFICATION_EVENT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        from_event(args)
    }
}

