//! Teclado do form: atalhos ("Ctrl+S"), as teclas que fazem o papel do Tab, os caracteres
//! que cada campo aceita (`allowed_chars`/`blocked_chars`) e a letra do `&` nas legendas
//! (o Alt+letra do Windows).

use crate::event::{Key, KeyEvent, Modifiers};

/// `"Ctrl+Shift+S"` → modificadores e tecla. `None` se não for um atalho válido.
pub fn parse_shortcut(text: &str) -> Option<(Modifiers, Key)> {
    let mut modifiers = Modifiers::default();
    let mut key = None;
    // "Ctrl++" é o Ctrl com a tecla "+".
    let text = text.trim();
    let (text, plus) = match text.strip_suffix("++") {
        Some(rest) => (rest, true),
        None => (text, text == "+"),
    };
    for part in text.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => modifiers.ctrl = true,
            "shift" => modifiers.shift = true,
            "alt" => modifiers.alt = true,
            "cmd" | "meta" | "win" => modifiers.meta = true,
            p => {
                key = Some(match p {
                    "del" | "delete" => Key::Delete,
                    "ins" | "insert" => Key::Insert,
                    "menu" | "contextmenu" | "apps" => Key::ContextMenu,
                    "prtsc" | "prtscn" | "print" | "printscreen" => Key::PrintScreen,
                    "pause" | "break" | "pausebreak" => Key::Pause,
                    "scrlk" | "scrolllock" => Key::ScrollLock,
                    "numlock" | "numlk" => Key::NumLock,
                    "numadd" | "numpadadd" => Key::NumpadAdd,
                    "numsub" | "numpadsubtract" => Key::NumpadSubtract,
                    "nummul" | "numpadmultiply" => Key::NumpadMultiply,
                    "numdiv" | "numpaddivide" => Key::NumpadDivide,
                    "numdecimal" | "numdel" | "numpaddecimal" => Key::NumpadDecimal,
                    "numenter" | "numpadenter" => Key::NumpadEnter,
                    "playpause" | "mediaplaypause" => Key::MediaPlayPause,
                    "mediastop" => Key::MediaStop,
                    "medianext" | "mediatracknext" | "nexttrack" => Key::MediaNext,
                    "mediaprev" | "mediaprevious" | "mediatrackprevious" | "prevtrack" => Key::MediaPrevious,
                    "volup" | "volumeup" => Key::VolumeUp,
                    "voldown" | "volumedown" => Key::VolumeDown,
                    "mute" | "volumemute" => Key::VolumeMute,
                    n if numpad_digit(n).is_some() => Key::Numpad(numpad_digit(n)?),
                    "enter" | "return" => Key::Enter,
                    "esc" | "escape" => Key::Escape,
                    "tab" => Key::Tab,
                    "space" => Key::Space,
                    "backspace" => Key::Backspace,
                    "home" => Key::Home,
                    "end" => Key::End,
                    "pgup" | "pageup" => Key::PageUp,
                    "pgdn" | "pagedown" => Key::PageDown,
                    "up" => Key::Up,
                    "down" => Key::Down,
                    "left" => Key::Left,
                    "right" => Key::Right,
                    f if f.len() > 1 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => Key::F(f[1..].parse().ok()?),
                    c if c.chars().count() == 1 => Key::Char(c.chars().next()?),
                    _ => return None,
                })
            }
        }
    }
    if plus {
        key = Some(Key::Char('+'));
    }
    key.map(|k| (modifiers, k))
}

/// `"num1"` ou `"numpad1"` → 1.
fn numpad_digit(text: &str) -> Option<u8> {
    let digit = text.strip_prefix("numpad").or_else(|| text.strip_prefix("num"))?;
    (digit.len() == 1).then(|| digit.parse::<u8>().ok()).flatten()
}

/// A tecla bate com o atalho. No macOS o Cmd faz o papel do Ctrl. As do teclado numérico
/// (`"Num1"`) conferem a tecla física, porque na janela chegam como o caractere.
pub fn shortcut_matches((modifiers, key): (Modifiers, Key), event: &KeyEvent) -> bool {
    let m = event.modifiers;
    let same_key = match (key, event.key) {
        (Key::Char(a), Key::Char(b)) => a.to_lowercase().eq(b.to_lowercase()),
        (a, b) if a.numpad_code().is_some() => a == b || a.numpad_code() == Some(event.code),
        (a, b) => a == b,
    };
    same_key && modifiers.ctrl == (m.ctrl || m.meta) && modifiers.shift == m.shift && modifiers.alt == m.alt
}

