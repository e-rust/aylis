//! O que o sistema conta ao app enquanto ele roda: o tema claro ou escuro, o movimento reduzido,
//! o "não perturbe", a rede, a suspensão e o tempo sem uso do computador.
//!
//! A plataforma lê o estado ao abrir e manda cada mudança por [`Ui::system_event`], quando o
//! sistema avisa (sem intervalo: parado não gasta). O núcleo guarda e dispara os eventos do
//! `ApplicationEvents` (`on_suspend`, `on_resume`, `on_appearance_change`, `on_network_change`,
//! `on_do_not_disturb_change`, `on_devices_change`). O que o sistema não informa fica no padrão
//! (claro, sem movimento reduzido, sem "não perturbe", a rede com internet).
//!
//! O fim da sessão é síncrono (o sistema espera a resposta dentro da mensagem dele): a
//! plataforma chama [`Ui::session_ending`] (o `on_session_ending`, que pode recusar) e
//! [`Ui::session_end`] (o `on_session_end`, a última chance de gravar) direto, sem fila.
//!
//! O tema pode seguir o sistema ([`ThemeMode::System`]): ao mudar a aparência, o `Ui` troca o
//! tema pela versão clara ou escura da mesma família (ou pelo par dado em
//! [`Ui::set_theme_variants`]).
//!
//! O movimento reduzido vale por padrão nas transições de página e de form e no `Lottie` do
//! Aylis (decidido em 01/12: a acessibilidade do sistema manda); o app força com
//! [`Ui::set_motion_preference`] (o `reduced_motion` do `ApplicationEvents`).

use std::sync::Arc;

use crate::platform::Appearance;
use crate::theme::Theme;
use crate::ui::Ui;
use crate::{EventArgs, PropValue};

/// O estado da rede (a `Ui::network_state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NetworkState {
    /// Sem rede.
    None,
    /// Com rede, sem internet (a rede local, o portal de login do hotel).
    Local,
    /// Com internet (o padrão onde o sistema não informa).
    #[default]
    Internet,
}

impl crate::prop::PropEnum for NetworkState {
    const NAMES: &'static [&'static str] = &["none", "local", "internet"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Local, Self::Internet].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O tipo da conexão (o `kind` do componente `Network`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NetworkKind {
    /// Sem conexão (ou o sistema não diz).
    #[default]
    None,
    Wifi,
    /// A rede do celular.
    Cellular,
    Ethernet,
    /// Outra (VPN, Bluetooth, USB).
    Other,
}

impl crate::prop::PropEnum for NetworkKind {
    const NAMES: &'static [&'static str] = &["none", "wifi", "cellular", "ethernet", "other"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Wifi, Self::Cellular, Self::Ethernet, Self::Other].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// De onde vem o tema claro ou escuro (o `theme_mode` do `ApplicationEvents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    /// O do projeto, como está (o padrão: os forms existentes não mudam).
    #[default]
    Project,
    Light,
    Dark,
    /// Segue o sistema, e troca quando ele troca.
    System,
}

