//! O pedido e a resposta do ML Kit em JSON, como o Java (`aylis-tools/android/ml`) e o iPhone os
//! usam. As imagens e os dados grandes vão à parte.

use aylis_core::Image;
use aylis_core::messages::{t, tf};
use aylis_core::providers::*;
use serde_json::{Value, json};

/// A classe que faz o pedido, o JSON dele e as imagens.
pub struct Wire {
    pub item: &'static str,
    pub json: Value,
    pub images: Vec<Image>,
}

/// O nome da classe Java de cada item (`dev.aylis.ml.*`).
pub fn item_of(task: MlTask) -> &'static str {
    match task {
        MlTask::Barcodes => "Barcodes",
        MlTask::Faces => "Faces",
        MlTask::FaceMesh => "FaceMesh",
        MlTask::Labels => "Labels",
        MlTask::Objects => "Objects",
        MlTask::Pose => "Poses",
        MlTask::Selfie => "Selfie",
        MlTask::Subjects => "Subjects",
        MlTask::Ink => "Ink",
        MlTask::IdentifyLanguage => "Language",
        MlTask::Translate => "Translate",
        MlTask::Replies => "Replies",
        MlTask::Entities => "Entities",
        MlTask::ScanDocument => "DocScanner",
        MlTask::ScanCode => "CodeScan",
        MlTask::Generate => "Prompt",
        MlTask::Agent => "Agent",
        MlTask::Decide => "Decide",
        MlTask::Describe => "Describe",
        MlTask::Summarize => "Summarize",
        MlTask::Proofread => "Proofread",
        MlTask::Rewrite => "Rewrite",
        MlTask::Transcribe => "SpeechToText",
        MlTask::TranslateSpeech => "SpeechTranslate",
        MlTask::Speak => "TextToSpeech",
        MlTask::Embed => "Embed",
    }
}

