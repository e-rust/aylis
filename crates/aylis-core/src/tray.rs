//! Ícone na bandeja do sistema (perto do relógio): um componente descreve o ícone
//! ([`Component::tray`](crate::Component::tray)) e a plataforma mostra, anima e devolve os
//! cliques como mensagem ([`TrayEvent`]) ao componente.

use std::sync::Arc;

use crate::color::Color;
use crate::component::ComponentId;
use crate::geometry::PointF;
use crate::prop::PropEnum;
use crate::ui::Ui;

/// Em que canto do ícone fica o selo (`badge_position` do `TrayIcon`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgePosition {
    /// No canto de cima à direita, como os apps de mensagem (o de sempre).
    #[default]
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl PropEnum for BadgePosition {
    const NAMES: &'static [&'static str] = &["top_right", "top_left", "bottom_right", "bottom_left"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::TopRight, Self::TopLeft, Self::BottomRight, Self::BottomLeft].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O tamanho de sempre do selo da bandeja: a fração do lado do ícone que o círculo ocupa.
pub const TRAY_BADGE_SIZE: f32 = 0.6;

/// Um balão clássico pedido ao ícone (o `NIF_INFO` do Windows, colado ao ícone). O `serial`
/// muda a cada pedido: a plataforma mostra quando ele muda.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayBalloon {
    pub serial: u32,
    pub title: String,
    pub text: String,
}

/// O que mostrar na bandeja.
#[derive(Clone, Debug, PartialEq)]
pub struct TraySpec {
    /// Os quadros do ícone (arquivos PNG, ICO... já lidos; a plataforma decodifica). Um
    /// quadro: ícone parado; mais: animação a cada `interval_ms`.
    pub icons: Vec<Arc<Vec<u8>>>,
    pub interval_ms: u32,
    pub tooltip: String,
    /// Indicador sobre o ícone: vazio (nenhum), `•` (um ponto) ou um texto curto (`3`,
    /// `9+`), como os apps de mensagem.
    pub badge: String,
    pub badge_color: Color,
    /// O canto do selo.
    pub badge_position: BadgePosition,
    /// O diâmetro do selo, em fração do lado do ícone (0,6 = 60%; de 0,2 a 1).
    pub badge_size: f32,
    /// O último balão clássico pedido (só no Windows; nas outras, o `TrayIcon` usa o aviso).
    pub balloon: Option<TrayBalloon>,
    pub visible: bool,
    /// O GUID fixo do ícone (o `NIF_GUID` do Windows), ou `None`. O Windows lembra o lugar do
    /// ícone (na barra ou no "^") por ele, preso ao caminho do exe.
    pub guid: Option<u128>,
    /// O `uID` fixo do ícone no Windows; 0 = o que a plataforma escolher. Sem GUID, o Windows
    /// lembra o lugar do ícone pelo caminho do exe mais este número.
    pub uid: u32,
}

/// Lê o texto de um GUID (`{0F8A...-...}`, com ou sem chaves e hífens) como o número de 128
/// bits na ordem do texto (a do `GUID::from_u128` do Windows). Vazio ou inválido: `None`.
pub fn parse_guid(text: &str) -> Option<u128> {
    let t = text.trim();
    let t = t.strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap_or(t);
    let hyphenated = t.len() == 36 && [8, 13, 18, 23].iter().all(|&i| t.as_bytes()[i] == b'-');
    let hex: String = if hyphenated { t.chars().filter(|&c| c != '-').collect() } else { t.to_string() };
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok()
}

impl Default for TraySpec {
    fn default() -> Self {
        Self {
            icons: Vec::new(),
            interval_ms: 0,
            tooltip: String::new(),
            badge: String::new(),
            badge_color: Color::rgb(0xE5, 0x39, 0x35),
            badge_position: BadgePosition::TopRight,
            badge_size: TRAY_BADGE_SIZE,
            balloon: None,
            visible: true,
            guid: None,
            uid: 0,
        }
    }
}

