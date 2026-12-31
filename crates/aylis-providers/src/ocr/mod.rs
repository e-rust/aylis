//! O reconhecimento de texto em imagem (OCR), feature `ocr`: o componente [`TextRecognizer`]
//! (não visual) diz **o que** faz, e o provedor ligado em `provider` diz **quem** faz (o trait
//! [`OcrProvider`] do núcleo). Sem provedor ligado, vale o OCR do sistema: no Windows, o
//! [`WindowsOcr`] (`Windows.Media.Ocr`); no macOS, o Vision (`VNRecognizeTextRequest`, macOS
//! 10.15+, sem pedir permissão); no Linux, o [`TesseractOcr`] (a `libtesseract`, carregada na
//! hora); no Android e no iPhone, o ML Kit ([`MlKitOcr`](crate::ml::MlKitOcr), feature `ml`). Na
//! web o padrão recusa ("sem OCR nesta plataforma"), e um provedor de
//! outra biblioteca entra pelo mesmo trait.
//!
//! O `recognize(image)` não trava a tela: devolve o número do pedido na hora, o reconhecimento
//! roda numa thread (`Ui::background`) e o resultado volta à tela no `on_recognized` (ou no
//! `on_error`), com o mesmo número.

#[cfg(all(target_os = "macos", feature = "ocr"))]
mod vision;
#[cfg(all(target_os = "linux", feature = "ocr"))]
mod tesseract;
#[cfg(all(windows, feature = "ocr"))]
mod winrt;

use aylis_core::providers::{OcrLine, OcrProvider, OcrRecognizer, OcrResult, Provided};
use aylis_core::{Component, ComponentId, EventArg, EventArgs, EventCtx, EventValue, Image, MethodInfo, PropKind, PropValue, RecordInfo, Ui, properties};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// A leitura em pedaços

/// Um pedaço de uma imagem maior que o OCR aceita: `left..left + width` × `top..top + height` e a
/// parte que é dele (as palavras com o centro em `own_x` × `own_y`), para a palavra que aparece
/// em dois pedaços entrar uma vez só.
#[cfg_attr(not(all(windows, feature = "ocr")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tile {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    /// A coluna do pedaço (as linhas cortadas na vertical se juntam entre colunas).
    pub column: usize,
    pub own_x: (f32, f32),
    pub own_y: (f32, f32),
}

/// As faixas de um eixo de `size` com no máximo `max` cada, sobrepostas em 10% de `max` (uma
/// palavra até essa medida sai inteira em alguma), a última encostada no fim; e a parte de cada
/// uma, com a fronteira no meio da sobreposição.
fn spans(size: u32, max: u32) -> Vec<(u32, u32, (f32, f32))> {
    let max = max.max(1);
    if size <= max {
        return vec![(0, size, (f32::NEG_INFINITY, f32::INFINITY))];
    }
    let step = (max - max / 10).max(1);
    let mut starts = Vec::new();
    let mut start = 0;
    while start + max < size {
        starts.push(start);
        start += step;
    }
    starts.push(size - max);
    let mut out: Vec<(u32, u32, (f32, f32))> = starts.iter().map(|&s| (s, max, (f32::NEG_INFINITY, f32::INFINITY))).collect();
    for i in 1..out.len() {
        let boundary = (out[i].0 as f32 + (out[i - 1].0 + max) as f32) / 2.0;
        out[i - 1].2.1 = boundary;
        out[i].2.0 = boundary;
    }
    out
}

/// Os pedaços para ler uma imagem `width` × `height` com no máximo `max` por lado.
#[cfg_attr(not(all(windows, feature = "ocr")), allow(dead_code))]
pub(crate) fn tiles(width: u32, height: u32, max: u32) -> Vec<Tile> {
    let columns = spans(width, max);
    let mut out = Vec::new();
    for (top, h, own_y) in spans(height, max) {
        for (column, &(left, w, own_x)) in columns.iter().enumerate() {
            out.push(Tile { left, top, width: w, height: h, column, own_x, own_y });
        }
    }
    out
}