/// O atalho escrito para mostrar: `"ctrl+shift+s"` vira
/// `"Ctrl+Shift+S"`, `"del"` vira `"Del"`, no idioma do Aylis (o espaço). Texto que não é atalho
/// volta como veio (o relatório do Tabernáculo, J13: o nome era escrito à mão).
pub fn shortcut_text(text: &str) -> String {
    let Some((m, key)) = parse_shortcut(text) else { return text.to_string() };
    let mut parts: Vec<String> = Vec::new();
    if m.ctrl {
        parts.push("Ctrl".into());
    }
    if m.meta {
        parts.push(if cfg!(target_os = "macos") { "Cmd".into() } else { "Win".into() });
    }
    if m.alt {
        parts.push("Alt".into());
    }
    if m.shift {
        parts.push("Shift".into());
    }
    parts.push(match key {
        Key::Enter => "Enter".into(),
        Key::Tab => "Tab".into(),
        Key::Escape => "Esc".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Del".into(),
        Key::Insert => "Ins".into(),
        Key::ContextMenu => "Menu".into(),
        Key::PrintScreen => "PrtSc".into(),
        Key::Pause => "Pause".into(),
        Key::ScrollLock => "ScrLk".into(),
        Key::NumLock => "NumLock".into(),
        Key::Numpad(n) => format!("Num{n}"),
        Key::NumpadAdd => "NumAdd".into(),
        Key::NumpadSubtract => "NumSub".into(),
        Key::NumpadMultiply => "NumMul".into(),
        Key::NumpadDivide => "NumDiv".into(),
        Key::NumpadDecimal => "NumDecimal".into(),
        Key::NumpadEnter => "NumEnter".into(),
        Key::MediaPlayPause => "PlayPause".into(),
        Key::MediaStop => "MediaStop".into(),
        Key::MediaNext => "MediaNext".into(),
        Key::MediaPrevious => "MediaPrev".into(),
        Key::VolumeUp => "VolUp".into(),
        Key::VolumeDown => "VolDown".into(),
        Key::VolumeMute => "Mute".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PgUp".into(),
        Key::PageDown => "PgDn".into(),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Space => crate::messages::t("Espaço"),
        Key::F(n) => format!("F{n}"),
        Key::Char(c) => c.to_uppercase().collect(),
        _ => String::new(),
    });
    parts.join("+")
}

/// Uma lista de atalhos separados por `;` (`"Enter;Down"`).
pub fn parse_shortcut_list(text: &str) -> Vec<(Modifiers, Key)> {
    text.split(';').filter_map(parse_shortcut).collect()
}

/// Um conjunto de caracteres como os campos usam: os caracteres soltos e as faixas `a-z`,
/// `0-9`; `\` tira o significado do próximo (`\-` é o hífen, `\\` a barra) e `\s` é o
/// espaço.
pub fn char_set_contains(set: &str, ch: char) -> bool {
    let chars: Vec<char> = set.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let (first, next) = read_set_char(&chars, i);
        // Uma faixa: "a-z" (o "-" no fim do conjunto é o próprio hífen).
        if next + 1 < chars.len() && chars[next] == '-' {
            let (last, after) = read_set_char(&chars, next + 1);
            if (first..=last).contains(&ch) {
                return true;
            }
            i = after;
            continue;
        }
        if first == ch {
            return true;
        }
        i = next;
    }
    false
}

/// O caractere em `i` (com o escape) e a posição seguinte.
fn read_set_char(chars: &[char], i: usize) -> (char, usize) {
    if chars[i] == '\\' && i + 1 < chars.len() {
        let c = match chars[i + 1] {
            's' => ' ',
            't' => '\t',
            other => other,
        };
        (c, i + 2)
    } else {
        (chars[i], i + 1)
    }
}

/// O que um componente diz sobre os caracteres digitados nele (e nos filhos, se é um
/// contêiner): `allowed_chars`, `blocked_chars`, `only_allowed` e `chars_override`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharFilter {
    /// Liberados aqui (vencem um bloqueio de um pai).
    pub allowed: String,
    /// Bloqueados aqui.
    pub blocked: String,
    /// Só os de `allowed` (um campo só de números: `allowed = "0-9"`).
    pub only_allowed: bool,
    /// O contêiner manda nos filhos (sem isso, o filho decide primeiro).
    pub overrides: bool,
    /// Trocas do que o teclado produz (`char_map`): pares "digitado, entregue" em seguida
    /// (`",."` troca a vírgula por ponto; `",.;:"` também o ponto e vírgula por dois-pontos).
    /// Vale ao digitar e ao colar, antes do `char_case` e dos filtros.
    pub map: String,
    /// Maiúsculas ou minúsculas no valor (`char_case`): só o do próprio campo.
    pub case: CharCase,
}