/// `request` em JSON. `model_path`: grava o modelo do app e devolve o caminho do arquivo.
pub fn encode(request: MlRequest, model_path: impl Fn(&MlModelFile) -> Result<String, String>) -> Result<Wire, String> {
    use aylis_core::PropEnum;
    let item = item_of(request.task());
    let model = |m: &MlModelFile| if m.path.is_empty() { Ok(String::new()) } else { model_path(m) };
    let audio = |a: MlAudio| match a {
        MlAudio::Microphone => String::new(),
        MlAudio::File(path) => path,
    };
    let (json, images) = match request {
        MlRequest::Barcodes { image, formats } => (json!({ "formats": formats.names() }), vec![image]),
        MlRequest::Faces { image, mode, landmarks, contours, classify, tracking, min_size } => (
            json!({ "accurate": mode == DetectionMode::Accurate, "landmarks": landmarks, "contours": contours, "classify": classify, "tracking": tracking, "min_size": min_size }),
            vec![image],
        ),
        MlRequest::FaceMesh { image } | MlRequest::Subjects { image } | MlRequest::Describe { image } => (json!({}), vec![image]),
        MlRequest::Labels { image, model: m, min_confidence, max_results } => (json!({ "model": model(&m)?, "min_confidence": min_confidence, "max_results": max_results }), vec![image]),
        MlRequest::Objects { image, model: m, multiple, classify, tracking, min_confidence, max_results } => (
            json!({ "model": model(&m)?, "multiple": multiple, "classify": classify, "tracking": tracking, "min_confidence": min_confidence, "max_results": max_results }),
            vec![image],
        ),
        MlRequest::Pose { image, mode, tracking } => (json!({ "accurate": mode == DetectionMode::Accurate, "tracking": tracking }), vec![image]),
        MlRequest::Selfie { image, tracking } => (json!({ "tracking": tracking }), vec![image]),
        MlRequest::Ink { strokes, language, before, width, height, max_results } => (
            json!({ "strokes": strokes.to_json(), "language": language, "before": before, "width": width, "height": height, "max_results": max_results }),
            vec![],
        ),
        MlRequest::IdentifyLanguage { text, min_confidence } => (json!({ "text": text, "min_confidence": min_confidence }), vec![]),
        MlRequest::Translate { text, source, target } => (json!({ "text": text, "source": source, "target": target }), vec![]),
        MlRequest::Replies { messages } => (json!({ "messages": messages.to_json() }), vec![]),
        MlRequest::Entities { text, language, kinds } => (json!({ "text": text, "language": language, "kinds": kinds.names() }), vec![]),
        MlRequest::ScanDocument { mode, gallery, max_pages, pdf } => (json!({ "mode": mode.name(), "gallery": gallery, "max_pages": max_pages, "pdf": pdf }), vec![]),
        MlRequest::ScanCode { formats, auto_zoom, manual_input } => (json!({ "formats": formats.names(), "auto_zoom": auto_zoom, "manual_input": manual_input }), vec![]),
        MlRequest::Generate { prompt, images, instructions, session, temperature, top_k, max_tokens, candidates, preference } => (
            json!({ "prompt": prompt, "instructions": instructions, "session": session, "temperature": temperature, "top_k": top_k, "max_tokens": max_tokens, "candidates": candidates, "fast": preference == ModelPreference::Fast }),
            images,
        ),
        MlRequest::Agent { prompt, images, instructions, session, functions, max_turns } => (
            json!({ "prompt": prompt, "instructions": instructions, "session": session, "functions": functions.to_json(), "max_turns": max_turns }),
            images,
        ),
        MlRequest::Decide { text, images, questions } => (json!({ "text": text, "questions": questions.to_json() }), images),
        MlRequest::Summarize { text, input, length, language } => (json!({ "text": text, "input": input.name(), "length": length.name(), "language": language }), vec![]),
        MlRequest::Proofread { text, input, language } => (json!({ "text": text, "input": input.name(), "language": language }), vec![]),
        MlRequest::Rewrite { text, style, language } => (json!({ "text": text, "style": style.name(), "language": language }), vec![]),
        MlRequest::Transcribe { audio: a, language, mode, word_times } => (json!({ "file": audio(a), "language": language, "advanced": mode == SpeechMode::Advanced, "word_times": word_times }), vec![]),
        MlRequest::TranslateSpeech { audio: a, source, target, speak } => (json!({ "file": audio(a), "source": source, "target": target, "speak": speak }), vec![]),
        MlRequest::Speak { text, language, voice } => (json!({ "text": text, "language": language, "voice": voice }), vec![]),
        MlRequest::Voices { language } => (json!({ "voices": true, "language": language }), vec![]),
        MlRequest::Embed { text, image, task, title, dimensions } => (json!({ "text": text, "task": task.name(), "title": title, "dimensions": dimensions }), image.into_iter().collect()),
        MlRequest::Model { name, action, .. } => (json!({ "model_action": action.name(), "name": name }), vec![]),
        MlRequest::Models { .. } => (json!({ "model_action": "list" }), vec![]),
    };
    Ok(Wire { item, json, images })
}

/// O que o pedido espera de volta (o pedido vai embora ao rodar).
#[derive(Clone, Copy, PartialEq)]
pub enum Reply {
    Task(MlTask),
    Voices,
    Model,
    Models,
}

impl Reply {
    pub fn of(request: &MlRequest) -> Self {
        match request {
            MlRequest::Voices { .. } => Reply::Voices,
            MlRequest::Model { .. } => Reply::Model,
            MlRequest::Models { .. } => Reply::Models,
            other => Reply::Task(other.task()),
        }
    }
}