impl crate::prop::PropEnum for ThemeMode {
    const NAMES: &'static [&'static str] = &["project", "light", "dark", "system"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Project, Self::Light, Self::Dark, Self::System].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O movimento das animações do Aylis (o `reduced_motion` do `ApplicationEvents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MotionPreference {
    /// O que o sistema diz (o padrão).
    #[default]
    System,
    /// Sempre reduzido.
    Reduced,
    /// Sempre completo, mesmo com o sistema pedindo menos.
    Full,
}

impl crate::prop::PropEnum for MotionPreference {
    const NAMES: &'static [&'static str] = &["system", "reduced", "full"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::System, Self::Reduced, Self::Full].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O vidro dos temas (o iOS 26, o `material` do estilo): desfocado ou só translúcido (o
/// `glass_effect` do `ApplicationEvents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GlassEffect {
    /// O que o sistema diz (o padrão): sem desfoque com a transparência reduzida.
    #[default]
    System,
    /// Sempre desfocado.
    Blur,
    /// Nunca desfocado: uma cor quase opaca, que não custa a cada quadro da rolagem.
    Translucent,
}

impl crate::prop::PropEnum for GlassEffect {
    const NAMES: &'static [&'static str] = &["system", "blur", "translucent"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::System, Self::Blur, Self::Translucent].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// A mensagem que os componentes `Network` recebem quando a rede muda (eles releem o tipo da
/// conexão e avisam no `on_change`).
pub struct NetworkChanged(pub NetworkState);

/// O que a plataforma conta ([`Ui::system_event`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    /// O computador vai dormir (ou hibernar).
    Suspend,
    /// Voltou de dormir.
    Resume,
    /// O app saiu da frente no celular (a tela de início, outro app, a tela apagada).
    Background,
    /// O app voltou para a frente no celular.
    Foreground,
    /// O tema claro ou escuro do sistema (ao abrir e quando muda).
    Appearance(Appearance),
    /// O sistema pede menos movimento (ao abrir e quando muda).
    ReducedMotion(bool),
    /// O "não perturbe" (ao abrir e quando muda, onde o sistema avisa).
    DoNotDisturb(bool),
    /// A rede (ao abrir e quando muda).
    Network(NetworkState),
    /// Um aparelho entrou ou saiu (USB, áudio, câmera), ou mudou a saída ou a entrada de som
    /// padrão. As rajadas se juntam num
    /// `on_devices_change` só (veja [`DEVICES_SETTLE_MS`]).
    Devices,
}

/// A mensagem que todos os componentes recebem quando os aparelhos mudam (depois de juntar a
/// rajada): quem guarda uma lista de aparelhos (as saídas de áudio, as câmeras) relê.
pub struct DevicesChanged;

/// Quanto o aviso dos aparelhos espera outros antes de disparar: ligar um fone USB gera uma
/// rajada de avisos do sistema (o aparelho, o áudio, o microfone), e o app recebe um evento só.
pub const DEVICES_SETTLE_MS: u64 = 500;

#[derive(Default)]
pub(crate) struct SystemState {
    appearance: Option<Appearance>,
    reduced_motion: Option<bool>,
    do_not_disturb: Option<bool>,
    network: Option<NetworkState>,
    suspended: bool,
    /// O app está em segundo plano (celular).
    in_background: bool,
    motion: MotionPreference,
    glass: GlassEffect,
    dialogs_in_window: bool,
    theme_mode: ThemeMode,
    /// O par claro/escuro do `ThemeMode::System` (sem ele, a família do tema de agora).
    variants: Option<(Arc<Theme>, Arc<Theme>)>,
    /// O tema do projeto, guardado ao sair do `Project` (volta a ele).
    project_theme: Option<Arc<Theme>>,
    /// O limite do `on_idle` (segundos; 0: desligado) e se já avisou o ocioso.
    idle_threshold: f64,
    idle_now: bool,
    /// Um `on_idle` agendado (para não agendar dois).
    idle_scheduled: bool,
    /// Uma conferência do "não perturbe" agendada (para não agendar duas).
    dnd_scheduled: bool,
    /// Um `on_devices_change` agendado (a rajada sendo juntada).
    devices_scheduled: bool,
    /// A plataforma avisa os aparelhos que entram e saem.
    devices_notified: bool,
    /// Alguém quer saber dos aparelhos de som ([`Ui::watch_sound_devices`]).
    sound_watched: bool,
}

/// De quanto em quanto tempo o "não perturbe" é conferido enquanto alguém ouve o
/// `on_do_not_disturb_change`: a apresentação e o jogo em tela cheia não avisam o app (no
/// Windows, não vem o `WM_SETTINGCHANGE`), e o estado só se sabe perguntando.
const DO_NOT_DISTURB_EVERY_MS: u64 = 5000;

