//! O sistema e os outros programas vistos pelo app: as teclas modificadoras apertadas agora
//! ([`Ui::modifier_keys`]), o programa em primeiro plano em tela cheia
//! ([`Ui::foreground_fullscreen`]), as janelas de topo dos outros programas e a imagem de uma
//! delas ([`Ui::system_windows`], [`Ui::capture_system_window`]), a imagem de um cursor do
//! sistema ([`Ui::system_cursor_image`]) e a escala do sistema ([`Ui::system_scale`]).
//!
//! Quem sabe é a plataforma ([`DesktopService`](crate::DesktopService)); sem ela, o padrão que
//! degrada: as teclas da última entrada, sem tela cheia, nenhuma janela, o cursor com largura 0
//! e a escala do monitor principal. O componente `Screen` dá tudo pelo nome.

use crate::activity::Activity;
use crate::event::Modifiers;
use crate::platform::CursorShape;
use crate::prop::{PropKind, RecordInfo};
use crate::ui::Ui;

/// O registro das teclas modificadoras no acesso tipado (o `Screen.modifier_keys`).
pub const MODIFIER_KEYS_RECORD: RecordInfo = RecordInfo {
    name: "ModifierKeys",
    fields: &[("ctrl", PropKind::Bool), ("shift", PropKind::Bool), ("alt", PropKind::Bool), ("meta", PropKind::Bool)],
};

/// As teclas modificadoras em JSON (o `Screen.modifier_keys`): `meta` é a Windows / Command.
pub fn modifier_keys_json(m: &Modifiers) -> String {
    format!("{{\"ctrl\":{},\"shift\":{},\"alt\":{},\"meta\":{}}}", m.ctrl, m.shift, m.alt, m.meta)
}

/// O registro de uma janela de outro programa no acesso tipado (o `Screen.system_windows`).
pub const SYSTEM_WINDOW_RECORD: RecordInfo = RecordInfo {
    name: "SystemWindow",
    fields: &[
        ("id", PropKind::Int),
        ("title", PropKind::String),
        ("process", PropKind::String),
        ("process_id", PropKind::Int),
        ("class", PropKind::String),
        ("x", PropKind::Int),
        ("y", PropKind::Int),
        ("width", PropKind::Int),
        ("height", PropKind::Int),
        ("client_x", PropKind::Int),
        ("client_y", PropKind::Int),
        ("client_width", PropKind::Int),
        ("client_height", PropKind::Int),
        ("monitor", PropKind::Int),
        ("minimized", PropKind::Bool),
    ],
};

/// Uma janela de topo de outro programa, à vista (a lista do Alt+Tab).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemWindow {
    /// O identificador do sistema (no Windows, o `HWND`): o que o
    /// [`Ui::capture_system_window`] pede. Vale enquanto a janela existir.
    pub id: u64,
    pub title: String,
    /// O nome do executável (`notepad.exe`), o do próprio app também num da loja do Windows (a
    /// moldura dele é de outro processo); vazio onde o sistema não deixa ver.
    pub process: String,
    pub process_id: u32,
    /// A classe da janela, que diz de que app ela é mesmo quando o título muda: o `WM_CLASS` no
    /// X11 (a parte da classe, como `firefox`), o nome da classe no Windows (`Chrome_WidgetWin_1`);
    /// vazio no macOS.
    pub class: String,
    /// A área à vista, em pixels físicos da área de trabalho (sem a sombra); minimizada, a de
    /// quando ela voltar.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// A área do conteúdo (sem a barra de título e as bordas), nos mesmos pixels. Largura 0: o
    /// sistema não diz (o macOS, a janela minimizada).
    pub client_x: i32,
    pub client_y: i32,
    pub client_width: u32,
    pub client_height: u32,
    pub minimized: bool,
}

impl SystemWindow {
    /// Em JSON (o `Screen.system_windows`), com o índice do monitor onde está o centro dela (-1
    /// fora dos monitores conhecidos).
    pub fn to_json(&self, monitor: Option<usize>) -> String {
        format!(
            "{{\"id\":{},\"title\":{},\"process\":{},\"process_id\":{},\"class\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{},\"client_x\":{},\"client_y\":{},\"client_width\":{},\"client_height\":{},\"monitor\":{},\"minimized\":{}}}",
            self.id,
            crate::platform::json_quote(&self.title),
            crate::platform::json_quote(&self.process),
            self.process_id,
            crate::platform::json_quote(&self.class),
            self.x,
            self.y,
            self.width,
            self.height,
            self.client_x,
            self.client_y,
            self.client_width,
            self.client_height,
            monitor.map_or(-1, |m| m as i64),
            self.minimized
        )
    }
}

