//! O aprendizado de máquina no aparelho: um componente (não visual) por item, com o provedor em
//! `provider` ([`MlProvider`], do núcleo). Sem provedor ligado, vale o ML Kit do Google, no Android
//! e no iPhone; nas outras plataformas (e nos itens que o ML Kit não tem no iPhone), o pedido volta
//! com o erro que diz isso, e um provedor do app entra pelo mesmo trait. O `BarcodeScanner` lê em
//! todas: fora do celular, pelo [`RxingProvider`].
//!
//! Nada trava a tela: o método devolve o número do pedido na hora, o trabalho roda numa thread e o
//! resultado volta num evento com o mesmo número (ou no `on_error`). Os que leem imagem também leem
//! ao vivo: com `source` (a `CameraView`, o `VideoPlayer`, o `Image`) e `live`, o quadro mais novo
//! vai a cada `live_interval`, um pedido por vez.

#[cfg(all(target_os = "android", feature = "ml"))]
mod android;
mod barcodes;
mod components;
#[cfg(any(test, all(any(target_os = "android", target_os = "ios"), feature = "ml")))]
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
mod wire;
#[cfg(all(target_os = "ios", feature = "ml"))]
mod ios;
mod ocr;

pub use barcodes::RxingProvider;
pub use components::*;
pub use ocr::{MlKitOcr, OcrScript};

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aylis_core::messages::{t, tf};
use aylis_core::providers::*;
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, Image, MethodInfo, PropEnum, PropKind, PropValue, Ui, properties};

/// De onde vêm os modelos do ML Kit no Android.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MlKitModels {
    /// Dentro do app: funciona na hora e sem internet, com o app maior.
    #[default]
    Bundled,
    /// Baixados pelo Google Play Services (nos itens que têm essa opção): o app fica menor, mas o
    /// primeiro uso pode esperar o download.
    PlayServices,
}

impl PropEnum for MlKitModels {
    const NAMES: &'static [&'static str] = &["bundled", "play_services"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Bundled, Self::PlayServices].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O ML Kit do Google, o provedor padrão dos componentes de aprendizado de máquina no Android e no
/// iPhone. Só é preciso pôr um no form para escolher de onde vêm os modelos (vale para o app todo,
/// e quem lê é a compilação).
#[derive(Default)]
pub struct MlKitProvider {
    /// Dentro do app (funciona na hora e sem internet) ou pelo Google Play Services (o app menor). Só no Android.
    pub models: MlKitModels,
}

impl Component for MlKitProvider {
    fn class_name(&self) -> &'static str {
        "MlKitProvider"
    }

    properties! {
        models: MlKitModels => "Behavior"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ml(self))
    }
}

impl MlProvider for MlKitProvider {
    fn runner(&self) -> MlRunner {
        ml_kit()
    }
}

/// Quem faz `task` sem provedor ligado.
fn default_runner(task: MlTask) -> MlRunner {
    if task == MlTask::Barcodes && !cfg!(any(target_os = "android", target_os = "ios")) { Arc::new(barcodes::run) } else { ml_kit() }
}

/// O ML Kit desta plataforma.
fn ml_kit() -> MlRunner {
    #[cfg(all(target_os = "android", feature = "ml"))]
    return Arc::new(android::run);
    #[cfg(all(target_os = "ios", feature = "ml"))]
    return Arc::new(ios::run);
    #[cfg(all(any(target_os = "android", target_os = "ios"), not(feature = "ml")))]
    return Arc::new(|_: MlRequest, _: &MlJob| Err(t("o ML Kit ficou fora deste app: ligue a feature `ml` do aylis")));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Arc::new(|request: MlRequest, _: &MlJob| Err(tf("sem provedor para {0}: o ML Kit só existe no Android e no iPhone (ligue um em `provider`)", &[&request.task().name()])))
}

/// O que os pedidos de todos os componentes guardam.
#[derive(Default)]
pub struct MlBase {
    next: i64,
    jobs: Vec<(i64, MlJob)>,
    calls: Arc<Calls>,
    cutout: Option<(MlMask, Image)>,
    /// A última imagem lida ao vivo.
    live_image: u64,
}

impl Drop for MlBase {
    /// O componente liberado não deixa pedido rodando (o microfone aberto, um download).
    fn drop(&mut self) {
        self.jobs.iter().for_each(|(_, job)| job.cancel());
    }
}