/// A resposta a partir do `result` do JSON; `blob` traz o RGBA e a máscara dos recortes.
pub fn decode(reply: Reply, v: &Value, blob: Vec<u8>) -> Result<MlAnswer, String> {
    fn items<R: Record>(v: &Value) -> Vec<R> {
        RecordField::from_json(&v["items"])
    }
    let text = |name: &str| v[name].as_str().unwrap_or_default().to_string();
    let texts = |name: &str| -> Vec<String> { RecordField::from_json(&v[name]) };
    let task = match reply {
        Reply::Voices => return Ok(MlAnswer::Voices(items(v))),
        Reply::Model => return Ok(MlAnswer::Model { name: text("name"), state: RecordField::from_json(&v["state"]) }),
        Reply::Models => return Ok(MlAnswer::Models(texts("names"))),
        Reply::Task(task) => task,
    };
    Ok(match task {
        MlTask::Barcodes => MlAnswer::Barcodes(items(v)),
        MlTask::ScanCode => MlAnswer::Code(items(v).into_iter().next()),
        MlTask::Faces => MlAnswer::Faces(items(v)),
        MlTask::FaceMesh => MlAnswer::FaceMesh(items(v)),
        MlTask::Labels => MlAnswer::Labels(items(v)),
        MlTask::Objects => MlAnswer::Objects(items(v)),
        MlTask::Pose => MlAnswer::Pose(items(v)),
        MlTask::Selfie | MlTask::Subjects => {
            let side = |name: &str| v[name].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
            let (width, height) = (side("width"), side("height"));
            let pixels = aylis_core::image::checked_size(width, height)?;
            // O RGBA (w × h × 4) e, em seguida, a máscara (w × h).
            if blob.len() != pixels + pixels / 4 {
                return Err(format!("{} ≠ {}", blob.len(), pixels + pixels / 4));
            }
            let mask = MlMask { width, height, data: std::sync::Arc::new(blob[pixels..].to_vec()) };
            let image = mask.cut(width, height, &blob[..pixels]).ok_or("cut")?;
            MlAnswer::Cutout { mask, image, subjects: items(v) }
        }
        MlTask::Ink => MlAnswer::Ink(items(v)),
        MlTask::IdentifyLanguage => MlAnswer::Languages(items(v)),
        MlTask::Translate => MlAnswer::Translation { text: text("text"), source: text("source") },
        MlTask::Replies => MlAnswer::Replies(texts("suggestions")),
        MlTask::Entities => {
            let mut found: Vec<TextEntity> = items(v);
            for e in found.iter_mut().filter(|e| e.kind == EntityKind::Money) {
                if let Some(value) = money(&e.text, &e.value) {
                    e.value = value;
                }
            }
            MlAnswer::Entities(found)
        }
        MlTask::ScanDocument => MlAnswer::Document { pages: texts("pages"), pdf: text("pdf") },
        MlTask::Generate | MlTask::Agent => {
            MlAnswer::Generated { text: text("text"), candidates: texts("candidates"), reason: RecordField::from_json(&v["reason"]), tokens: v["tokens"].as_i64().unwrap_or(0) }
        }
        MlTask::Decide => MlAnswer::Decisions(items(v)),
        MlTask::Describe | MlTask::Summarize | MlTask::Proofread | MlTask::Rewrite => MlAnswer::Text { text: text("text"), suggestions: texts("suggestions") },
        MlTask::Transcribe | MlTask::TranslateSpeech => MlAnswer::Speech { text: text("text"), words: RecordField::from_json(&v["words"]) },
        MlTask::Speak => MlAnswer::Spoken,
        MlTask::Embed => MlAnswer::Embedding { values: RecordField::from_json(&v["values"]), model: text("model") },
    })
}

/// O valor em dinheiro pelo texto: o ML Kit dá os centavos de "25,90" como 9, igual aos de "25,09".
/// `None`: o texto não tem centavos.
fn money(text: &str, value: &str) -> Option<String> {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let number = text.trim_matches(|c: char| !c.is_ascii_digit());
    let (whole, cents) = number.rsplit_once([',', '.'])?;
    let whole = digits(whole);
    if whole.is_empty() || !(1..=2).contains(&cents.len()) || !cents.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let currency = value.split_once(' ').map_or("", |v| v.1);
    Some(format!("{whole}.{cents:0<2} {currency}").trim_end().to_string())
}