/// O registro da imagem de um cursor do sistema no acesso tipado (o `Screen.system_cursor_image`).
pub const SYSTEM_CURSOR_IMAGE_RECORD: RecordInfo = RecordInfo {
    name: "SystemCursorImage",
    fields: &[("png", PropKind::String), ("width", PropKind::Int), ("height", PropKind::Int), ("hot_x", PropKind::Int), ("hot_y", PropKind::Int)],
};

/// A imagem de um cursor do sistema: os pixels RGBA (sem pré-multiplicar) e o ponto de clique.
/// Largura 0: o sistema não dá (ou a forma `none`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemCursorImage {
    pub width: u32,
    pub height: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub rgba: Vec<u8>,
}

impl SystemCursorImage {
    /// Em JSON (o `Screen.system_cursor_image`): o PNG em base64 (vazio sem imagem).
    pub fn to_json(&self) -> String {
        let png = crate::image::encode_png(self.width, self.height, &self.rgba).map(|p| crate::image::encode_base64(&p)).unwrap_or_default();
        format!("{{\"png\":\"{png}\",\"width\":{},\"height\":{},\"hot_x\":{},\"hot_y\":{}}}", self.width, self.height, self.hot_x, self.hot_y)
    }
}

/// As teclas da última entrada que o `Ui` viu (tecla, mouse, roda).
#[derive(Default)]
struct LastModifiers(Modifiers);

/// O que a captura de janela devolve, na thread da tela.
type WindowCaptureDone = Box<dyn FnOnce(&mut Ui, Result<crate::Image, String>)>;

/// As capturas de janela esperando a resposta da plataforma.
#[derive(Default)]
struct WindowCaptureWaits {
    next: u64,
    waits: Vec<(u64, WindowCaptureDone)>,
}

impl Ui {
    /// Guarda as teclas modificadoras de uma entrada (chamado a cada uma, pelo `report`).
    pub(crate) fn note_modifiers(&mut self, activity: &Activity<'_>) {
        let modifiers = match activity {
            Activity::PointerDown { event, .. } | Activity::PointerUp { event, .. } | Activity::PointerMove { event, .. } => event.modifiers,
            Activity::Wheel { event, .. } => event.modifiers,
            Activity::KeyDown { event, .. } | Activity::KeyUp { event, .. } => event.modifiers,
            _ => return,
        };
        self.extension::<LastModifiers>().0 = modifiers;
    }

    /// As teclas modificadoras apertadas agora no sistema (Ctrl, Shift, Alt e Windows/Command
    /// no `meta`), também fora de um evento e com outro programa em primeiro plano; as travas
    /// vêm do [`Ui::lock_keys`]. No Windows, o `GetAsyncKeyState`; no X11, o servidor X; no
    /// macOS, o `NSEvent`. Onde o sistema não diz (Wayland, celular, navegador, sem plataforma),
    /// as da última tecla ou do último movimento do mouse que o app recebeu: com o foco em outro
    /// programa, ficam paradas.
    pub fn modifier_keys(&self) -> Modifiers {
        let last = self.extension_ref::<LastModifiers>().map(|l| l.0).unwrap_or_default();
        let mut m = self.services().desktop.as_ref().and_then(|d| d.modifier_keys()).unwrap_or(last);
        let locks = self.lock_keys();
        m.caps_lock = locks.caps_lock;
        m.num_lock = locks.num_lock;
        m.scroll_lock = locks.scroll_lock;
        m
    }

    /// O programa em primeiro plano (outro, não o app) está em tela cheia: um jogo, uma
    /// apresentação, um vídeo. O app de sobreposição usa para não aparecer por cima. No Windows,
    /// o Direct3D em tela cheia, o modo de apresentação ou a janela em primeiro plano do tamanho do
    /// monitor dela; no X11, a janela ativa em tela cheia; nos outros sistemas, `false`.
    pub fn foreground_fullscreen(&self) -> bool {
        self.services().desktop.as_ref().and_then(|d| d.foreground_fullscreen()).unwrap_or(false)
    }