/// Maiúsculas ou minúsculas no valor de um campo de texto: vale ao
/// digitar, ao colar e quando o código grava o texto, com as regras do Unicode (`ß` → `SS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CharCase {
    #[default]
    Normal,
    Upper,
    Lower,
}

impl CharCase {
    pub fn apply(self, text: &str) -> String {
        match self {
            CharCase::Normal => text.to_string(),
            CharCase::Upper => text.to_uppercase(),
            CharCase::Lower => text.to_lowercase(),
        }
    }
}

impl crate::prop::PropEnum for CharCase {
    const NAMES: &'static [&'static str] = &["normal", "upper", "lower"];

    fn from_index(index: usize) -> Option<Self> {
        [CharCase::Normal, CharCase::Upper, CharCase::Lower].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// O caractere que `ch` vira pelo `char_map` de um componente (`None` se não troca).
fn map_lookup(map: &str, ch: char) -> Option<char> {
    let chars: Vec<char> = map.chars().collect();
    chars.chunks_exact(2).find(|pair| pair[0] == ch).map(|pair| pair[1])
}

/// Troca o caractere pela cadeia de `char_map`, do campo até o form, com a mesma regra dos
/// filtros: o contêiner com `chars_override` manda; senão, o mais perto do campo.
pub fn map_char(chain: &[CharFilter], ch: char) -> char {
    if let Some(to) = chain.iter().rev().filter(|f| f.overrides).find_map(|f| map_lookup(&f.map, ch)) {
        return to;
    }
    chain.iter().find_map(|f| map_lookup(&f.map, ch)).unwrap_or(ch)
}

impl CharFilter {
    /// `Some(true)` libera, `Some(false)` bloqueia, `None` não diz nada sobre o caractere.
    pub fn opinion(&self, ch: char) -> Option<bool> {
        if char_set_contains(&self.blocked, ch) {
            Some(false)
        } else if char_set_contains(&self.allowed, ch) {
            Some(true)
        } else if self.only_allowed {
            Some(false)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty() && self.blocked.is_empty() && !self.only_allowed && self.map.is_empty() && self.case == CharCase::Normal
    }
}

/// Decide um caractere pela cadeia de filtros, do campo até o form: o contêiner com
/// `overrides` que tem opinião manda (o mais de fora); senão, o primeiro com opinião, a
/// partir do campo. Sem opinião, passa. Controles (Enter, Tab...) sempre passam.
pub fn char_allowed(chain: &[CharFilter], ch: char) -> bool {
    if ch.is_control() {
        return true;
    }
    if let Some(verdict) = chain.iter().rev().filter(|f| f.overrides).find_map(|f| f.opinion(ch)) {
        return verdict;
    }
    chain.iter().find_map(|f| f.opinion(ch)).unwrap_or(true)
}

/// A letra do `&` numa legenda (`"&Salvar"` → `s`); `&&` é o próprio `&`.
pub fn mnemonic(text: &str) -> Option<char> {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => {}
                Some(m) if !m.is_whitespace() => return m.to_lowercase().next(),
                _ => return None,
            }
        }
    }
    None
}