/// As funções que o `LanguageAgent` espera do app.
#[derive(Default)]
struct Calls {
    next: AtomicI64,
    waiting: Mutex<HashMap<i64, mpsc::Sender<String>>>,
}

/// O que cada componente diz de si para o que é igual em todos.
trait MlComponent: Component + Sized {
    const EXTRA: Extra;
    fn base(&mut self) -> &mut MlBase;
    fn provider(&self) -> Option<ComponentId>;
    /// De onde ler ao vivo e o intervalo, em ms (`None`: parado).
    fn live(&self) -> Option<(ComponentId, f64)> {
        None
    }
    fn live_request(&self, _image: Image) -> Option<MlRequest> {
        None
    }
}

/// O que um componente tem além dos pedidos dele.
#[derive(Clone, Copy)]
enum Extra {
    Plain,
    /// Lê uma imagem ao vivo.
    Live,
    /// Também guarda o recorte.
    Cutout,
    /// Tem modelo para baixar; os da tradução, da escrita e das entidades (por língua) também se
    /// listam e apagam.
    Models(MlTask),
    /// O `LanguageAgent`: o modelo e as respostas do app.
    Agent,
    /// Tem modelo e um `stop`.
    Speech(MlTask),
}

const CANCEL: MethodInfo = MethodInfo::new("cancel", &[PropKind::Int], None).params(&["request"]);
const CHECK: MethodInfo = MethodInfo::new("check_model", &[PropKind::String], Some(PropKind::Int)).params(&["name"]);
const DOWNLOAD: MethodInfo = MethodInfo::new("download_model", &[PropKind::String], Some(PropKind::Int)).params(&["name"]);
const DELETE: MethodInfo = MethodInfo::new("delete_model", &[PropKind::String], Some(PropKind::Int)).params(&["name"]);
const MODELS: MethodInfo = MethodInfo::new("models", &[], Some(PropKind::Int));
const CUTOUT: MethodInfo = MethodInfo::new("cutout", &[], Some(PropKind::String));
const ANSWER: MethodInfo = MethodInfo::new("answer", &[PropKind::Int, PropKind::String], None).params(&["call", "result"]);
const STOP: MethodInfo = MethodInfo::new("stop", &[], None);

impl Extra {
    const fn methods(self) -> &'static [MethodInfo] {
        match self {
            Extra::Plain | Extra::Live => &[CANCEL],
            Extra::Cutout => &[CANCEL, CUTOUT],
            Extra::Models(MlTask::Ink | MlTask::Translate | MlTask::Entities) => &[CANCEL, CHECK, DOWNLOAD, DELETE, MODELS],
            Extra::Models(_) => &[CANCEL, CHECK, DOWNLOAD],
            Extra::Agent => &[CANCEL, CHECK, DOWNLOAD, ANSWER],
            Extra::Speech(_) => &[CANCEL, CHECK, DOWNLOAD, STOP],
        }
    }

    fn task(self) -> Option<MlTask> {
        match self {
            Extra::Models(task) | Extra::Speech(task) => Some(task),
            Extra::Agent => Some(MlTask::Agent),
            _ => None,
        }
    }
}

/// Os métodos de `a` e os de `b`.
const fn joined<const N: usize>(a: &[MethodInfo], b: &[MethodInfo]) -> [MethodInfo; N] {
    let mut out = [CANCEL; N];
    let mut i = 0;
    while i < N {
        out[i] = if i < a.len() { a[i] } else { b[i - a.len()] };
        i += 1;
    }
    out
}