    /// As janelas de topo dos outros programas à vista (as do Alt+Tab), de cima para baixo. Só
    /// com o `allow_screen_capture` do projeto (o título mostra o que o usuário faz nos outros
    /// programas): desligado, o erro. No Windows, todas; no Linux com X11, as da barra de tarefas
    /// da área de trabalho virtual de agora; no Wayland, no macOS, no celular e no navegador,
    /// nenhuma (o sistema não diz, ou ainda não foi feito).
    pub fn system_windows(&self) -> Result<Vec<SystemWindow>, String> {
        if !self.allow_screen_capture() {
            return Err(crate::messages::t("A captura da tela está desligada no projeto (allow_screen_capture)."));
        }
        Ok(self.services().desktop.as_ref().and_then(|d| d.system_windows()).unwrap_or_default())
    }

    /// O monitor (em [`Ui::monitors`]) onde está o centro da janela; `None` fora deles.
    pub fn system_window_monitor(&self, window: &SystemWindow) -> Option<usize> {
        let (cx, cy) = (window.x + (window.width / 2) as i32, window.y + (window.height / 2) as i32);
        self.monitors().iter().position(|m| cx >= m.x && cy >= m.y && cx < m.x + m.width as i32 && cy < m.y + m.height as i32)
    }

    /// A imagem da janela `id` de outro programa (de [`Ui::system_windows`]), reduzida para no
    /// máximo `max_width` pixels de largura (0: inteira): a miniatura de um seletor de janelas.
    /// Só com o `allow_screen_capture` do projeto. Assíncrona, como o
    /// [`Ui::capture_monitor`]: `done` roda na thread da tela, com o erro se a opção está
    /// desligada, a janela não existe mais ou o sistema não tem o recurso.
    pub fn capture_system_window(&mut self, id: u64, max_width: u32, done: impl FnOnce(&mut Ui, Result<crate::Image, String>) + 'static) {
        let done: WindowCaptureDone = Box::new(done);
        if !self.allow_screen_capture() {
            let message = crate::messages::t("A captura da tela está desligada no projeto (allow_screen_capture).");
            self.set_timeout(0, move |ui| done(ui, Err(message)));
            return;
        }
        let waits = self.extension::<WindowCaptureWaits>();
        waits.next += 1;
        let token = waits.next;
        waits.waits.push((token, done));
        let poster = self.poster();
        let reply = Box::new(move |result: Result<crate::Image, String>| {
            poster.post(move |ui| {
                let waits = ui.extension::<WindowCaptureWaits>();
                if let Some(i) = waits.waits.iter().position(|(t, _)| *t == token) {
                    let (_, done) = waits.waits.remove(i);
                    done(ui, result);
                }
            });
        });
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.capture_system_window(id, max_width, reply),
            None => reply(Err(crate::messages::t("A captura da tela não existe neste sistema."))),
        }
    }

    /// A imagem do cursor do sistema da forma `shape`, com `size` pixels de lado (0: o tamanho
    /// do sistema), no esquema de cursores do usuário: para desenhar um cursor igual ao do
    /// sistema (uma gravação de tela, um cursor de imagem que parte do padrão). O Windows (o
    /// esquema do usuário) e o Linux (o tema do Xcursor, também no Wayland) dão; nos outros, e com
    /// a forma `none`, a largura 0.
    pub fn system_cursor_image(&self, shape: CursorShape, size: u32) -> SystemCursorImage {
        if shape == CursorShape::None {
            return SystemCursorImage::default();
        }
        self.services().desktop.as_ref().and_then(|d| d.system_cursor_image(shape, size)).unwrap_or_default()
    }

    /// A escala do sistema (1,5 = 150%). No Windows, a do login (o DPI do sistema / 96), a que
    /// os programas sem DPI por monitor usam; nos outros, a do monitor principal; sem monitor, 1.
    /// A de um monitor é a `scale` do [`Ui::monitors`], e a da janela de um form, a que ela usa
    /// para desenhar (segue o monitor em que está).
    pub fn system_scale(&self) -> f64 {
        self.services()
            .desktop
            .as_ref()
            .and_then(|d| d.system_scale())
            .or_else(|| self.monitors().iter().find(|m| m.primary).or(self.monitors().first()).map(|m| m.scale))
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0)
    }
}