/// O modelo do app num arquivo de `cache` (o ML Kit lê do disco); o mesmo conteúdo, o mesmo arquivo.
pub fn model_path(cache: &std::path::Path, model: &MlModelFile) -> Result<String, String> {
    use std::hash::{Hash, Hasher};
    let data = model.data.as_ref().ok_or_else(|| tf("arquivo não encontrado: {0}", &[&model.path]))?;
    let mut hasher = std::hash::DefaultHasher::new();
    data.hash(&mut hasher);
    let file = cache.join(format!("aylis-model-{:016x}.tflite", hasher.finish()));
    if std::fs::metadata(&file).map_or(true, |m| m.len() != data.len() as u64) {
        std::fs::write(&file, data.as_slice()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(file.to_string_lossy().into_owned())
}

/// A mensagem do Java na língua do app: o texto e, depois de cada `\u{1}`, um valor dele.
#[cfg_attr(target_os = "ios", allow(dead_code))]
pub fn message(text: &str) -> String {
    let mut parts = text.split('\u{1}');
    let template = parts.next().unwrap_or_default();
    let values: Vec<&str> = parts.collect();
    let values: Vec<&dyn std::fmt::Display> = values.iter().map(|v| v as &dyn std::fmt::Display).collect();
    if values.is_empty() { t(template) } else { tf(template, &values) }
}

/// As linhas do reconhecimento de texto.
pub fn ocr(v: &Value) -> OcrResult {
    let number = |v: &Value, name: &str| v[name].as_f64().unwrap_or_default() as f32;
    let text = |v: &Value| v["text"].as_str().unwrap_or_default().to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let word = |w: &Value| OcrWord { text: text(w), x: number(w, "x"), y: number(w, "y"), width: number(w, "width"), height: number(w, "height") };
    let line = |l: &Value| OcrLine {
        text: text(l),
        x: number(l, "x"),
        y: number(l, "y"),
        width: number(l, "width"),
        height: number(l, "height"),
        words: list(&l["words"]).iter().map(word).collect(),
    };
    let lines: Vec<OcrLine> = list(&v["lines"]).iter().map(line).collect();
    OcrResult { text: lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_and_its_answer_in_json() {
        let request = MlRequest::Translate { text: "olá".into(), source: "pt".into(), target: "en".into() };
        let reply = Reply::of(&request);
        let wire = encode(request, |_| unreachable!()).unwrap();
        assert_eq!((wire.item, wire.json["target"].as_str()), ("Translate", Some("en")));
        assert_eq!(decode(reply, &json!({ "text": "hello", "source": "pt" }), vec![]).unwrap(), MlAnswer::Translation { text: "hello".into(), source: "pt".into() });
        let code = json!({ "items": [{ "text": "789", "format": "ean13", "x": 3, "corners": [{ "x": 1, "y": 2 }] }] });
        let Ok(MlAnswer::Barcodes(codes)) = decode(Reply::Task(MlTask::Barcodes), &code, vec![]) else { panic!() };
        assert_eq!((codes[0].format, codes[0].x, codes[0].corners.len()), (BarcodeFormat::Ean13, 3.0, 1));
    }

    #[test]
    fn the_cents_come_from_the_text() {
        assert_eq!(money("R$ 25,90", "25.09 R$").as_deref(), Some("25.90 R$"));
        assert_eq!(money("$1,234.5", "1234.05 $").as_deref(), Some("1234.50 $"));
        assert_eq!(money("R$ 1.234", "1234.00 R$"), None);
    }

    #[test]
    fn the_message_of_the_java_carries_its_values() {
        assert_eq!(message("o ML Kit não tem a língua {0}\u{1}xx"), "o ML Kit não tem a língua xx");
        assert_eq!(message("falhou"), "falhou");
    }

    #[test]
    fn a_cutout_comes_in_the_blob() {
        let answer = decode(Reply::Task(MlTask::Selfie), &json!({ "width": 1, "height": 1 }), vec![1, 2, 3, 255, 128]).unwrap();
        let MlAnswer::Cutout { mask, image, .. } = answer else { panic!() };
        assert_eq!((mask.data[0], image.source().to_rgba8().unwrap().2[3]), (128, 128));
        assert!(decode(Reply::Task(MlTask::Selfie), &json!({ "width": 9, "height": 9 }), vec![]).is_err());
    }
}