/// A legenda sem os `&` (o `&&` vira `&`) e a posição (em caracteres) da letra sublinhada.
pub fn strip_mnemonic(text: &str) -> (String, Option<usize>) {
    if !text.contains('&') {
        return (text.to_string(), None);
    }
    let mut out = String::new();
    let mut at = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.peek() {
                Some('&') => {
                    chars.next();
                    out.push('&');
                }
                Some(m) if !m.is_whitespace() && at.is_none() => at = Some(out.chars().count()),
                _ => {}
            }
            continue;
        }
        out.push(c);
    }
    (out, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_parse_and_match() {
        let (m, k) = parse_shortcut("Shift+Enter").unwrap();
        assert!(m.shift && !m.ctrl && k == Key::Enter);
        assert_eq!(parse_shortcut("Ctrl++").map(|(_, k)| k), Some(Key::Char('+')));
        // A Print Screen (o atalho global da captura), e o nome volta ao mesmo atalho.
        // As teclas de um gravador de tela (relatado por um app: o atalho padrão dele é o
        // Pause/Break), o teclado numérico e as de mídia: lidas, mostradas e lidas de novo.
        let cases = [
            ("Pause", Key::Pause), ("Break", Key::Pause), ("ScrollLock", Key::ScrollLock), ("NumLock", Key::NumLock),
            ("Num1", Key::Numpad(1)), ("Numpad0", Key::Numpad(0)), ("NumAdd", Key::NumpadAdd), ("NumpadSubtract", Key::NumpadSubtract),
            ("NumMul", Key::NumpadMultiply), ("NumDiv", Key::NumpadDivide), ("NumDecimal", Key::NumpadDecimal), ("NumEnter", Key::NumpadEnter),
            ("PlayPause", Key::MediaPlayPause), ("MediaStop", Key::MediaStop), ("MediaNext", Key::MediaNext), ("MediaPrev", Key::MediaPrevious),
            ("VolumeUp", Key::VolumeUp), ("VolDown", Key::VolumeDown), ("Mute", Key::VolumeMute),
        ];
        for (text, key) in cases {
            let full = format!("Ctrl+Shift+{text}");
            assert_eq!(parse_shortcut(&full), Some((Modifiers { ctrl: true, shift: true, ..Default::default() }, key)), "{text}");
            let shown = shortcut_text(&full);
            assert_eq!(parse_shortcut(&shown), parse_shortcut(&full), "{shown}");
        }
        assert_eq!(parse_shortcut("Num12"), None);
        // O Num1 bate com a tecla física do teclado numérico, e não com o 1 da fileira de cima.
        use crate::keycode::KeyCode;
        let num1 = parse_shortcut("Num1").unwrap();
        let pad = KeyEvent { key: Key::Char('1'), code: KeyCode::Numpad(1), ..Default::default() };
        let row = KeyEvent { key: Key::Char('1'), code: KeyCode::Digit(1), ..Default::default() };
        assert!(shortcut_matches(num1, &pad));
        assert!(!shortcut_matches(num1, &row));
        assert!(shortcut_matches(parse_shortcut("1").unwrap(), &pad), "o 1 escrito vale para as duas teclas");
        for text in ["PrintScreen", "PrtSc", "Print"] {
            assert_eq!(parse_shortcut(text), Some((Modifiers::default(), Key::PrintScreen)), "{text}");
        }
        let shown = shortcut_text("Shift+PrintScreen");
        assert_eq!(parse_shortcut(&shown), parse_shortcut("Shift+PrintScreen"), "{shown}");
        assert_eq!(parse_shortcut_list("Enter; Down").len(), 2);
        let event = KeyEvent { key: Key::Char('S'), modifiers: Modifiers { ctrl: true, ..Default::default() }, ..Default::default() };
        assert!(shortcut_matches(parse_shortcut("Ctrl+S").unwrap(), &event));
    }

    #[test]
    fn char_sets_take_ranges_and_escapes() {
        assert!(char_set_contains("0-9", '5'));
        assert!(!char_set_contains("0-9", 'a'));
        assert!(char_set_contains("a-zA-Z_", 'Q'));
        assert!(char_set_contains("@.\\-", '-'));
        assert!(char_set_contains("0-9-", '-'), "o hífen no fim é ele mesmo");
        assert!(char_set_contains("\\s", ' '));
    }

    #[test]
    fn the_child_decides_first_unless_the_parent_overrides() {
        let form = CharFilter { blocked: "@".into(), ..Default::default() };
        let edit = CharFilter { allowed: "@".into(), ..Default::default() };
        assert!(char_allowed(&[edit.clone(), form.clone()], '@'), "o filho libera");
        assert!(!char_allowed(&[CharFilter::default(), form.clone()], '@'), "sem opinião, vale o pai");
        let strict = CharFilter { overrides: true, ..form };
        assert!(!char_allowed(&[edit, strict], '@'), "o pai com prioridade manda");
        let digits = CharFilter { allowed: "0-9".into(), only_allowed: true, ..Default::default() };
        assert!(char_allowed(&[digits.clone()], '7') && !char_allowed(&[digits], 'x'));
    }

    #[test]
    fn mnemonics_read_and_strip() {
        assert_eq!(mnemonic("&Salvar"), Some('s'));
        assert_eq!(mnemonic("Sal&var"), Some('v'));
        assert_eq!(mnemonic("A && B"), None);
        assert_eq!(strip_mnemonic("Sal&var"), ("Salvar".to_string(), Some(3)));
        assert_eq!(strip_mnemonic("A && &B"), ("A & B".to_string(), Some(4)));
    }
}

/// Um aperto do atalho global.
#[derive(Clone, Debug, Default)]
pub struct HotkeyPress {
    /// O token de ativação que veio com o aperto (o portal do Wayland): com ele, trazer a janela
    /// à frente vale ([`Ui::set_activation_token`](crate::Ui::set_activation_token)).
    pub activation_token: Option<String>,
}