/// Os métodos comuns, pelo nome.
fn common_invoke<T: MlComponent>(c: &mut T, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
    if !T::EXTRA.methods().iter().any(|m| m.name == method) {
        return Err(tf("{0} não tem o método '{1}'", &[&c.class_name(), &method]));
    }
    let name = text_of(args.first());
    let model = |action| T::EXTRA.task().map(|task| MlRequest::Model { task, name: name.clone(), action });
    let request = match method {
        "cancel" => {
            c.base().cancel(i64::read(args.first(), "request")?);
            None
        }
        "stop" => {
            c.base().finish_all();
            None
        }
        "answer" => {
            let call = i64::read(args.first(), "call")?;
            if !c.base().answer(call, &text_of(args.get(1))) {
                return Err(tf("a chamada {0} não está esperando resposta", &[&call]));
            }
            None
        }
        "cutout" => {
            let png = c.base().cutout.as_ref().and_then(|(_, i)| i.source().to_rgba8().and_then(|(w, h, p)| aylis_core::image::encode_png(w, h, &p)));
            return Ok(PropValue::String(png.map(|p| aylis_core::image::encode_base64(&p)).unwrap_or_default()));
        }
        "check_model" => model(ModelAction::Status),
        "download_model" => model(ModelAction::Download),
        "delete_model" => model(ModelAction::Delete),
        _ => T::EXTRA.task().map(|task| MlRequest::Models { task }),
    };
    let Some(request) = request else { return Ok(PropValue::Null) };
    let provider = c.provider();
    let (number, job) = c.base().open(&ctx.ui.poster(), ctx.id);
    launch::<T>(ctx.ui, ctx.id, provider, number, job, request);
    Ok(PropValue::Int(number))
}

/// Um passo da leitura ao vivo: a imagem mais nova do `source`, se mudou e nada está em andamento.
fn live_tick<T: MlComponent>(c: &mut T, ctx: &mut EventCtx<'_>) {
    let Some((source, _)) = c.live() else { return };
    if !c.base().jobs.is_empty() {
        return;
    }
    let Some(Provided::Frames(frames)) = ctx.ui.provided(source) else { return };
    let Some(image) = frames.current_image(ctx.ui) else { return };
    if std::mem::replace(&mut c.base().live_image, image.id()) == image.id() {
        return;
    }
    let Some(request) = c.live_request(image) else { return };
    let provider = c.provider();
    let (number, job) = c.base().open(&ctx.ui.poster(), ctx.id);
    launch::<T>(ctx.ui, ctx.id, provider, number, job, request);
}

/// Começa `request` e devolve o número dele.
fn start<T: MlComponent>(ui: &mut Ui, id: ComponentId, request: MlRequest) -> i64 {
    let poster = ui.poster();
    let Some(c) = ui.get_mut::<T>(id) else { return 0 };
    let provider = c.provider();
    let (number, job) = c.base().open(&poster, id);
    launch::<T>(ui, id, provider, number, job, request);
    number
}

/// Roda `request` numa thread, com o componente fora do lugar (o `invoke`) ou não.
fn launch<T: MlComponent>(ui: &mut Ui, id: ComponentId, provider: Option<ComponentId>, number: i64, job: MlJob, mut request: MlRequest) {
    let run = match provider.and_then(|p| ui.provided(p)) {
        Some(Provided::Ml(p)) => p.runner(),
        _ => default_runner(request.task()),
    };
    // O modelo do app, lido aqui: quem faz o pedido não alcança os arquivos do projeto.
    if let MlRequest::Labels { model, .. } | MlRequest::Objects { model, .. } = &mut request
        && !model.path.is_empty()
    {
        model.data = ui.services().resources.as_ref().and_then(|r| r.read(&model.path)).map(Arc::new);
    }
    let watched = job.clone();
    ui.background(
        id,
        move || match &request {
            MlRequest::Labels { model, .. } | MlRequest::Objects { model, .. } if !model.path.is_empty() && model.data.is_none() => {
                Err(tf("arquivo não encontrado: {0}", &[&model.path]))
            }
            _ => run(request, &job),
        },
        move |ui, result| {
            if let Some(c) = ui.get_mut::<T>(id) {
                let base = c.base();
                base.jobs.retain(|(n, _)| *n != number);
                if let Ok(MlAnswer::Cutout { mask, image, .. }) = &result {
                    base.cutout = Some((mask.clone(), image.clone()));
                }
            }
            if !watched.cancelled() {
                deliver(ui, id, number, result);
            }
        },
    );
}

