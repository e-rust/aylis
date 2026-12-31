//! Os componentes, um por item. O que é igual em todos (o provedor, os números dos pedidos, o
//! `cancel`, a leitura ao vivo e os modelos) vem do [`MlComponent`] e do [`ml_component!`].

use aylis_core::messages::{t, tf};
use aylis_core::providers::*;
use aylis_core::{Component, ComponentId, EventCtx, Image, MethodInfo, PropKind, PropValue, Timed, Ui, properties};

use super::{Extra, MethodArg, MlBase, MlComponent, common_invoke, joined, launch, records, start};

/// O que se repete num componente: os métodos (que fazem um pedido) pelo nome e em Rust, o
/// provedor e a leitura ao vivo.
macro_rules! ml_component {
    (
        $name:ident, $extra:expr, default $main:ident $(, live $live:ident)?;
        props { $($props:tt)* }
        $($(#[$meta:meta])* fn $method:ident($me:ident $(, $arg:ident: $ty:ty)*) => $body:expr;)*
    ) => {
        impl MlComponent for $name {
            const EXTRA: Extra = $extra;
            fn base(&mut self) -> &mut MlBase {
                &mut self.base
            }
            fn provider(&self) -> Option<ComponentId> {
                self.provider
            }
            $(
                fn live(&self) -> Option<(ComponentId, f64)> {
                    self.source.filter(|_| self.live).map(|s| (s, self.live_interval))
                }
                fn live_request(&self, image: Image) -> Option<MlRequest> {
                    Some(self.$live(image))
                }
            )?
        }

        impl $name {
            $($(#[$meta])*
            /// Devolve o número do pedido (0: o componente não existe).
            pub fn $method(ui: &mut Ui, id: ComponentId $(, $arg: $ty)*) -> i64 {
                let request = match ui.get::<$name>(id) {
                    Some($me) => $body,
                    None => return 0,
                };
                start::<$name>(ui, id, request)
            })*

            /// Desiste do pedido `request`: nenhum evento dele chega mais.
            pub fn cancel(ui: &mut Ui, id: ComponentId, request: i64) {
                if let Some(c) = ui.get::<$name>(id) {
                    c.base.cancel(request);
                }
            }
        }

        impl Component for $name {
            fn class_name(&self) -> &'static str {
                stringify!($name)
            }

            properties! { $($props)* }

            fn default_event(&self) -> Option<&'static str> {
                Some(stringify!($main))
            }

            fn methods(&self) -> &'static [MethodInfo] {
                const OWN: &[MethodInfo] = &[$(MethodInfo::new(stringify!($method), &[$(<$ty as MethodArg>::KIND),*], Some(PropKind::Int)).params(&[$(stringify!($arg)),*])),*];
                const COMMON: &[MethodInfo] = $extra.methods();
                const ALL: [MethodInfo; OWN.len() + COMMON.len()] = joined(OWN, COMMON);
                &ALL
            }

            #[allow(unused_variables, unused_mut)]
            fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
                let mut values = args.iter();
                let request = match method {
                    $(stringify!($method) => {
                        $(let $arg = <$ty as MethodArg>::read(values.next(), stringify!($arg))?;)*
                        let $me = &*self;
                        $body
                    })*
                    _ => return common_invoke(self, ctx, method, args),
                };
                let (number, job) = self.base.open(&ctx.ui.poster(), ctx.id);
                launch::<$name>(ctx.ui, ctx.id, self.provider, number, job, request);
                Ok(PropValue::Int(number))
            }

            fn notification(&mut self, freed: ComponentId) {
                if self.provider == Some(freed) {
                    self.provider = None;
                }
                $(let _ = stringify!($live);
                if self.source == Some(freed) {
                    self.source = None;
                })?
            }

            fn timed(&self) -> Option<&dyn Timed> {
                Some(self)
            }

            fn timed_mut(&mut self) -> Option<&mut dyn Timed> {
                Some(self)
            }
        }

        impl Timed for $name {
            fn timer_interval(&self) -> Option<f64> {
                self.live().map(|(_, ms)| (ms / 1000.0).max(0.001))
            }

            fn timer(&mut self, ctx: &mut EventCtx<'_>) {
                super::live_tick(self, ctx);
            }
        }
    };
}

/// Um modelo do app pelo caminho (o arquivo é lido ao começar o pedido).
fn model_file(path: &str) -> MlModelFile {
    MlModelFile { path: path.trim().to_string(), data: None }
}

