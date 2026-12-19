//! O reconhecimento de texto em imagem (OCR), feature `ocr`: o componente [`TextRecognizer`]
//! (não visual) diz **o que** faz, e o provedor ligado em `provider` diz **quem** faz (o trait
//! [`OcrProvider`] do núcleo). Sem provedor ligado, vale o OCR do sistema: no Windows, o
//! [`WindowsOcr`] (`Windows.Media.Ocr`); no macOS, o Vision (`VNRecognizeTextRequest`, macOS
//! 10.15+, sem pedir permissão). Nas outras plataformas o padrão recusa ("sem OCR nesta
//! plataforma"), e um provedor de outra biblioteca entra pelo mesmo trait.
//!
//! O `recognize(image)` não trava a tela: devolve o número do pedido na hora, o reconhecimento
//! roda numa thread (`Ui::background`) e o resultado volta à tela no `on_recognized` (ou no
//! `on_error`), com o mesmo número.

#[cfg(all(target_os = "macos", feature = "ocr"))]
mod vision;
#[cfg(all(windows, feature = "ocr"))]
mod winrt;

use aylis_core::providers::{OcrProvider, OcrRecognizer, OcrResult, Provided};
use aylis_core::{Component, ComponentId, EventArg, EventArgs, EventCtx, EventValue, Image, MethodInfo, PropKind, PropValue, RecordInfo, Ui, properties};
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// Os registros do acesso tipado

/// Uma linha achada na imagem, com o retângulo em pixels da imagem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecognizedLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// O registro do [`RecognizedLine`] no acesso tipado.
pub const RECOGNIZED_LINE: RecordInfo = RecordInfo {
    name: "RecognizedLine",
    fields: &[("text", PropKind::String), ("x", PropKind::Float), ("y", PropKind::Float), ("width", PropKind::Float), ("height", PropKind::Float)],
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
        let lines = result.lines.into_iter().map(|l| RecognizedLine { text: l.text, x: l.x.into(), y: l.y.into(), width: l.width.into(), height: l.height.into() }).collect();
        Self { id, text: result.text, lines }
    }

    /// O JSON do evento (os mesmos nomes do registro).
    pub fn to_json(&self) -> String {
        let lines: Vec<Value> = self.lines.iter().map(|l| json!({ "text": l.text, "x": l.x, "y": l.y, "width": l.width, "height": l.height })).collect();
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
            .map(|a| a.iter().map(|l| RecognizedLine { text: text_field(l, "text"), x: number(l, "x"), y: number(l, "y"), width: number(l, "width"), height: number(l, "height") }).collect())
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
// O componente

/// O reconhecimento de texto em imagem. Não visual: `recognize(image)` devolve o número do
/// pedido e o texto chega no `on_recognized` (ou a falha no `on_error`).
#[derive(Default)]
pub struct TextRecognizer {
    /// O provedor do OCR (vazio: o do sistema, o `WindowsOcr` no Windows e o Vision no macOS).
    pub provider: Option<ComponentId>,
    /// A língua do texto, em BCP-47 (`pt-BR`, `en-US`); vazio: a do sistema.
    pub language: String,
    /// O número do último pedido.
    next: u64,
}

/// O reconhecedor do sistema: o Vision no macOS e, nas outras plataformas, o `WindowsOcr` (que
/// fora do Windows recusa).
fn system_recognizer() -> OcrRecognizer {
    #[cfg(all(target_os = "macos", feature = "ocr"))]
    return std::sync::Arc::new(vision::recognize);
    #[cfg(all(target_os = "macos", not(feature = "ocr")))]
    return std::sync::Arc::new(|_: &Image, _: &str| Err(aylis_core::messages::t("o OCR ficou fora deste app: ligue a feature `ocr` do aylis")));
    #[cfg(not(target_os = "macos"))]
    WindowsOcr.recognizer()
}

/// As línguas do OCR do sistema.
fn system_languages() -> Vec<String> {
    #[cfg(all(target_os = "macos", feature = "ocr"))]
    return vision::languages();
    #[cfg(all(target_os = "macos", not(feature = "ocr")))]
    return Vec::new();
    #[cfg(not(target_os = "macos"))]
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

    /// Pelo protocolo e nas outras linguagens, o `recognize` recebe o arquivo da imagem (PNG,
    /// JPEG, BMP...) em base64, como o `set_image_bytes` do `Image` (o protocolo só leva texto).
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
                Ok(PropValue::String(languages.join(";")))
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