impl MlBase {
    /// O número e o andamento de um pedido novo.
    fn open(&mut self, poster: &aylis_core::Poster, id: ComponentId) -> (i64, MlJob) {
        self.next += 1;
        let number = self.next;
        let (to_partial, to_call, calls) = (poster.clone(), poster.clone(), self.calls.clone());
        let partial = move |part: MlPartial| {
            to_partial.post_to(id, move |ui| match part {
                MlPartial::Text(text) => fire(ui, id, "on_partial", &PartialText { id: number, text, finished: false }),
                MlPartial::Sentence(text) => fire(ui, id, "on_partial", &PartialText { id: number, text, finished: true }),
                MlPartial::Progress { done, total } => fire(ui, id, "on_progress", &MlProgress { id: number, done, total }),
                MlPartial::Level(level) => {
                    ui.fire(id, "on_level", &EventArgs::Value(PropValue::Float(level)));
                }
            });
        };
        let stopped = Arc::new(AtomicBool::new(false));
        let call_stopped = stopped.clone();
        let call = move |name: &str, arguments: &str| {
            let call = calls.next.fetch_add(1, Ordering::SeqCst) + 1;
            let (sender, answer) = mpsc::channel();
            if let Ok(mut waiting) = calls.waiting.lock() {
                waiting.insert(call, sender);
            }
            let event = AgentCall { id: number, call, name: name.to_string(), arguments: arguments.to_string() };
            to_call.post_to(id, move |ui| fire(ui, id, "on_call", &event));
            loop {
                match answer.recv_timeout(Duration::from_millis(250)) {
                    Ok(text) => return Ok(text),
                    // O pedido cancelado, ou o componente liberado, não espera a resposta.
                    Err(mpsc::RecvTimeoutError::Timeout) if !call_stopped.load(Ordering::SeqCst) => {}
                    Err(_) => {
                        if let Ok(mut waiting) = calls.waiting.lock() {
                            waiting.remove(&call);
                        }
                        return Err(t("cancelado"));
                    }
                }
            }
        };
        let job = MlJob::new(partial, call);
        job.on_stop(move |cancelled| {
            stopped.fetch_or(cancelled, Ordering::SeqCst);
        });
        self.jobs.push((number, job.clone()));
        (number, job)
    }

    fn cancel(&self, number: i64) {
        self.jobs.iter().filter(|(n, _)| *n == number).for_each(|(_, job)| job.cancel());
    }

    fn finish_all(&self) {
        self.jobs.iter().for_each(|(_, job)| job.finish());
    }

    /// Entrega o resultado da função que o agente chamou; `false`: ninguém espera por ele.
    fn answer(&self, call: i64, result: &str) -> bool {
        let sender = self.calls.waiting.lock().ok().and_then(|mut w| w.remove(&call));
        sender.is_some_and(|s| s.send(result.to_string()).is_ok())
    }
}

/// Dispara `event` com o registro em JSON.
fn fire(ui: &mut Ui, id: ComponentId, event: &str, record: &impl Record) {
    ui.fire(id, event, &EventArgs::Text(record.to_json_text()));
}