/// O pedido de um atalho global, com o que só alguns sistemas usam.
pub struct HotkeyRequest {
    pub modifiers: Modifiers,
    pub key: Key,
    /// A tecla não chega a nenhum outro programa (só no Windows).
    pub swallow: bool,
    /// O que o atalho faz, para o usuário (o portal do Wayland mostra na lista de atalhos).
    pub description: String,
    /// Um nome estável do atalho entre as execuções (o portal lembra a tecla escolhida por ele).
    pub id: String,
    /// Chamado em outra thread a cada aperto.
    pub pressed: Box<dyn Fn(HotkeyPress) + Send + Sync>,
    /// A recusa depois de aceito o pedido (veja [`GlobalHotkeyService::register`]).
    pub failed: Box<dyn Fn(String) + Send + Sync>,
    /// A tecla que vale de fato, em texto do sistema (no Wayland, a que o usuário confirmou ou
    /// trocou depois nas configurações); chamado em outra thread a cada mudança.
    pub assigned: Box<dyn Fn(String) + Send + Sync>,
}

/// Os atalhos globais do sistema (o `GlobalHotkey`): valem com o app fora de foco. Cada
/// plataforma implementa; a que não tem o recurso devolve o erro de "sem suporte".
pub trait GlobalHotkeyService {
    /// Registra com o pedido completo. O padrão vai ao [`register`](Self::register) (sem a
    /// descrição, o token nem o aviso da tecla).
    fn register_request(&mut self, request: HotkeyRequest) -> Result<Box<dyn std::any::Any>, String> {
        let HotkeyRequest { modifiers, key, swallow, pressed, failed, .. } = request;
        self.register(modifiers, key, swallow, Box::new(move || pressed(HotkeyPress::default())), failed)
    }

    /// Registra o atalho `modifiers` + `key`. `pressed` é chamado (em outra thread) a cada vez
    /// que ele é apertado; quem chama leva o aviso à tela pelo [`Poster`](crate::Poster). Com
    /// `swallow`, a tecla não chega a nenhum outro programa (só no Windows; nas outras é
    /// ignorado). O registro dura enquanto o valor devolvido existir: soltá-lo desregistra. O
    /// erro é a mensagem para o usuário (o atalho já é de outro programa, sem suporte).
    /// `failed` é chamado (em outra thread) quando o sistema recusa depois de aceito o pedido
    /// (o portal do Wayland responde mais tarde, quando o usuário decide): o registro deixou de
    /// valer, e a mensagem vai ao `on_error`.
    fn register(
        &mut self,
        modifiers: Modifiers,
        key: Key,
        swallow: bool,
        pressed: Box<dyn Fn() + Send + Sync>,
        failed: Box<dyn Fn(String) + Send + Sync>,
    ) -> Result<Box<dyn std::any::Any>, String>;
}

/// A plataforma sem atalhos globais (o celular, o navegador): todo registro é recusado.
pub struct NoGlobalHotkeys(pub &'static str);

impl GlobalHotkeyService for NoGlobalHotkeys {
    fn register(&mut self, _: Modifiers, _: Key, _: bool, _: Box<dyn Fn() + Send + Sync>, _: Box<dyn Fn(String) + Send + Sync>) -> Result<Box<dyn std::any::Any>, String> {
        Err(crate::messages::t(self.0))
    }
}

/// A mensagem que um componente de atalho global recebe quando o serviço chega
/// ([`Ui::install_global_hotkeys`]): ele tenta registrar de novo.
#[derive(Clone, Copy, Debug)]
pub struct GlobalHotkeyRetry;

/// Os componentes que pediram registro antes de a plataforma pôr o serviço (o form carregado
/// antes do `run`).
#[derive(Default)]
struct WaitingHotkeys(Vec<crate::ComponentId>);

impl crate::Ui {
    /// Põe o serviço dos atalhos globais e registra os que esperavam por ele.
    pub fn install_global_hotkeys(&mut self, service: Box<dyn GlobalHotkeyService>) {
        self.services_mut().global_hotkeys = Some(service);
        let waiting = std::mem::take(&mut self.extension::<WaitingHotkeys>().0);
        for id in waiting {
            if self.contains(id) {
                self.send_message(id, &GlobalHotkeyRetry);
            }
        }
    }

    /// O componente `id` quer registrar um atalho e ainda não há serviço: tenta de novo quando
    /// ele chegar.
    pub fn wait_for_global_hotkeys(&mut self, id: crate::ComponentId) {
        let waiting = &mut self.extension::<WaitingHotkeys>().0;
        if !waiting.contains(&id) {
            waiting.push(id);
        }
    }
}