/// Junta os trechos de linha lidos em pedaços (`(coluna, trecho)`, cada trecho só com as palavras
/// que são do pedaço dele): os de colunas diferentes na mesma altura e colados na horizontal
/// viram uma linha. Devolve as linhas de cima para baixo, com o texto refeito pelas palavras.
#[cfg_attr(not(all(windows, feature = "ocr")), allow(dead_code))]
pub(crate) fn join_pieces(mut pieces: Vec<(usize, OcrLine)>) -> Vec<OcrLine> {
    pieces.retain(|(_, l)| !l.words.is_empty());
    pieces.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let mut lines: Vec<(usize, OcrLine)> = Vec::new();
    for (column, piece) in pieces {
        let joined = lines.iter_mut().find(|(last, line)| {
            let overlap = (line.y + line.height).min(piece.y + piece.height) - line.y.max(piece.y);
            let gap = piece.x - (line.x + line.width);
            *last != column && overlap >= 0.5 * line.height.min(piece.height) && gap > -line.height && gap < 3.0 * line.height.max(piece.height)
        });
        match joined {
            Some((last, line)) => {
                let right = (line.x + line.width).max(piece.x + piece.width);
                let bottom = (line.y + line.height).max(piece.y + piece.height);
                line.y = line.y.min(piece.y);
                line.width = right - line.x;
                line.height = bottom - line.y;
                line.words.extend(piece.words);
                line.text = line.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                *last = column;
            }
            None => lines.push((column, piece)),
        }
    }
    let mut lines: Vec<OcrLine> = lines.into_iter().map(|(_, l)| l).collect();
    lines.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    lines
}

/// As palavras de `text` separadas nos espaços, com o começo de cada uma em unidades UTF-16 (o
/// `NSRange` do Foundation).
#[cfg_attr(not(all(target_os = "macos", feature = "ocr")), allow(dead_code))]
pub(crate) fn word_ranges(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut utf16 = 0;
    let mut start: Option<(usize, usize)> = None;
    for (byte, c) in text.char_indices() {
        if c.is_whitespace() {
            if let Some((b, u)) = start.take() {
                out.push((u, &text[b..byte]));
            }
        } else if start.is_none() {
            start = Some((byte, utf16));
        }
        utf16 += c.len_utf16();
    }
    if let Some((b, u)) = start {
        out.push((u, &text[b..]));
    }
    out
}

// ---------------------------------------------------------------------------
// Os registros do acesso tipado

/// Uma palavra de uma linha, com o retângulo em pixels da imagem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognizedWord {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// O registro do [`RecognizedWord`] no acesso tipado.
pub const RECOGNIZED_WORD: RecordInfo = RecordInfo {
    name: "RecognizedWord",
    fields: &[("text", PropKind::String), ("x", PropKind::Float), ("y", PropKind::Float), ("width", PropKind::Float), ("height", PropKind::Float)],
};

/// Uma linha achada na imagem, com o retângulo em pixels da imagem e as palavras dela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognizedLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub words: Vec<RecognizedWord>,
}

/// O registro do [`RecognizedLine`] no acesso tipado.
pub const RECOGNIZED_LINE: RecordInfo = RecordInfo {
    name: "RecognizedLine",
    fields: &[
        ("text", PropKind::String),
        ("x", PropKind::Float),
        ("y", PropKind::Float),
        ("width", PropKind::Float),
        ("height", PropKind::Float),
        ("words", PropKind::RecordList(&RECOGNIZED_WORD)),
    ],
};

/// O resultado de um `recognize` (o `on_recognized`): o número do pedido, o texto inteiro (as
/// linhas separadas por `\n`) e as linhas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognizedText {
    /// O número que o `recognize` devolveu.
    pub id: i64,
    pub text: String,
    pub lines: Vec<RecognizedLine>,
}

/// O registro do [`RecognizedText`] no acesso tipado.
pub const RECOGNIZED_TEXT: RecordInfo = RecordInfo {
    name: "RecognizedText",
    fields: &[("id", PropKind::Int), ("text", PropKind::String), ("lines", PropKind::RecordList(&RECOGNIZED_LINE))],
};