impl Ui {
    fn system_state(&mut self) -> &mut SystemState {
        self.extension::<SystemState>()
    }

    fn system_state_ref(&self) -> Option<&SystemState> {
        self.extension_ref::<SystemState>()
    }

    /// A plataforma conta o que mudou no sistema: o estado é guardado e o `ApplicationEvents`
    /// avisa (só quando muda de fato).
    pub fn system_event(&mut self, event: SystemEvent) {
        let fire = |ui: &mut Ui, name: &str, args: EventArgs| {
            for app in ui.application_events() {
                ui.fire(app, name, &args);
            }
        };
        match event {
            SystemEvent::Suspend => {
                if !std::mem::replace(&mut self.system_state().suspended, true) {
                    fire(self, "on_suspend", EventArgs::None);
                }
            }
            SystemEvent::Resume => {
                if std::mem::replace(&mut self.system_state().suspended, false) {
                    fire(self, "on_resume", EventArgs::None);
                }
            }
            SystemEvent::Background => {
                if !std::mem::replace(&mut self.system_state().in_background, true) {
                    fire(self, "on_background", EventArgs::None);
                }
            }
            SystemEvent::Foreground => {
                if std::mem::replace(&mut self.system_state().in_background, false) {
                    fire(self, "on_foreground", EventArgs::None);
                }
            }
            SystemEvent::Appearance(a) => {
                let before = self.system_state().appearance.replace(a);
                if before != Some(a) {
                    self.apply_theme_mode();
                    if before.is_some() {
                        fire(self, "on_appearance_change", EventArgs::Value(PropValue::Enum(appearance_name(a).into())));
                    }
                }
            }
            SystemEvent::ReducedMotion(on) => {
                if self.system_state().reduced_motion.replace(on) != Some(on) {
                    self.request_repaint();
                }
            }
            SystemEvent::DoNotDisturb(on) => {
                let before = self.system_state().do_not_disturb.replace(on);
                if before.is_some_and(|b| b != on) {
                    fire(self, "on_do_not_disturb_change", EventArgs::Value(PropValue::Bool(on)));
                }
                self.watch_do_not_disturb();
            }
            SystemEvent::Network(n) => {
                let before = self.system_state().network.replace(n);
                if before.is_some_and(|b| b != n) {
                    fire(self, "on_network_change", EventArgs::Value(PropValue::Enum(crate::prop::PropEnum::name(n).into())));
                    let watchers: Vec<_> = self.components().filter(|&c| self.class_name(c) == Some("Network")).collect();
                    for c in watchers {
                        self.send_message(c, &NetworkChanged(n));
                    }
                }
            }
            SystemEvent::Devices => self.schedule_devices_change(),
        }
        self.process_events();
    }

    /// Junta a rajada de avisos dos aparelhos: o primeiro agenda, os outros até o prazo entram
    /// no mesmo `on_devices_change`.
    fn schedule_devices_change(&mut self) {
        if std::mem::replace(&mut self.system_state().devices_scheduled, true) {
            return;
        }
        self.set_timeout(DEVICES_SETTLE_MS, |ui| {
            ui.system_state().devices_scheduled = false;
            for app in ui.application_events() {
                ui.fire(app, "on_devices_change", &EventArgs::None);
            }
            // Raro (um aparelho ligado): todos os componentes, para quem guarda uma lista.
            let all: Vec<_> = ui.components().collect();
            for c in all {
                ui.send_message(c, &DevicesChanged);
            }
            ui.process_events();
        });
    }

    /// A plataforma diz que avisa os aparelhos que entram e saem ([`SystemEvent::Devices`]):
    /// quem conferia a lista de tempos em tempos para de conferir.
    pub fn set_devices_notified(&mut self, on: bool) {
        self.system_state().devices_notified = on;
    }