/// O que aconteceu no ícone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEventKind {
    Click,
    DoubleClick,
    RightClick,
    /// O item escolhido no menu que o sistema mostrou (o Linux): a posição dele na lista do
    /// [`Ui::tray_menu`].
    MenuItem(usize),
}

/// Um item do menu da bandeja que o sistema mostra (o Linux). Os itens de um submenu vêm logo
/// depois do item dele, com o `depth` um a mais.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayMenuEntry {
    pub text: String,
    pub enabled: bool,
    pub checked: bool,
    pub separator: bool,
    /// Um título (sem ação), ou o item que abre um submenu.
    pub header: bool,
    /// O nível do submenu (0: o menu de cima).
    pub depth: usize,
}

/// Mensagem que a plataforma manda ao componente do ícone
/// ([`Ui::send_message`](crate::Ui::send_message)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayEvent {
    pub kind: TrayEventKind,
    /// Onde, na tela (pixels físicos): o menu abre ali.
    pub screen: PointF,
    /// Pixels físicos por unidade lógica naquela tela.
    pub scale: f32,
}

impl Ui {
    /// Os ícones de bandeja de todos os componentes (a plataforma sincroniza a cada volta).
    /// Sem quadros (o `icons` vazio), o ícone do app ([`Ui::app_icon`]).
    pub fn trays(&self) -> Vec<(ComponentId, TraySpec)> {
        self.components()
            .filter_map(|id| self.component(id).and_then(|c| c.platform_hooks()).and_then(|h| h.tray()).map(|mut spec| {
                // O selo sem cor escolhida (`badge_color` vazio) sai no `danger` do tema.
                if matches!(self.get_prop(id, "badge_color"), Ok(crate::PropValue::Null)) {
                    spec.badge_color = self.theme().color("danger");
                }
                if spec.icons.is_empty() {
                    spec.icons.extend(self.app_icon_bytes());
                }
                (id, spec)
            }))
            .collect()
    }

    /// Os itens do menu do ícone `id` (o [`PlatformHooks::tray_menu`](crate::PlatformHooks::tray_menu)),
    /// para o sistema que mostra o menu da bandeja ele mesmo.
    pub fn tray_menu(&self, id: ComponentId) -> Vec<TrayMenuEntry> {
        self.component(id).and_then(|c| c.platform_hooks()).map(|h| h.tray_menu(self, id)).unwrap_or_default()
    }

    /// Os bytes do ícone do app, guardados pela imagem: a plataforma pede a cada volta do laço,
    /// e copiar o arquivo a cada volta pesaria à toa.
    fn app_icon_bytes(&self) -> Option<Arc<Vec<u8>>> {
        thread_local! {
            static CACHE: std::cell::RefCell<Option<(u64, Arc<Vec<u8>>)>> = const { std::cell::RefCell::new(None) };
        }
        let image = self.app_icon()?;
        let crate::image::ImageSource::Encoded(bytes) = image.source() else { return None };
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            match c.as_ref() {
                Some((id, b)) if *id == image.id() => Some(b.clone()),
                _ => {
                    let b = Arc::new(bytes.clone());
                    *c = Some((image.id(), b.clone()));
                    Some(b)
                }
            }
        })
    }
}