/// Lê códigos de barras e QR Codes numa imagem ou ao vivo: `scan(image)` devolve o número do
/// pedido e os códigos chegam no `on_scanned`.
pub struct BarcodeScanner {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Os formatos procurados (nenhum: todos). Menos formatos, leitura mais rápida.
    pub formats: BarcodeFormats,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for BarcodeScanner {
    fn default() -> Self {
        Self { provider: None, formats: BarcodeFormats::default(), source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl BarcodeScanner {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Barcodes { image, formats: self.formats }
    }
}

ml_component! {
    BarcodeScanner, Extra::Live, default on_scanned, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        formats: BarcodeFormats => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_scanned: BarcodeResult, on_error: MlFailure
    }
    /// Lê os códigos de `image`.
    fn scan(me, image: Image) => me.image_request(image);
}

/// Acha rostos: a posição, a inclinação da cabeça e, se pedido, os pontos, os contornos, o sorriso
/// e os olhos abertos. Não diz de quem é o rosto.
pub struct FaceDetector {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Rápido (ao vivo) ou preciso (uma foto).
    pub mode: DetectionMode,
    /// Os olhos, o nariz, as orelhas, as bochechas e a boca.
    pub landmarks: bool,
    /// O contorno do rosto e das partes dele (só no maior rosto da imagem).
    pub contours: bool,
    /// A chance de sorriso e de cada olho aberto.
    pub classify: bool,
    /// O mesmo número para o mesmo rosto de um quadro para o outro.
    pub tracking: bool,
    /// O menor rosto procurado, em fração da largura da imagem.
    pub min_size: f64,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for FaceDetector {
    fn default() -> Self {
        Self { provider: None, mode: DetectionMode::Fast, landmarks: false, contours: false, classify: false, tracking: false, min_size: 0.1, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl FaceDetector {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Faces { image, mode: self.mode, landmarks: self.landmarks, contours: self.contours, classify: self.classify, tracking: self.tracking, min_size: self.min_size }
    }
}

ml_component! {
    FaceDetector, Extra::Live, default on_detected, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        mode: DetectionMode => "Behavior",
        landmarks: bool => "Behavior",
        contours: bool => "Behavior",
        classify: bool => "Behavior",
        tracking: bool => "Behavior",
        min_size: f64 [min(0.0), max(1.0)] => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_detected: FaceResult, on_error: MlFailure
    }
    /// Acha os rostos de `image`.
    fn detect(me, image: Image) => me.image_request(image);
}

/// A malha do rosto: 468 pontos com profundidade e os triângulos, para efeitos e medidas. O ML Kit
/// só tem no Android, para rostos a até uns 2 metros.
pub struct FaceMeshDetector {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for FaceMeshDetector {
    fn default() -> Self {
        Self { provider: None, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl FaceMeshDetector {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::FaceMesh { image }
    }
}

ml_component! {
    FaceMeshDetector, Extra::Live, default on_detected, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_detected: FaceMeshResult, on_error: MlFailure
    }
    /// Acha a malha dos rostos de `image`.
    fn detect(me, image: Image) => me.image_request(image);
}

/// Diz o que aparece numa imagem (mais de 400 categorias, em inglês), ou as categorias de um modelo do
/// app.
pub struct ImageLabeler {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Um modelo do app em TensorFlow Lite (`assets/flores.tflite`); vazio, o padrão.
    pub model: String,
    /// A menor confiança que entra no resultado.
    pub min_confidence: f64,
    /// Quantas categorias, no máximo (0: todas).
    pub max_results: i64,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for ImageLabeler {
    fn default() -> Self {
        Self { provider: None, model: String::new(), min_confidence: 0.5, max_results: 0, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl ImageLabeler {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Labels { image, model: model_file(&self.model), min_confidence: self.min_confidence, max_results: self.max_results }
    }
}

ml_component! {
    ImageLabeler, Extra::Live, default on_labeled, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        model: String => "Behavior",
        min_confidence: f64 [min(0.0), max(1.0)] => "Behavior",
        max_results: i64 [min(0.0)] => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_labeled: LabelResult, on_error: MlFailure
    }
    /// Diz o que aparece em `image`.
    fn label(me, image: Image) => me.image_request(image);
}

/// Acha objetos numa imagem e, ao vivo, segue cada um; com um modelo do app, diz o que são.
pub struct ObjectDetector {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Um modelo de classificação do app em TensorFlow Lite; vazio, o padrão (moda, comida, casa, lugar e planta).
    pub model: String,
    /// Até cinco objetos; desligado, só o mais evidente.
    pub multiple: bool,
    /// As categorias de cada objeto.
    pub classify: bool,
    /// O mesmo número para o mesmo objeto de um quadro para o outro.
    pub tracking: bool,
    /// A menor confiança de uma categoria (com um modelo do app).
    pub min_confidence: f64,
    /// Quantas categorias por objeto, no máximo (0: o padrão; com um modelo do app).
    pub max_results: i64,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for ObjectDetector {
    fn default() -> Self {
        Self { provider: None, model: String::new(), multiple: true, classify: true, tracking: false, min_confidence: 0.5, max_results: 0, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl ObjectDetector {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Objects { image, model: model_file(&self.model), multiple: self.multiple, classify: self.classify, tracking: self.tracking, min_confidence: self.min_confidence, max_results: self.max_results }
    }
}

ml_component! {
    ObjectDetector, Extra::Live, default on_detected, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        model: String => "Behavior",
        multiple: bool => "Behavior",
        classify: bool => "Behavior",
        tracking: bool => "Behavior",
        min_confidence: f64 [min(0.0), max(1.0)] => "Behavior",
        max_results: i64 [min(0.0)] => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_detected: ObjectResult, on_error: MlFailure
    }
    /// Acha os objetos de `image`.
    fn detect(me, image: Image) => me.image_request(image);
}

/// Acha os 33 pontos do corpo de uma pessoa (ombros, cotovelos, joelhos...), com a profundidade e a
/// confiança de cada um.
pub struct PoseDetector {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Rápido (ao vivo) ou preciso (uma foto).
    pub mode: DetectionMode,
    /// Segue a mesma pessoa de um quadro para o outro.
    pub tracking: bool,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for PoseDetector {
    fn default() -> Self {
        Self { provider: None, mode: DetectionMode::Fast, tracking: false, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl PoseDetector {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Pose { image, mode: self.mode, tracking: self.tracking }
    }
}

ml_component! {
    PoseDetector, Extra::Live, default on_detected, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        mode: DetectionMode => "Behavior",
        tracking: bool => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_detected: PoseResult, on_error: MlFailure
    }
    /// Acha os pontos do corpo em `image`.
    fn detect(me, image: Image) => me.image_request(image);
}

/// Separa as pessoas do fundo: o recorte (com o fundo transparente) fica em `cutout`.
pub struct SelfieSegmenter {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// Suaviza a máscara de um quadro para o outro.
    pub tracking: bool,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for SelfieSegmenter {
    fn default() -> Self {
        Self { provider: None, tracking: false, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl SelfieSegmenter {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Selfie { image, tracking: self.tracking }
    }
}

ml_component! {
    SelfieSegmenter, Extra::Cutout, default on_segmented, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        tracking: bool => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_segmented: SegmentResult, on_error: MlFailure
    }
    /// Separa as pessoas de `image`.
    fn segment(me, image: Image) => me.image_request(image);
}

/// Separa do fundo o que está em destaque na imagem (pessoas, bichos, objetos): o recorte fica em
/// `cutout`. O ML Kit só tem no Android, e o Google Play Services baixa o modelo.
pub struct SubjectSegmenter {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`.
    pub source: Option<ComponentId>,
    /// Lê a imagem do `source` sem parar (um erro desliga).
    pub live: bool,
    /// O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera).
    pub live_interval: f64,
    base: MlBase,
}

impl Default for SubjectSegmenter {
    fn default() -> Self {
        Self { provider: None, source: None, live: false, live_interval: 200.0, base: MlBase::default() }
    }
}

impl SubjectSegmenter {
    fn image_request(&self, image: Image) -> MlRequest {
        MlRequest::Subjects { image }
    }
}

ml_component! {
    SubjectSegmenter, Extra::Cutout, default on_segmented, live image_request;
    props {
        provider: Option<ComponentId> => "Behavior",
        source: Option<ComponentId> => "Behavior",
        live: bool => "Behavior",
        live_interval: f64 as Duration [min(0.0)] => "Behavior";
        events: on_segmented: SegmentResult, on_error: MlFailure
    }
    /// Separa os assuntos de `image`.
    fn segment(me, image: Image) => me.image_request(image);
}

/// Lê a escrita à mão pelos traços (não pela imagem), em mais de 300 línguas, e também formas e emoji.
/// O modelo da língua é baixado no primeiro uso.
pub struct InkRecognizer {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// A língua (BCP-47), ou `zxx-Zsym-x-autodraw` (desenhos), `zxx-Zsye-x-emoji` e `zxx-Zsym-x-shapes`.
    pub language: String,
    /// Quantos textos possíveis.
    pub max_results: i64,
    /// A largura da área onde se escreve, na medida dos traços (0: não se sabe); ajuda a separar `o` de `O`.
    pub area_width: f64,
    /// A altura da área (ou da linha) onde se escreve.
    pub area_height: f64,
    base: MlBase,
}

impl Default for InkRecognizer {
    fn default() -> Self {
        Self { provider: None, language: "pt-BR".into(), max_results: 5, area_width: 0.0, area_height: 0.0, base: MlBase::default() }
    }
}

ml_component! {
    InkRecognizer, Extra::Models(MlTask::Ink), default on_recognized;
    props {
        provider: Option<ComponentId> => "Behavior",
        language: String => "Behavior",
        max_results: i64 [min(1.0), max(20.0)] => "Behavior",
        area_width: f64 [min(0.0)] => "Behavior",
        area_height: f64 [min(0.0)] => "Behavior";
        events: on_recognized: InkResult, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Lê os traços; `before` é o texto que já está antes deles.
    fn recognize(me, strokes: Vec<InkStroke>, before: String) => MlRequest::Ink { strokes, language: me.language.clone(), before, width: me.area_width, height: me.area_height, max_results: me.max_results };
}

/// Diz em que língua está um texto (mais de 100).
pub struct LanguageIdentifier {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// A menor confiança para dizer a língua (abaixo dela, `und`).
    pub min_confidence: f64,
    base: MlBase,
}

impl Default for LanguageIdentifier {
    fn default() -> Self {
        Self { provider: None, min_confidence: 0.5, base: MlBase::default() }
    }
}

ml_component! {
    LanguageIdentifier, Extra::Plain, default on_identified;
    props {
        provider: Option<ComponentId> => "Behavior",
        min_confidence: f64 [min(0.0), max(1.0)] => "Behavior";
        events: on_identified: LanguageResult, on_error: MlFailure
    }
    /// Descobre a língua de `text`.
    fn identify(me, text: String) => MlRequest::IdentifyLanguage { text, min_confidence: me.min_confidence };
}

/// Traduz textos no aparelho, sem internet depois de baixar as línguas (mais de 50, uns 30 MB cada).
pub struct Translator {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// A língua do texto (`pt`); vazio, descoberta pelo texto.
    pub source_language: String,
    /// A língua da tradução.
    pub target_language: String,
    base: MlBase,
}

impl Default for Translator {
    fn default() -> Self {
        Self { provider: None, source_language: String::new(), target_language: "en".into(), base: MlBase::default() }
    }
}

ml_component! {
    Translator, Extra::Models(MlTask::Translate), default on_translated;
    props {
        provider: Option<ComponentId> => "Behavior",
        source_language: String => "Behavior",
        target_language: String => "Behavior";
        events: on_translated: TranslationResult, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Traduz `text`.
    fn translate(me, text: String) => MlRequest::Translate { text, source: me.source_language.clone(), target: me.target_language.clone() };
}

/// Sugere até três respostas curtas para uma conversa (só em inglês).
pub struct SmartReply {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    base: MlBase,
}

impl Default for SmartReply {
    fn default() -> Self {
        Self { provider: None, base: MlBase::default() }
    }
}

ml_component! {
    SmartReply, Extra::Plain, default on_suggested;
    props {
        provider: Option<ComponentId> => "Behavior";
        events: on_suggested: ReplyResult, on_error: MlFailure
    }
    /// Sugere respostas para as últimas mensagens, da mais antiga para a mais nova.
    fn suggest(me, messages: Vec<ReplyMessage>) => { let _ = me; MlRequest::Replies { messages } };
}

/// Acha num texto os endereços, datas, telefones, valores, e-mails, links, códigos de rastreio, voos...
/// O modelo da língua é baixado no primeiro uso.
pub struct EntityExtractor {
    /// Quem faz (vazio: o ML Kit do Google, no Android e no iPhone).
    pub provider: Option<ComponentId>,
    /// A língua do texto.
    pub language: String,
    /// O que procurar (nada: tudo).
    pub kinds: EntityKinds,
    base: MlBase,
}

impl Default for EntityExtractor {
    fn default() -> Self {
        Self { provider: None, language: "pt".into(), kinds: EntityKinds::default(), base: MlBase::default() }
    }
}

ml_component! {
    EntityExtractor, Extra::Models(MlTask::Entities), default on_extracted;
    props {
        provider: Option<ComponentId> => "Behavior",
        language: String => "Behavior",
        kinds: EntityKinds => "Behavior";
        events: on_extracted: EntityResult, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Acha as entidades de `text`.
    fn extract(me, text: String) => MlRequest::Entities { text, language: me.language.clone(), kinds: me.kinds };
}

/// A tela do Google para digitalizar documentos com a câmera: acha as bordas, corta, limpa e devolve as
/// páginas e o PDF. Só no Android com o Google Play Services; não pede permissão de câmera.
pub struct DocumentScanner {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// O que a tela oferece.
    pub mode: DocumentScanMode,
    /// Deixa escolher fotos da galeria.
    pub gallery: bool,
    /// O máximo de páginas (0: sem limite).
    pub max_pages: i64,
    /// Gera também o PDF.
    pub pdf: bool,
    base: MlBase,
}

impl Default for DocumentScanner {
    fn default() -> Self {
        Self { provider: None, mode: DocumentScanMode::Full, gallery: true, max_pages: 0, pdf: true, base: MlBase::default() }
    }
}

ml_component! {
    DocumentScanner, Extra::Plain, default on_scanned;
    props {
        provider: Option<ComponentId> => "Behavior",
        mode: DocumentScanMode => "Behavior",
        gallery: bool => "Behavior",
        max_pages: i64 [min(0.0)] => "Behavior",
        pdf: bool => "Behavior";
        events: on_scanned: DocumentScanResult, on_error: MlFailure
    }
    /// Abre a tela.
    fn scan(me) => MlRequest::ScanDocument { mode: me.mode, gallery: me.gallery, max_pages: me.max_pages, pdf: me.pdf };
}

/// A tela do Google para ler um código de barras: abre a câmera, lê e devolve, sem o app pedir permissão.
/// Só no Android com o Google Play Services; para ler numa tela do app, use o `BarcodeScanner`.
pub struct CodeScanner {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// Os formatos procurados (nenhum: todos).
    pub formats: BarcodeFormats,
    /// Aproxima sozinha o código pequeno ou longe.
    pub auto_zoom: bool,
    /// Deixa digitar o código.
    pub manual_input: bool,
    base: MlBase,
}

impl Default for CodeScanner {
    fn default() -> Self {
        Self { provider: None, formats: BarcodeFormats::default(), auto_zoom: true, manual_input: false, base: MlBase::default() }
    }
}

ml_component! {
    CodeScanner, Extra::Plain, default on_scanned;
    props {
        provider: Option<ComponentId> => "Behavior",
        formats: BarcodeFormats => "Behavior",
        auto_zoom: bool => "Behavior",
        manual_input: bool => "Behavior";
        events: on_scanned: BarcodeResult, on_error: MlFailure
    }
    /// Abre a tela (sem código no resultado: o usuário desistiu).
    fn scan(me) => MlRequest::ScanCode { formats: me.formats, auto_zoom: me.auto_zoom, manual_input: me.manual_input };
}

/// Um modelo de linguagem no aparelho: `generate(prompt)` responde pedaço a pedaço no `on_partial` e
/// inteiro no `on_answer`. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm (o
/// `check_model` diz).
pub struct LanguageModel {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// Como o modelo deve se comportar (o prompt de sistema).
    pub instructions: String,
    /// O nome da conversa: com ele, o modelo lembra o que já foi dito; vazio, cada pedido é um.
    pub session: String,
    /// De 0 (previsível) a 1 (variado); -1, o padrão do modelo.
    pub temperature: f64,
    /// De quantas palavras a próxima é escolhida (0: o padrão).
    pub top_k: i64,
    /// O tamanho máximo da resposta (0: o padrão).
    pub max_tokens: i64,
    /// Quantas respostas.
    pub candidates: i64,
    /// O modelo maior ou o mais rápido.
    pub preference: ModelPreference,
    base: MlBase,
}

impl Default for LanguageModel {
    fn default() -> Self {
        Self { provider: None, instructions: String::new(), session: String::new(), temperature: -1.0, top_k: 0, max_tokens: 0, candidates: 1, preference: ModelPreference::Full, base: MlBase::default() }
    }
}

ml_component! {
    LanguageModel, Extra::Models(MlTask::Generate), default on_answer;
    props {
        provider: Option<ComponentId> => "Behavior",
        instructions: String => "Behavior",
        session: String => "Behavior",
        temperature: f64 [min(-1.0), max(1.0)] => "Behavior",
        top_k: i64 [min(0.0)] => "Behavior",
        max_tokens: i64 [min(0.0)] => "Behavior",
        candidates: i64 [min(1.0), max(8.0)] => "Behavior",
        preference: ModelPreference => "Behavior";
        events: on_answer: GeneratedResult, on_partial: PartialText, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Responde a `prompt`.
    fn generate(me, prompt: String) => me.request(prompt, Vec::new());
    /// Responde a `prompt` sobre `image`.
    fn generate_with_image(me, prompt: String, image: Image) => me.request(prompt, vec![image]);
}

impl LanguageModel {
    fn request(&self, prompt: String, images: Vec<Image>) -> MlRequest {
        MlRequest::Generate {
            prompt,
            images,
            instructions: self.instructions.clone(),
            session: self.session.clone(),
            temperature: self.temperature,
            top_k: self.top_k,
            max_tokens: self.max_tokens,
            candidates: self.candidates,
            preference: self.preference,
        }
    }
}

/// Um agente no aparelho: além de responder, ele chama funções do app. Declare em `functions` o que ele
/// pode fazer; cada chamada chega no `on_call`, e o app responde com `answer(call, resultado)`. O
/// ML Kit usa o Gemini Nano, só nos celulares Android que o têm.
pub struct LanguageAgent {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// O que o agente é e como deve agir.
    pub instructions: String,
    /// As funções do app que ele pode chamar.
    pub functions: String,
    /// O nome da conversa (vazio: cada pedido é um).
    pub session: String,
    /// Quantas idas e vindas com as funções, no máximo.
    pub max_turns: i64,
    base: MlBase,
}

impl Default for LanguageAgent {
    fn default() -> Self {
        Self { provider: None, instructions: String::new(), functions: String::new(), session: String::new(), max_turns: 10, base: MlBase::default() }
    }
}

ml_component! {
    LanguageAgent, Extra::Agent, default on_answer;
    props {
        provider: Option<ComponentId> => "Behavior",
        instructions: String => "Behavior",
        functions: String as RecordList(<AgentFunction as Record>::INFO) => "Behavior",
        session: String => "Behavior",
        max_turns: i64 [min(1.0), max(100.0)] => "Behavior";
        events: on_answer: GeneratedResult, on_partial: PartialText, on_call: AgentCall, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Pede `prompt` ao agente.
    fn ask(me, prompt: String) => MlRequest::Agent { prompt, images: Vec::new(), instructions: me.instructions.clone(), session: me.session.clone(), functions: records(&me.functions).unwrap_or_default(), max_turns: me.max_turns };
}

/// Decide sobre um texto ou uma imagem: responde às `questions` (sim ou não, uma opção, uma nota) com a
/// confiança de cada resposta. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.
pub struct DecisionModel {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// As perguntas.
    pub questions: String,
    base: MlBase,
}

impl Default for DecisionModel {
    fn default() -> Self {
        Self { provider: None, questions: String::new(), base: MlBase::default() }
    }
}

ml_component! {
    DecisionModel, Extra::Models(MlTask::Decide), default on_decided;
    props {
        provider: Option<ComponentId> => "Behavior",
        questions: String as RecordList(<DecisionQuestion as Record>::INFO) => "Behavior";
        events: on_decided: DecisionResult, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Responde às perguntas sobre `text`.
    fn decide(me, text: String) => MlRequest::Decide { text, images: Vec::new(), questions: records(&me.questions).unwrap_or_default() };
    /// Responde às perguntas sobre `image` (e `text`, se não for vazio).
    fn decide_image(me, image: Image, text: String) => MlRequest::Decide { text, images: vec![image], questions: records(&me.questions).unwrap_or_default() };
}

/// Descreve uma imagem numa frase (em inglês), para a acessibilidade. O ML Kit usa o Gemini Nano, só nos
/// celulares Android que o têm.
pub struct ImageDescriber {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    base: MlBase,
}

impl Default for ImageDescriber {
    fn default() -> Self {
        Self { provider: None, base: MlBase::default() }
    }
}

ml_component! {
    ImageDescriber, Extra::Models(MlTask::Describe), default on_text;
    props {
        provider: Option<ComponentId> => "Behavior";
        events: on_text: TextResult, on_partial: PartialText, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Descreve `image`.
    fn describe(me, image: Image) => { let _ = me; MlRequest::Describe { image } };
}

/// Resume um artigo ou uma conversa em um a três tópicos (inglês, japonês e coreano). O ML Kit usa o
/// Gemini Nano, só nos celulares Android que o têm.
pub struct TextSummarizer {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// O que se resume.
    pub input: SummaryInput,
    /// Quantos tópicos.
    pub length: SummaryLength,
    /// A língua do texto.
    pub language: String,
    base: MlBase,
}

impl Default for TextSummarizer {
    fn default() -> Self {
        Self { provider: None, input: SummaryInput::Article, length: SummaryLength::OneBullet, language: "en".into(), base: MlBase::default() }
    }
}

ml_component! {
    TextSummarizer, Extra::Models(MlTask::Summarize), default on_text;
    props {
        provider: Option<ComponentId> => "Behavior",
        input: SummaryInput => "Behavior",
        length: SummaryLength => "Behavior",
        language: String => "Behavior";
        events: on_text: TextResult, on_partial: PartialText, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Resume `text`.
    fn summarize(me, text: String) => MlRequest::Summarize { text, input: me.input, length: me.length, language: me.language.clone() };
}

/// Corrige a gramática e a ortografia de um texto curto digitado ou ditado (inglês, japonês, alemão,
/// francês, italiano, espanhol e coreano). O ML Kit usa o Gemini Nano, só nos celulares Android que o
/// têm.
pub struct TextProofreader {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// De onde veio o texto.
    pub input: ProofreadInput,
    /// A língua do texto.
    pub language: String,
    base: MlBase,
}

impl Default for TextProofreader {
    fn default() -> Self {
        Self { provider: None, input: ProofreadInput::Keyboard, language: "en".into(), base: MlBase::default() }
    }
}

ml_component! {
    TextProofreader, Extra::Models(MlTask::Proofread), default on_text;
    props {
        provider: Option<ComponentId> => "Behavior",
        input: ProofreadInput => "Behavior",
        language: String => "Behavior";
        events: on_text: TextResult, on_partial: PartialText, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Corrige `text`.
    fn proofread(me, text: String) => MlRequest::Proofread { text, input: me.input, language: me.language.clone() };
}

/// Reescreve um texto curto noutro estilo (mais formal, mais curto, com emoji...). O ML Kit usa o Gemini
/// Nano, só nos celulares Android que o têm.
pub struct TextRewriter {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// O estilo.
    pub style: RewriteStyle,
    /// A língua do texto.
    pub language: String,
    base: MlBase,
}

impl Default for TextRewriter {
    fn default() -> Self {
        Self { provider: None, style: RewriteStyle::Rephrase, language: "en".into(), base: MlBase::default() }
    }
}

ml_component! {
    TextRewriter, Extra::Models(MlTask::Rewrite), default on_text;
    props {
        provider: Option<ComponentId> => "Behavior",
        style: RewriteStyle => "Behavior",
        language: String => "Behavior";
        events: on_text: TextResult, on_partial: PartialText, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Reescreve `text`.
    fn rewrite(me, text: String) => MlRequest::Rewrite { text, style: me.style, language: me.language.clone() };
}

/// Transforma fala em texto no aparelho, do microfone (até o `stop`) ou de um arquivo: o texto vai
/// chegando no `on_partial` e vem inteiro no `on_speech`. O ML Kit só tem no Android 12 ou mais novo.
pub struct SpeechRecognizer {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// A língua da fala (vazio: a do aparelho).
    pub language: String,
    /// O do sistema ou o modelo generativo.
    pub mode: SpeechMode,
    /// Quando cada palavra foi dita.
    pub word_times: bool,
    base: MlBase,
}

impl Default for SpeechRecognizer {
    fn default() -> Self {
        Self { provider: None, language: String::new(), mode: SpeechMode::Basic, word_times: false, base: MlBase::default() }
    }
}

ml_component! {
    SpeechRecognizer, Extra::Speech(MlTask::Transcribe), default on_speech;
    props {
        provider: Option<ComponentId> => "Behavior",
        language: String => "Behavior",
        mode: SpeechMode => "Behavior",
        word_times: bool => "Behavior";
        events: on_speech: SpeechResult, on_partial: PartialText, on_level: f64, on_model: ModelResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Ouve o microfone até o `stop`.
    fn listen(me) => me.request(MlAudio::Microphone);
    /// Transcreve o arquivo de som `path`.
    fn transcribe(me, path: String) => me.request(MlAudio::File(path));
}

impl SpeechRecognizer {
    fn request(&self, audio: MlAudio) -> MlRequest {
        MlRequest::Transcribe { audio, language: self.language.clone(), mode: self.mode, word_times: self.word_times }
    }
}

/// Traduz a fala no aparelho enquanto ela acontece e, com `speak`, fala a tradução. O ML Kit só tem em
/// alguns celulares Android (o `check_model` diz).
pub struct SpeechTranslator {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// A língua da fala.
    pub source_language: String,
    /// A língua da tradução.
    pub target_language: String,
    /// Fala a tradução.
    pub speak: bool,
    base: MlBase,
}

impl Default for SpeechTranslator {
    fn default() -> Self {
        Self { provider: None, source_language: "pt-BR".into(), target_language: "en-US".into(), speak: false, base: MlBase::default() }
    }
}

ml_component! {
    SpeechTranslator, Extra::Speech(MlTask::TranslateSpeech), default on_speech;
    props {
        provider: Option<ComponentId> => "Behavior",
        source_language: String => "Behavior",
        target_language: String => "Behavior",
        speak: bool => "Behavior";
        events: on_speech: SpeechResult, on_partial: PartialText, on_level: f64, on_model: ModelResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Traduz o que o microfone ouve até o `stop`.
    fn listen(me) => MlRequest::TranslateSpeech { audio: MlAudio::Microphone, source: me.source_language.clone(), target: me.target_language.clone(), speak: me.speak };
}

/// Fala um texto em voz alta; o `on_spoken` avisa que acabou. O ML Kit só tem no Android (as vozes são as
/// do sistema).
pub struct SpeechSynthesizer {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// A língua (vazio: a do aparelho).
    pub language: String,
    /// O nome de uma voz do `voices` (vazio: a padrão da língua).
    pub voice: String,
    base: MlBase,
}

impl Default for SpeechSynthesizer {
    fn default() -> Self {
        Self { provider: None, language: String::new(), voice: String::new(), base: MlBase::default() }
    }
}

ml_component! {
    SpeechSynthesizer, Extra::Speech(MlTask::Speak), default on_spoken;
    props {
        provider: Option<ComponentId> => "Behavior",
        language: String => "Behavior",
        voice: String => "Behavior";
        events: on_spoken: i64, on_voices: VoicesResult, on_model: ModelResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// Fala `text`.
    fn speak(me, text: String) => MlRequest::Speak { text, language: me.language.clone(), voice: me.voice.clone() };
    /// As vozes da língua, no `on_voices`.
    fn voices(me) => MlRequest::Voices { language: me.language.clone() };
}

/// Transforma um texto (ou uma imagem) num vetor de números: textos de sentido parecido ficam próximos,
/// para buscar pelo sentido e agrupar. O ML Kit só tem em alguns celulares Android.
pub struct TextEmbedder {
    /// Quem faz (vazio: o ML Kit do Google, que só tem este item no Android).
    pub provider: Option<ComponentId>,
    /// Para que o vetor serve.
    pub task: EmbeddingTask,
    /// O tamanho do vetor (0: o do modelo).
    pub dimensions: i64,
    base: MlBase,
}

impl Default for TextEmbedder {
    fn default() -> Self {
        Self { provider: None, task: EmbeddingTask::SemanticSimilarity, dimensions: 0, base: MlBase::default() }
    }
}

ml_component! {
    TextEmbedder, Extra::Models(MlTask::Embed), default on_embedded;
    props {
        provider: Option<ComponentId> => "Behavior",
        task: EmbeddingTask => "Behavior",
        dimensions: i64 [min(0.0)] => "Behavior";
        events: on_embedded: EmbeddingResult, on_model: ModelResult, on_models: ModelsResult, on_progress: MlProgress, on_error: MlFailure
    }
    /// O vetor de `text`.
    fn embed(me, text: String) => MlRequest::Embed { text, image: None, task: me.task, title: String::new(), dimensions: me.dimensions };
    /// O vetor de `image`.
    fn embed_image(me, image: Image) => MlRequest::Embed { text: String::new(), image: Some(image), task: me.task, title: String::new(), dimensions: me.dimensions };
}

macro_rules! cutouts {
    ($($name:ident),*) => {
        $(impl $name {
            /// O recorte do último pedido: a imagem com o resto transparente. Pelo nome
            /// (`cutout`), o PNG em base64.
            pub fn cutout(ui: &Ui, id: ComponentId) -> Option<Image> {
                ui.get::<$name>(id)?.base.cutout.as_ref().map(|(_, image)| image.clone())
            }

            /// A máscara do último pedido (a confiança de cada pixel).
            pub fn mask(ui: &Ui, id: ComponentId) -> Option<MlMask> {
                ui.get::<$name>(id)?.base.cutout.as_ref().map(|(mask, _)| mask.clone())
            }
        })*
    };
}
cutouts!(SelfieSegmenter, SubjectSegmenter);

macro_rules! with_models {
    ($($name:ident: $task:ident),* $(,)?) => {
        $(impl $name {
            /// A situação do modelo (`name`: a língua, na tradução, na escrita e nas entidades), no
            /// `on_model`.
            pub fn check_model(ui: &mut Ui, id: ComponentId, name: &str) -> i64 {
                start::<$name>(ui, id, MlRequest::Model { task: MlTask::$task, name: name.to_string(), action: ModelAction::Status })
            }

            /// Baixa o modelo, com o `on_progress` e, no fim, o `on_model`.
            pub fn download_model(ui: &mut Ui, id: ComponentId, name: &str) -> i64 {
                start::<$name>(ui, id, MlRequest::Model { task: MlTask::$task, name: name.to_string(), action: ModelAction::Download })
            }
        })*
    };
}
with_models! {
    InkRecognizer: Ink, Translator: Translate, EntityExtractor: Entities, LanguageModel: Generate, LanguageAgent: Agent,
    DecisionModel: Decide, ImageDescriber: Describe, TextSummarizer: Summarize, TextProofreader: Proofread, TextRewriter: Rewrite,
    TextEmbedder: Embed, SpeechRecognizer: Transcribe, SpeechTranslator: TranslateSpeech, SpeechSynthesizer: Speak,
}

macro_rules! language_models {
    ($($name:ident: $task:ident),*) => {
        $(impl $name {
            /// Apaga do aparelho o modelo da língua `name`.
            pub fn delete_model(ui: &mut Ui, id: ComponentId, name: &str) -> i64 {
                start::<$name>(ui, id, MlRequest::Model { task: MlTask::$task, name: name.to_string(), action: ModelAction::Delete })
            }

            /// As línguas já baixadas, no `on_models`.
            pub fn models(ui: &mut Ui, id: ComponentId) -> i64 {
                start::<$name>(ui, id, MlRequest::Models { task: MlTask::$task })
            }
        })*
    };
}
language_models!(InkRecognizer: Ink, Translator: Translate, EntityExtractor: Entities);

macro_rules! stoppable {
    ($($name:ident),*) => {
        $(impl $name {
            /// Para de ouvir (ou de falar): o que já foi reconhecido chega no evento do resultado.
            pub fn stop(ui: &mut Ui, id: ComponentId) {
                if let Some(c) = ui.get::<$name>(id) {
                    c.base.finish_all();
                }
            }
        })*
    };
}
stoppable!(SpeechRecognizer, SpeechTranslator, SpeechSynthesizer);

impl LanguageAgent {
    /// Responde à chamada `call` do `on_call` com o resultado (JSON, ou um texto).
    pub fn answer(ui: &mut Ui, id: ComponentId, call: i64, result: &str) -> Result<(), String> {
        let agent = ui.get::<LanguageAgent>(id).ok_or_else(|| t("o componente não existe"))?;
        if agent.base.answer(call, result) { Ok(()) } else { Err(tf("a chamada {0} não está esperando resposta", &[&call])) }
    }
}

pub(super) fn register(ui: &mut Ui) {
    ui.register_class::<BarcodeScanner>("Machine Learning");
    ui.register_class::<FaceDetector>("Machine Learning");
    ui.register_class::<FaceMeshDetector>("Machine Learning");
    ui.register_class::<ImageLabeler>("Machine Learning");
    ui.register_class::<ObjectDetector>("Machine Learning");
    ui.register_class::<PoseDetector>("Machine Learning");
    ui.register_class::<SelfieSegmenter>("Machine Learning");
    ui.register_class::<SubjectSegmenter>("Machine Learning");
    ui.register_class::<InkRecognizer>("Machine Learning");
    ui.register_class::<LanguageIdentifier>("Machine Learning");
    ui.register_class::<Translator>("Machine Learning");
    ui.register_class::<SmartReply>("Machine Learning");
    ui.register_class::<EntityExtractor>("Machine Learning");
    ui.register_class::<DocumentScanner>("Machine Learning");
    ui.register_class::<CodeScanner>("Machine Learning");
    ui.register_class::<LanguageModel>("Machine Learning");
    ui.register_class::<LanguageAgent>("Machine Learning");
    ui.register_class::<DecisionModel>("Machine Learning");
    ui.register_class::<ImageDescriber>("Machine Learning");
    ui.register_class::<TextSummarizer>("Machine Learning");
    ui.register_class::<TextProofreader>("Machine Learning");
    ui.register_class::<TextRewriter>("Machine Learning");
    ui.register_class::<SpeechRecognizer>("Machine Learning");
    ui.register_class::<SpeechTranslator>("Machine Learning");
    ui.register_class::<SpeechSynthesizer>("Machine Learning");
    ui.register_class::<TextEmbedder>("Machine Learning");
}