    /// A plataforma avisa os aparelhos que entram e saem (sem ela, quem quer saber confere de
    /// tempos em tempos).
    pub fn devices_notified(&self) -> bool {
        self.system_state_ref().is_some_and(|s| s.devices_notified)
    }

    /// Alguém quer saber dos aparelhos de som (um handler do `on_devices_change`, o `AudioOutput`,
    /// o `Microphone`): a plataforma passa a ouvir o sistema de som (a troca da saída e da entrada
    /// padrão, os aparelhos virtuais e os de rede), que o aviso dos aparelhos físicos não conta.
    /// Só a pedido, para o app que não usa não abrir uma conexão com o servidor de som.
    pub fn watch_sound_devices(&mut self) {
        if !self.design_mode() {
            self.system_state().sound_watched = true;
        }
    }

    /// Alguém pediu o aviso do sistema de som ([`Ui::watch_sound_devices`]).
    pub fn sound_devices_watched(&self) -> bool {
        self.system_state_ref().is_some_and(|s| s.sound_watched)
    }

    /// O sistema vai encerrar a sessão (desligar, reiniciar, sair da conta) e pergunta se pode: o
    /// `on_session_ending` de cada `ApplicationEvents`, na hora (o sistema espera a resposta). A
    /// recusa (o erro do handler) volta como erro, com a mensagem que o sistema mostra na tela
    /// dos apps que seguram o desligamento; o usuário ainda pode forçar. O handler que adia a
    /// resposta não segura (o sistema não espera): vale como aceito.
    pub fn session_ending(&mut self) -> Result<(), String> {
        let mut refused: Option<String> = None;
        for app in self.application_events() {
            if let crate::question::Asked::Answered(crate::question::Answer::Refused(message)) = self.ask(app, "on_session_ending", &EventArgs::None) {
                refused.get_or_insert(message);
            }
        }
        self.process_events();
        match refused {
            Some(message) if message.trim().is_empty() => Err(crate::messages::t("O app pediu para não encerrar a sessão.")),
            Some(message) => Err(message),
            None => Ok(()),
        }
    }

    /// A sessão vai acabar de fato: o `on_session_end` de cada `ApplicationEvents`, na hora (a
    /// última chance de gravar; o Windows dá uns 5 s e encerra o processo).
    pub fn session_end(&mut self) {
        for app in self.application_events() {
            self.fire(app, "on_session_end", &EventArgs::None);
        }
        self.process_events();
    }

    /// O processo roda como administrador (no Windows, o token elevado pelo UAC; no Linux, o
    /// root). `false` onde não se sabe (o celular, o navegador).
    pub fn is_elevated(&self) -> bool {
        self.services().desktop.as_ref().is_some_and(|d| d.is_elevated())
    }