/// O evento de cada resposta.
fn deliver(ui: &mut Ui, id: ComponentId, number: i64, result: Result<MlAnswer, String>) {
    let answer = match result {
        Ok(answer) => answer,
        Err(message) => {
            // Ao vivo, o mesmo erro viria a cada quadro: a leitura para e o app decide.
            if ui.get_prop(id, "live").is_ok_and(|v| v == PropValue::Bool(true)) {
                let _ = ui.set_prop(id, "live", false);
            }
            return fire(ui, id, "on_error", &MlFailure { id: number, message });
        }
    };
    match answer {
        MlAnswer::Barcodes(barcodes) => fire(ui, id, "on_scanned", &BarcodeResult { id: number, barcodes }),
        MlAnswer::Code(barcode) => fire(ui, id, "on_scanned", &BarcodeResult { id: number, barcodes: barcode.into_iter().collect() }),
        MlAnswer::Faces(faces) => fire(ui, id, "on_detected", &FaceResult { id: number, faces }),
        MlAnswer::FaceMesh(faces) => fire(ui, id, "on_detected", &FaceMeshResult { id: number, faces }),
        MlAnswer::Labels(labels) => fire(ui, id, "on_labeled", &LabelResult { id: number, labels }),
        MlAnswer::Objects(objects) => fire(ui, id, "on_detected", &ObjectResult { id: number, objects }),
        MlAnswer::Pose(points) => fire(ui, id, "on_detected", &PoseResult { id: number, points }),
        MlAnswer::Cutout { mask, subjects, .. } => fire(ui, id, "on_segmented", &SegmentResult { id: number, width: mask.width.into(), height: mask.height.into(), subjects }),
        MlAnswer::Ink(candidates) => {
            let text = candidates.first().map(|c| c.text.clone()).unwrap_or_default();
            fire(ui, id, "on_recognized", &InkResult { id: number, text, candidates });
        }
        MlAnswer::Languages(candidates) => {
            let language = candidates.first().map_or_else(|| "und".to_string(), |c| c.language.clone());
            fire(ui, id, "on_identified", &LanguageResult { id: number, language, candidates });
        }
        MlAnswer::Translation { text, source } => fire(ui, id, "on_translated", &TranslationResult { id: number, text, source }),
        MlAnswer::Replies(suggestions) => fire(ui, id, "on_suggested", &ReplyResult { id: number, suggestions }),
        MlAnswer::Entities(entities) => fire(ui, id, "on_extracted", &EntityResult { id: number, entities }),
        MlAnswer::Document { pages, pdf } => fire(ui, id, "on_scanned", &DocumentScanResult { id: number, pages, pdf }),
        MlAnswer::Generated { text, candidates, reason, tokens } => fire(ui, id, "on_answer", &GeneratedResult { id: number, text, candidates, reason, tokens }),
        MlAnswer::Decisions(answers) => fire(ui, id, "on_decided", &DecisionResult { id: number, answers }),
        MlAnswer::Text { text, suggestions } => fire(ui, id, "on_text", &TextResult { id: number, text, suggestions }),
        MlAnswer::Speech { text, words } => fire(ui, id, "on_speech", &SpeechResult { id: number, text, words }),
        MlAnswer::Spoken => {
            ui.fire(id, "on_spoken", &EventArgs::Value(PropValue::Int(number)));
        }
        MlAnswer::Voices(voices) => fire(ui, id, "on_voices", &VoicesResult { id: number, voices }),
        MlAnswer::Embedding { values, model } => fire(ui, id, "on_embedded", &EmbeddingResult { id: number, values, model }),
        MlAnswer::Model { name, state } => fire(ui, id, "on_model", &ModelResult { id: number, name, state }),
        MlAnswer::Models(names) => fire(ui, id, "on_models", &ModelsResult { id: number, names }),
    }
}

/// Um argumento de um método: o tipo no catálogo e o valor que vem pelo nome.
trait MethodArg: Sized {
    const KIND: PropKind;
    fn read(value: Option<&PropValue>, name: &str) -> Result<Self, String>;
}

fn text_of(value: Option<&PropValue>) -> String {
    value.and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
}

impl MethodArg for String {
    const KIND: PropKind = PropKind::String;
    fn read(value: Option<&PropValue>, _: &str) -> Result<Self, String> {
        Ok(text_of(value))
    }
}

impl MethodArg for i64 {
    const KIND: PropKind = PropKind::Int;
    fn read(value: Option<&PropValue>, name: &str) -> Result<Self, String> {
        value.and_then(|v| v.to_i64().ok()).ok_or_else(|| tf("{0}: número esperado", &[&name]))
    }
}

/// Pelo nome, a imagem vai como o arquivo (PNG, JPEG...) em base64, como no `TextRecognizer`.
impl MethodArg for Image {
    const KIND: PropKind = PropKind::String;
    fn read(value: Option<&PropValue>, name: &str) -> Result<Self, String> {
        aylis_core::image::decode_base64(&text_of(value))
            .filter(|b| !b.is_empty())
            .map(Image::encoded)
            .ok_or_else(|| tf("{0}: a imagem vai em base64 (o arquivo PNG, JPEG ou BMP)", &[&name]))
    }
}

impl<R: Record> MethodArg for Vec<R> {
    const KIND: PropKind = PropKind::RecordList(R::INFO);
    fn read(value: Option<&PropValue>, name: &str) -> Result<Self, String> {
        records(&text_of(value)).map_err(|e| format!("{name}: {e}"))
    }
}

/// Os registros de uma lista em JSON (vazia: nenhum).
fn records<R: Record>(text: &str) -> Result<Vec<R>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<serde_json::Value>(text).map(|v| RecordField::from_json(&v)).map_err(|e| e.to_string())
}

pub(crate) fn register(ui: &mut Ui) {
    ui.register_class::<MlKitProvider>("Providers");
    ui.register_class::<RxingProvider>("Providers");
    ui.register_class::<MlKitOcr>("Providers");
    components::register(ui);
}
