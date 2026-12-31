//! O reconhecimento de texto do ML Kit, o provedor padrão do `TextRecognizer` no Android e no
//! iPhone.

use std::sync::Arc;

use aylis_core::providers::{OcrProvider, OcrRecognizer, Provided};
use aylis_core::{Component, Image, PropEnum, properties};

/// O alfabeto do texto: cada um é um modelo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OcrScript {
    /// Pela língua do `TextRecognizer`.
    #[default]
    Auto,
    Latin,
    Chinese,
    Devanagari,
    Japanese,
    Korean,
}

impl PropEnum for OcrScript {
    const NAMES: &'static [&'static str] = &["auto", "latin", "chinese", "devanagari", "japanese", "korean"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Auto, Self::Latin, Self::Chinese, Self::Devanagari, Self::Japanese, Self::Korean].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

impl OcrScript {
    /// O alfabeto de `language` (BCP-47); o latino, se não é dos outros.
    pub fn of_language(language: &str) -> Self {
        match language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase().as_str() {
            "zh" => Self::Chinese,
            "ja" => Self::Japanese,
            "ko" => Self::Korean,
            "hi" | "mr" | "ne" | "sa" => Self::Devanagari,
            _ => Self::Latin,
        }
    }
}

/// O reconhecimento de texto do ML Kit do Google (Android e iPhone): o texto impresso em latino,
/// chinês, devanágari, japonês e coreano, sem internet.
#[derive(Default)]
pub struct MlKitOcr {
    /// O alfabeto procurado.
    pub script: OcrScript,
}

impl Component for MlKitOcr {
    fn class_name(&self) -> &'static str {
        "MlKitOcr"
    }

    properties! {
        script: OcrScript => "Behavior"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ocr(self))
    }
}

impl OcrProvider for MlKitOcr {
    fn languages(&self) -> Vec<String> {
        if cfg!(all(any(target_os = "android", target_os = "ios"), feature = "ml")) {
            ["pt", "en", "es", "fr", "de", "it", "nl", "pl", "tr", "vi", "id", "zh", "ja", "ko", "hi", "mr", "ne"].map(String::from).to_vec()
        } else {
            Vec::new()
        }
    }

    fn recognizer(&self) -> OcrRecognizer {
        let script = self.script;
        Arc::new(move |image: &Image, language: &str| {
            let script = if script == OcrScript::Auto { OcrScript::of_language(language) } else { script };
            read(image, script)
        })
    }
}

#[cfg(all(target_os = "android", feature = "ml"))]
fn read(image: &Image, script: OcrScript) -> Result<aylis_core::providers::OcrResult, String> {
    super::android::read_text(image, script)
}

#[cfg(all(target_os = "ios", feature = "ml"))]
fn read(image: &Image, script: OcrScript) -> Result<aylis_core::providers::OcrResult, String> {
    super::ios::read_text(image, script)
}

#[cfg(not(all(any(target_os = "android", target_os = "ios"), feature = "ml")))]
fn read(_: &Image, _: OcrScript) -> Result<aylis_core::providers::OcrResult, String> {
    Err(aylis_core::messages::t("o MlKitOcr só reconhece no Android e no iPhone, com a feature `ml` do aylis"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_follows_the_language() {
        assert_eq!(OcrScript::of_language("pt-BR"), OcrScript::Latin);
        assert_eq!(OcrScript::of_language(""), OcrScript::Latin);
        assert_eq!(OcrScript::of_language("zh-Hans"), OcrScript::Chinese);
        assert_eq!(OcrScript::of_language("hi_IN"), OcrScript::Devanagari);
    }
}