/// Desenha o selo (um círculo no canto `position`, com o número em branco, se houver) sobre um
/// ícone RGBA de `w` × `h` (sem pré-multiplicar), com a borda suavizada: cada pixel da borda
/// leva a fração do círculo que o cobre. `size` é o diâmetro em fração do lado menor (1 = o
/// ícone inteiro). Vazio, nada; `•`, só o ponto. Usado pela bandeja e pelo botão da barra de
/// tarefas; o branco do número é parte do desenho do selo, como no sistema.
pub fn draw_badge(px: &mut [u8], w: u32, h: u32, badge: &str, color: Color, size: f32, position: BadgePosition) {
    if badge.is_empty() || px.len() < (w * h * 4) as usize {
        return;
    }
    let r = (w.min(h) as f32 * size.clamp(0.05, 1.0) / 2.0).max(4.0).min(w.min(h) as f32 / 2.0);
    let (wf, hf) = (w as f32, h as f32);
    let (cx, cy) = match position {
        BadgePosition::TopRight => (wf - r, r),
        BadgePosition::TopLeft => (r, r),
        BadgePosition::BottomRight => (wf - r, hf - r),
        BadgePosition::BottomLeft => (r, hf - r),
    };
    // A cobertura de cada pixel pela distância do centro dele à borda (meio pixel de cada lado).
    let (x0, x1) = ((cx - r - 1.0).floor().max(0.0) as u32, ((cx + r + 1.0).ceil() as u32).min(w));
    let (y0, y1) = ((cy - r - 1.0).floor().max(0.0) as u32, ((cy + r + 1.0).ceil() as u32).min(h));
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let coverage = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            if coverage > 0.0 {
                blend(px, ((y * w + x) * 4) as usize, [color.r, color.g, color.b], coverage * color.a as f32 / 255.0);
            }
        }
    }
    let digits: Vec<u32> = badge.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.is_empty() || badge == "\u{2022}" {
        return;
    }
    // Uma ou duas casas ("9+" vira 9), escaladas ao tamanho do círculo.
    let digits = &digits[..digits.len().min(2)];
    let scale = ((r * 1.2) / 5.0).floor().max(1.0) as u32;
    let total_w = digits.len() as u32 * 4 * scale - scale;
    let gx = (cx - total_w as f32 / 2.0).round() as i32;
    let gy = (cy - 2.5 * scale as f32).round() as i32;
    for (k, d) in digits.iter().enumerate() {
        let bits = BADGE_DIGITS[*d as usize];
        for row in 0..5 {
            for col in 0..3 {
                if bits >> (14 - (row * 3 + col)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let x = gx + (k as u32 * 4 * scale + col * scale + sx) as i32;
                            let y = gy + (row * scale + sy) as i32;
                            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                                blend(px, ((y as u32 * w + x as u32) * 4) as usize, [255, 255, 255], 1.0);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Algarismos 3x5 do selo (o ícone tem 16 a 32 pixels).
const BADGE_DIGITS: [u16; 10] = [0x7B6F, 0x2C97, 0x73E7, 0x73CF, 0x5BC9, 0x79CF, 0x79EF, 0x7249, 0x7BEF, 0x7BCF];

/// Põe a cor `rgb` com a opacidade `alpha` sobre o pixel `i` (RGBA sem pré-multiplicar).
fn blend(px: &mut [u8], i: usize, rgb: [u8; 3], alpha: f32) {
    let da = px[i + 3] as f32 / 255.0;
    let out = alpha + da * (1.0 - alpha);
    if out <= 0.0 {
        return;
    }
    for c in 0..3 {
        let v = (rgb[c] as f32 * alpha + px[i + c] as f32 * da * (1.0 - alpha)) / out;
        px[i + c] = v.round().clamp(0.0, 255.0) as u8;
    }
    px[i + 3] = (out * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::parse_guid;

    #[test]
    fn guid_text_is_read_in_text_order() {
        let n = 0x0F8A_1B2C_3D4E_5F60_7182_93A4_B5C6_D7E8u128;
        assert_eq!(parse_guid("{0F8A1B2C-3D4E-5F60-7182-93A4B5C6D7E8}"), Some(n));
        assert_eq!(parse_guid("0f8a1b2c-3d4e-5f60-7182-93a4b5c6d7e8"), Some(n));
        assert_eq!(parse_guid(" 0F8A1B2C3D4E5F60718293A4B5C6D7E8 "), Some(n));
        assert_eq!(parse_guid(""), None);
        assert_eq!(parse_guid("0F8A1B2C-3D4E-5F60-7182"), None);
        assert_eq!(parse_guid("0F8A1B2C-3D4E-5F6-07182-93A4B5C6D7E8"), None);
        assert_eq!(parse_guid("{0F8A1B2C-3D4E-5F60-7182-93A4B5C6D7EZ}"), None);
    }
}