/// A falha de um `recognize` (o `on_error`): o número do pedido e o motivo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognitionError {
    pub id: i64,
    pub message: String,
}

/// O registro do [`RecognitionError`] no acesso tipado.
pub const RECOGNITION_ERROR: RecordInfo = RecordInfo { name: "RecognitionError", fields: &[("id", PropKind::Int), ("message", PropKind::String)] };

fn event_json(args: &EventArgs) -> Option<Value> {
    match args {
        EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => serde_json::from_str(t).ok(),
        _ => None,
    }
}

fn text_field(v: &Value, name: &str) -> String {
    v[name].as_str().unwrap_or_default().to_string()
}

impl RecognizedText {
    fn from_result(id: i64, result: OcrResult) -> Self {
        let lines = result
            .lines
            .into_iter()
            .map(|l| RecognizedLine {
                text: l.text,
                x: l.x.into(),
                y: l.y.into(),
                width: l.width.into(),
                height: l.height.into(),
                words: l.words.into_iter().map(|w| RecognizedWord { text: w.text, x: w.x.into(), y: w.y.into(), width: w.width.into(), height: w.height.into() }).collect(),
            })
            .collect();
        Self { id, text: result.text, lines }
    }

    /// O JSON do evento (os mesmos nomes do registro).
    pub fn to_json(&self) -> String {
        let word = |w: &RecognizedWord| json!({ "text": w.text, "x": w.x, "y": w.y, "width": w.width, "height": w.height });
        let lines: Vec<Value> =
            self.lines.iter().map(|l| json!({ "text": l.text, "x": l.x, "y": l.y, "width": l.width, "height": l.height, "words": l.words.iter().map(word).collect::<Vec<_>>() })).collect();
        json!({ "id": self.id, "text": self.text, "lines": lines }).to_string()
    }
}

impl EventValue for RecognizedText {
    const ARG: EventArg = EventArg::Value(PropKind::Record(&RECOGNIZED_TEXT));
    fn from_args(args: &EventArgs) -> Option<Self> {
        let v = event_json(args)?;
        let number = |l: &Value, name: &str| l[name].as_f64().unwrap_or_default();
        let lines = v["lines"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|l| RecognizedLine {
                        text: text_field(l, "text"),
                        x: number(l, "x"),
                        y: number(l, "y"),
                        width: number(l, "width"),
                        height: number(l, "height"),
                        words: l["words"]
                            .as_array()
                            .map(|ws| ws.iter().map(|w| RecognizedWord { text: text_field(w, "text"), x: number(w, "x"), y: number(w, "y"), width: number(w, "width"), height: number(w, "height") }).collect())
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self { id: v["id"].as_i64().unwrap_or_default(), text: text_field(&v, "text"), lines })
    }
}

impl RecognitionError {
    /// O JSON do evento.
    pub fn to_json(&self) -> String {
        json!({ "id": self.id, "message": self.message }).to_string()
    }
}

impl EventValue for RecognitionError {
    const ARG: EventArg = EventArg::Value(PropKind::Record(&RECOGNITION_ERROR));
    fn from_args(args: &EventArgs) -> Option<Self> {
        let v = event_json(args)?;
        Some(Self { id: v["id"].as_i64().unwrap_or_default(), message: text_field(&v, "message") })
    }
}

// ---------------------------------------------------------------------------
// O provedor do Windows

/// O OCR do Windows (`Windows.Media.Ocr`), o provedor padrão do `TextRecognizer`: reconhece nas
/// línguas que o Windows tem instaladas (Configurações → Hora e idioma → Idioma, o recurso
/// "Reconhecimento óptico de caracteres" de cada uma). Fora do Windows, o componente existe e
/// todo pedido volta com erro.
#[derive(Default)]
pub struct WindowsOcr;

impl Component for WindowsOcr {
    fn class_name(&self) -> &'static str {
        "WindowsOcr"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ocr(self))
    }
}