    /// Reabre o app como administrador (no Windows, o UAC), com `args` (cada um inteiro, sem
    /// shell), e encerra este. A instância única (`single_instance`) é solta antes, para a cópia
    /// nova ser a primeira, e volta se o usuário recusar. Recusado o UAC (ou fora do Windows), o
    /// erro, e este continua aberto.
    pub fn relaunch_elevated(&mut self, args: &[String]) -> Result<(), String> {
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.relaunch_elevated(args)?,
            None => return Err(crate::messages::t("Abrir como administrador não existe nesta plataforma.")),
        }
        self.terminate();
        Ok(())
    }

    /// Abre `program` com `args` como administrador (o UAC no Windows), sem encerrar este app (o
    /// instalador da atualização para todos). Recusado, o erro.
    pub fn run_elevated(&mut self, program: &str, args: &[String]) -> Result<(), String> {
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.run_elevated(program, args),
            None => Err(crate::messages::t("Abrir como administrador não existe nesta plataforma.")),
        }
    }

    /// O tema claro ou escuro do sistema (`Light` onde ele não informa).
    pub fn system_appearance(&self) -> Appearance {
        self.system_state_ref()
            .and_then(|s| s.appearance)
            .or_else(|| self.services().screen.as_ref().map(|s| s.appearance()))
            .unwrap_or_default()
    }

    /// O movimento reduzido valendo agora: o que o app forçou ou o que o sistema pede. As
    /// transições e o `Lottie` do Aylis respeitam.
    pub fn reduced_motion(&self) -> bool {
        let s = self.system_state_ref();
        match s.map(|s| s.motion).unwrap_or_default() {
            MotionPreference::Reduced => true,
            MotionPreference::Full => false,
            MotionPreference::System => s.and_then(|s| s.reduced_motion).unwrap_or(false),
        }
    }

    /// O sistema pede menos movimento (sem o que o app forçou).
    pub fn system_reduced_motion(&self) -> bool {
        self.system_state_ref().and_then(|s| s.reduced_motion).unwrap_or(false)
    }

    /// O app força o movimento (`Reduced`, `Full`) ou segue o sistema (`System`, o padrão).
    pub fn set_motion_preference(&mut self, preference: MotionPreference) {
        self.system_state().motion = preference;
        self.request_repaint();
    }

    pub fn motion_preference(&self) -> MotionPreference {
        self.system_state_ref().map(|s| s.motion).unwrap_or_default()
    }

    /// O app escolhe o vidro (`Blur`, `Translucent`) ou segue o sistema (`System`, o padrão).
    pub fn set_glass_effect(&mut self, effect: GlassEffect) {
        if std::mem::replace(&mut self.system_state().glass, effect) != effect {
            self.invalidate();
        }
    }

    pub fn glass_effect(&self) -> GlassEffect {
        self.system_state_ref().map(|s| s.glass).unwrap_or_default()
    }

    /// As caixas de mensagem do Aylis (`MessageDialog`, `message_dlg`, `confirm`, `prompt`) abrem
    /// como um cartão dentro da janela ativa, com o resto escurecido, e não numa janela própria (o
    /// `dialogs_in_window` do `ApplicationEvents`; desligado por padrão).
    pub fn set_dialogs_in_window(&mut self, on: bool) {
        self.system_state().dialogs_in_window = on;
    }

    pub fn dialogs_in_window(&self) -> bool {
        self.system_state_ref().is_some_and(|s| s.dialogs_in_window)
    }

    /// O vidro desfoca o que está atrás: o que o app escolheu ou, sem escolha, a transparência
    /// do sistema ([`Ui::system_transparency`]).
    pub fn glass_blurs(&self) -> bool {
        match self.glass_effect() {
            GlassEffect::System => self.system_transparency(),
            GlassEffect::Blur => true,
            GlassEffect::Translucent => false,
        }
    }

    /// O "não perturbe" do sistema agora (o modo de foco, a apresentação, o jogo em tela
    /// cheia): o app deixa de mostrar avisos. `false` onde o sistema não informa.
    pub fn do_not_disturb(&self) -> bool {
        self.services()
            .desktop
            .as_ref()
            .and_then(|d| d.do_not_disturb())
            .or_else(|| self.system_state_ref().and_then(|s| s.do_not_disturb))
            .unwrap_or(false)
    }

    /// A rede agora: `none`, `local` (sem internet) ou `internet` (o padrão onde o sistema não
    /// informa).
    pub fn network_state(&self) -> NetworkState {
        self.system_state_ref().and_then(|s| s.network).unwrap_or_default()
    }

    /// A plataforma avisa as mudanças da rede (sem ela, quem quer saber confere de tempos em
    /// tempos).
    pub fn network_notified(&self) -> bool {
        self.system_state_ref().is_some_and(|s| s.network.is_some())
    }

    /// O computador está dormindo (entre o `on_suspend` e o `on_resume`).
    pub fn suspended(&self) -> bool {
        self.system_state_ref().is_some_and(|s| s.suspended)
    }

    /// Há quantos segundos ninguém mexe no computador (teclado, mouse, toque, em qualquer
    /// programa). 0 onde o sistema não informa.
    pub fn idle_seconds(&self) -> f64 {
        self.services().desktop.as_ref().and_then(|d| d.idle_seconds()).unwrap_or(0.0)
    }

    /// Liga o `on_idle` do `ApplicationEvents`: `true` quando o computador fica `seconds` sem
    /// uso, `false` quando alguém volta (0: desligado). Confere só quando o limite pode ter
    /// passado (e, ocioso, uma vez por segundo, para ver a volta).
    pub fn set_idle_threshold(&mut self, seconds: f64) {
        let s = self.system_state();
        s.idle_threshold = if seconds.is_finite() { seconds.max(0.0) } else { 0.0 };
        s.idle_now = false;
        self.schedule_idle_check();
    }

    pub fn idle_threshold(&self) -> f64 {
        self.system_state_ref().map_or(0.0, |s| s.idle_threshold)
    }

    /// Enquanto um `ApplicationEvents` ouve o `on_do_not_disturb_change` (e o sistema informa o
    /// estado), confere de tempos em tempos; sem quem ouça, o timer para (parado não gasta).
    pub(crate) fn watch_do_not_disturb(&mut self) {
        if self.system_state_ref().is_some_and(|s| s.dnd_scheduled) {
            return;
        }
        let listened = self.application_events().into_iter().any(|a| self.has_handler(a, "on_do_not_disturb_change"));
        if !listened || self.services().desktop.as_ref().and_then(|d| d.do_not_disturb()).is_none() {
            return;
        }
        self.system_state().dnd_scheduled = true;
        self.set_timeout(DO_NOT_DISTURB_EVERY_MS, |ui| {
            ui.system_state().dnd_scheduled = false;
            // (o `system_event` agenda a próxima)
            if let Some(on) = ui.services().desktop.as_ref().and_then(|d| d.do_not_disturb()) {
                ui.system_event(SystemEvent::DoNotDisturb(on));
            }
        });
    }

    fn schedule_idle_check(&mut self) {
        let (threshold, idle_now, scheduled) = {
            let s = self.system_state();
            (s.idle_threshold, s.idle_now, s.idle_scheduled)
        };
        if threshold <= 0.0 || scheduled {
            return;
        }
        let idle = self.idle_seconds();
        let wait = if idle_now { 1.0 } else { (threshold - idle).max(0.25) };
        self.system_state().idle_scheduled = true;
        self.set_timeout((wait * 1000.0).ceil() as u64, |ui| {
            ui.system_state().idle_scheduled = false;
            ui.check_idle();
        });
    }

    /// Confere o tempo sem uso e avisa a passagem do limite (para os dois lados).
    pub fn check_idle(&mut self) {
        let threshold = self.idle_threshold();
        if threshold <= 0.0 {
            return;
        }
        let idle = self.idle_seconds() >= threshold;
        if std::mem::replace(&mut self.system_state().idle_now, idle) != idle {
            for app in self.application_events() {
                self.fire(app, "on_idle", &EventArgs::Value(PropValue::Bool(idle)));
            }
            self.process_events();
        }
        self.schedule_idle_check();
    }

    /// O tema segue o projeto (o padrão), fica claro, escuro, ou segue o sistema.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        let before = std::mem::replace(&mut self.system_state().theme_mode, mode);
        if before == ThemeMode::Project && mode != ThemeMode::Project {
            let theme = self.shared_theme();
            self.system_state().project_theme = Some(theme);
        }
        if mode == ThemeMode::Project {
            if let Some(theme) = self.system_state().project_theme.take() {
                self.set_shared_theme(theme);
            }
            return;
        }
        self.apply_theme_mode();
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.system_state_ref().map(|s| s.theme_mode).unwrap_or_default()
    }

    /// O par de temas do `ThemeMode::System` (sem ele, a versão clara ou escura da família do
    /// tema do projeto, entre os temas do Aylis).
    pub fn set_theme_variants(&mut self, light: Theme, dark: Theme) {
        self.system_state().variants = Some((Arc::new(light), Arc::new(dark)));
        // O par novo vale já, também de um escuro para outro escuro.
        self.apply_theme_variant(true);
    }

    /// Põe o tema que o modo pede (claro, escuro, o do sistema).
    fn apply_theme_mode(&mut self) {
        self.apply_theme_variant(false);
    }

    /// `changed`: o par de temas mudou, e o tema é posto mesmo com o claro ou escuro de antes.
    fn apply_theme_variant(&mut self, changed: bool) {
        let dark = match self.theme_mode() {
            ThemeMode::Project => return,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => self.system_appearance() == Appearance::Dark,
        };
        if !changed && self.theme().dark == dark {
            return;
        }
        let base = self.system_state_ref().and_then(|s| s.project_theme.clone()).unwrap_or_else(|| self.shared_theme());
        let chosen = match self.system_state_ref().and_then(|s| s.variants.clone()) {
            Some((light, dark_theme)) => Some(if dark { dark_theme } else { light }),
            None => crate::themes::of_family(base.family_name(), dark).filter(|t| t.dark == dark).map(|t| Arc::new(t.clone())),
        };
        if let Some(theme) = chosen {
            self.set_shared_theme(theme);
        }
    }
}