impl OcrProvider for WindowsOcr {
    fn languages(&self) -> Vec<String> {
        #[cfg(all(windows, feature = "ocr"))]
        return winrt::languages();
        #[cfg(not(all(windows, feature = "ocr")))]
        Vec::new()
    }

    fn recognizer(&self) -> OcrRecognizer {
        #[cfg(all(windows, feature = "ocr"))]
        return std::sync::Arc::new(winrt::recognize);
        #[cfg(all(windows, not(feature = "ocr")))]
        return std::sync::Arc::new(|_: &Image, _: &str| Err("o OCR ficou fora deste app: ligue a feature `ocr` do aylis".to_string()));
        #[cfg(not(windows))]
        std::sync::Arc::new(|_: &Image, _: &str| Err("sem OCR nesta plataforma (o WindowsOcr só reconhece no Windows)".to_string()))
    }
}

// ---------------------------------------------------------------------------
// O provedor do Linux

/// O OCR pelo Tesseract, o provedor padrão do `TextRecognizer` no Linux: a `libtesseract` do
/// sistema, carregada na hora (os pacotes `tesseract-ocr` e o da língua, como
/// `tesseract-ocr-por`); reconhece nas línguas instaladas. Sem ela, ou fora do Linux, o
/// componente existe e o pedido volta com o erro que diz o que instalar.
#[derive(Default)]
pub struct TesseractOcr;

impl Component for TesseractOcr {
    fn class_name(&self) -> &'static str {
        "TesseractOcr"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ocr(self))
    }
}

impl OcrProvider for TesseractOcr {
    fn languages(&self) -> Vec<String> {
        #[cfg(all(target_os = "linux", feature = "ocr"))]
        return tesseract::languages();
        #[cfg(not(all(target_os = "linux", feature = "ocr")))]
        Vec::new()
    }

    fn recognizer(&self) -> OcrRecognizer {
        #[cfg(all(target_os = "linux", feature = "ocr"))]
        return std::sync::Arc::new(tesseract::recognize);
        #[cfg(all(target_os = "linux", not(feature = "ocr")))]
        return std::sync::Arc::new(|_: &Image, _: &str| Err(aylis_core::messages::t("o OCR ficou fora deste app: ligue a feature `ocr` do aylis")));
        #[cfg(not(target_os = "linux"))]
        std::sync::Arc::new(|_: &Image, _: &str| Err("sem OCR nesta plataforma (o TesseractOcr só reconhece no Linux)".to_string()))
    }
}

// ---------------------------------------------------------------------------
// O componente

/// O reconhecimento de texto em imagem. Não visual: `recognize(image)` devolve o número do
/// pedido e o texto chega no `on_recognized` (ou a falha no `on_error`).
#[derive(Default)]
pub struct TextRecognizer {
    /// O provedor do OCR (vazio: o do sistema, o `WindowsOcr` no Windows, o Vision no macOS, o
    /// `TesseractOcr` no Linux e o `MlKitOcr` no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// A língua do texto, em BCP-47 (`pt-BR`, `en-US`); vazio: a do sistema.
    pub language: String,
    /// O número do último pedido.
    next: u64,
}

/// O reconhecedor do sistema: o Vision no macOS, o Tesseract no Linux e, nas outras
/// plataformas, o `WindowsOcr` (que fora do Windows recusa); no Android e no iPhone, o ML Kit.
fn system_recognizer() -> OcrRecognizer {
    #[cfg(target_os = "linux")]
    return TesseractOcr.recognizer();
    #[cfg(all(target_os = "macos", feature = "ocr"))]
    return std::sync::Arc::new(vision::recognize);
    #[cfg(all(target_os = "macos", not(feature = "ocr")))]
    return std::sync::Arc::new(|_: &Image, _: &str| Err(aylis_core::messages::t("o OCR ficou fora deste app: ligue a feature `ocr` do aylis")));
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return crate::ml::MlKitOcr::default().recognizer();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android", target_os = "ios")))]
    WindowsOcr.recognizer()
}