/// O nome da aparência no evento (`light`, `dark`).
pub fn appearance_name(a: Appearance) -> &'static str {
    match a {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    }
}

/// Os itens de um array de textos do JSON (`["a", "b;c"]`; um número entra como texto); `None` no
/// que não é um array desses.
pub(crate) fn parse_strings(text: &str) -> Option<Vec<String>> {
    let mut rest = text.trim().strip_prefix('[')?.strip_suffix(']')?.trim_start();
    let mut out = Vec::new();
    while !rest.is_empty() {
        if let Some(quoted) = rest.strip_prefix('"') {
            let (item, after) = quoted_text(quoted)?;
            out.push(item);
            rest = after.trim_start();
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            out.push(rest[..end].trim().parse::<f64>().ok()?.to_string());
            rest = &rest[end..];
        }
        if rest.is_empty() {
            break;
        }
        // Depois da vírgula tem de vir outro item.
        rest = rest.strip_prefix(',')?.trim_start();
        if rest.is_empty() {
            return None;
        }
    }
    Some(out)
}

/// O texto até a aspa que fecha, com os escapes do JSON, e o que vem depois dela.
fn quoted_text(text: &str) -> Option<(String, &str)> {
    let mut item = String::new();
    let mut chars = text.char_indices();
    let mut high: Option<u32> = None;
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((item, &text[at + 1..])),
            '\\' => match chars.next()?.1 {
                'n' => item.push('\n'),
                't' => item.push('\t'),
                'r' => item.push('\r'),
                'b' => item.push('\u{8}'),
                'f' => item.push('\u{c}'),
                'u' => {
                    let mut code = 0;
                    for _ in 0..4 {
                        code = code * 16 + chars.next()?.1.to_digit(16)?;
                    }
                    // Um emoji vem em duas metades.
                    match (high.take(), code) {
                        (_, 0xD800..=0xDBFF) => high = Some(code),
                        (Some(h), 0xDC00..=0xDFFF) => item.extend(char::from_u32(0x10000 + ((h - 0xD800) << 10) + (code - 0xDC00))),
                        _ => item.extend(char::from_u32(code)),
                    }
                }
                other => item.push(other),
            },
            other => item.push(other),
        }
    }
    None
}

/// Uma lista de textos como array do JSON.
pub(crate) fn strings_json(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|i| crate::platform::json_quote(i)).collect::<Vec<_>>().join(","))
}