/// As línguas do OCR do sistema.
fn system_languages() -> Vec<String> {
    #[cfg(target_os = "linux")]
    return TesseractOcr.languages();
    #[cfg(all(target_os = "macos", feature = "ocr"))]
    return vision::languages();
    #[cfg(all(target_os = "macos", not(feature = "ocr")))]
    return Vec::new();
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return crate::ml::MlKitOcr::default().languages();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android", target_os = "ios")))]
    WindowsOcr.languages()
}

/// O reconhecedor do provedor ligado, ou o do sistema.
fn recognizer_of(ui: &Ui, provider: Option<ComponentId>) -> OcrRecognizer {
    match provider.and_then(|p| ui.provided(p)) {
        Some(Provided::Ocr(p)) => p.recognizer(),
        _ => system_recognizer(),
    }
}

/// Reconhece numa thread e dispara o evento na tela, se o componente ainda existe.
fn start(ui: &mut Ui, id: ComponentId, number: u64, provider: Option<ComponentId>, language: String, image: Image) {
    let recognize = recognizer_of(ui, provider);
    ui.background(id, move || recognize(&image, &language), move |ui, result| finish(ui, id, number, result));
}

fn finish(ui: &mut Ui, id: ComponentId, number: u64, result: Result<OcrResult, String>) {
    let number = number as i64;
    match result {
        Ok(r) => ui.fire(id, "on_recognized", &EventArgs::Text(RecognizedText::from_result(number, r).to_json())),
        Err(message) => ui.fire(id, "on_error", &EventArgs::Text(RecognitionError { id: number, message }.to_json())),
    };
}

impl TextRecognizer {
    /// Reconhece o texto de `image` sem travar a tela e devolve o número do pedido (0: o
    /// componente não existe); o resultado vem no `on_recognized` ou no `on_error`, com o mesmo
    /// número.
    pub fn recognize(ui: &mut Ui, id: ComponentId, image: Image) -> u64 {
        let Some(r) = ui.get_mut::<TextRecognizer>(id) else { return 0 };
        let number = r.take_number();
        let (provider, language) = (r.provider, r.language.clone());
        start(ui, id, number, provider, language, image);
        number
    }

    /// As línguas que o provedor ligado (ou o do sistema) reconhece, em BCP-47.
    pub fn languages(ui: &Ui, id: ComponentId) -> Vec<String> {
        let provider = ui.get::<TextRecognizer>(id).and_then(|r| r.provider);
        match provider.and_then(|p| ui.provided(p)) {
            Some(Provided::Ocr(p)) => p.languages(),
            _ => system_languages(),
        }
    }

    fn take_number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

impl Component for TextRecognizer {
    fn class_name(&self) -> &'static str {
        "TextRecognizer"
    }

    properties! {
        provider: Option<ComponentId> => "Behavior",
        language: String => "Behavior";
        events: on_recognized: RecognizedText, on_error: RecognitionError
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_recognized")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("recognize", &[PropKind::String], Some(PropKind::Int)).params(&["image"]), MethodInfo::new("languages", &[], Some(PropKind::List))];
        METHODS
    }

    /// Pelo nome, o `recognize` recebe o arquivo da imagem (PNG, JPEG, BMP...) em base64, como
    /// o `set_image_bytes` do `Image` (o JSON só leva texto).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "recognize" => {
                let text = args.first().and_then(|v| v.to_str().ok()).unwrap_or_default();
                let bytes = aylis_core::image::decode_base64(text).filter(|b| !b.is_empty()).ok_or("recognize: a imagem vai em base64 (o arquivo PNG, JPEG ou BMP)")?;
                let number = self.take_number();
                start(ctx.ui, ctx.id, number, self.provider, self.language.clone(), Image::encoded(bytes));
                Ok(PropValue::Int(number as i64))
            }
            "languages" => {
                let languages = match self.provider.and_then(|p| ctx.ui.provided(p)) {
                    Some(Provided::Ocr(p)) => p.languages(),
                    _ => system_languages(),
                };
                Ok(PropValue::List(languages))
            }
            _ => Err(format!("TextRecognizer não tem o método '{method}'")),
        }
    }

    fn notification(&mut self, freed: ComponentId) {
        if self.provider == Some(freed) {
            self.provider = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_core::providers::OcrWord;

    /// A imagem que cabe é um pedaço só; a maior vira pedaços de `max` sobrepostos em 10%, os
    /// últimos encostados no fim, e as partes de cada um cobrem a imagem sem buraco nem repetição.
    #[test]
    fn big_images_become_overlapping_tiles() {
        assert_eq!(tiles(800, 600, 1000).len(), 1);
        let rows = spans(2160, 1000);
        assert_eq!(rows.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(0, 1000), (900, 1000), (1160, 1000)]);
        assert_eq!(rows[0].2.0, f32::NEG_INFINITY);
        assert_eq!(rows[2].2.1, f32::INFINITY);
        for pair in rows.windows(2) {
            assert_eq!(pair[0].2.1, pair[1].2.0);
            assert!(pair[0].2.1 > pair[1].0 as f32 && pair[0].2.1 < (pair[0].0 + pair[0].1) as f32);
        }
        // Três monitores lado a lado: três colunas numa linha só.
        let wide = tiles(11520, 2160, 10000);
        assert_eq!(wide.iter().map(|t| (t.left, t.column)).collect::<Vec<_>>(), vec![(0, 0), (1520, 1)]);
        assert!(wide.iter().all(|t| t.left + t.width <= 11520 && t.height == 2160));
    }

    /// Uma linha cortada entre duas colunas volta a ser uma, com as palavras na ordem; uma linha
    /// de outra altura fica à parte.
    #[test]
    fn a_line_cut_between_columns_is_joined() {
        let word = |text: &str, x: f32, y: f32| OcrWord { text: text.into(), x, y, width: 60.0, height: 20.0 };
        let piece = |words: Vec<OcrWord>| {
            let x = words[0].x;
            let right = words.iter().map(|w| w.x + w.width).fold(0.0, f32::max);
            let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            OcrLine { text, x, y: words[0].y, width: right - x, height: 20.0, words }
        };
        let lines = join_pieces(vec![
            (1, piece(vec![word("arquivo", 9030.0, 101.0), word("agora", 9100.0, 100.0)])),
            (0, piece(vec![word("Salvar", 8900.0, 100.0), word("o", 8970.0, 100.0)])),
            (0, piece(vec![word("Cancelar", 8900.0, 300.0)])),
        ]);
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["Salvar o arquivo agora", "Cancelar"]);
        assert_eq!(lines[0].words.len(), 4);
        assert_eq!((lines[0].x, lines[0].width), (8900.0, 260.0));
    }

    /// As palavras e o começo de cada uma em UTF-16 (o emoji conta duas unidades).
    #[test]
    fn the_words_and_their_utf16_starts() {
        assert_eq!(word_ranges("Salvar arquivo"), vec![(0, "Salvar"), (7, "arquivo")]);
        assert_eq!(word_ranges("  a😀b  c "), vec![(2, "a😀b"), (8, "c")]);
        assert!(word_ranges("   ").is_empty());
    }

    /// O JSON do evento leva as palavras de cada linha e volta igual.
    #[test]
    fn the_words_go_through_the_event_json() {
        let word = |text: &str, x: f64| RecognizedWord { text: text.into(), x, y: 48.0, width: 90.0, height: 22.0 };
        let line = RecognizedLine { text: "Salvar arquivo".into(), x: 120.0, y: 48.0, width: 210.0, height: 22.0, words: vec![word("Salvar", 120.0), word("arquivo", 222.0)] };
        let original = RecognizedText { id: 1, text: "Salvar arquivo".into(), lines: vec![line] };
        let json = original.to_json();
        assert!(json.contains("\"words\":[{"), "{json}");
        assert_eq!(RecognizedText::from_args(&EventArgs::Text(json)), Some(original));
    }
}
