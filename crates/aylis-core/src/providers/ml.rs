//! O aprendizado de máquina no aparelho: o que os componentes `BarcodeScanner`, `FaceDetector`,
//! `Translator`, `LanguageModel`... pedem ([`MlRequest`]) e o que recebem ([`MlAnswer`]).
//!
//! Um contrato só, o [`MlProvider`], para todos os itens: o provedor do app faz os que quiser (um
//! modelo próprio só para o `ObjectDetector`, um servidor só para o `Translator`) e recusa os
//! outros com [`MlRequest::unsupported`]. Sem provedor ligado, vale o ML Kit do Google no Android e
//! no iPhone. Aqui não há nada do ML Kit: só os tipos.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::event::EventArgs;
use crate::event_value::{EventArg, EventValue};
use crate::image::Image;
use crate::prop::{PropEnum, PropKind, PropType, PropValue, RecordInfo};

// ---------------------------------------------------------------------------
// Os registros e as escolhas

/// Um campo de um [`Record`]: como ele vai no JSON do evento e volta.
pub trait RecordField: Sized {
    const KIND: PropKind;
    fn to_json(&self) -> Value;
    fn from_json(value: &Value) -> Self;
}

/// Um registro do acesso tipado com o JSON dele: o que os eventos destes componentes levam.
pub trait Record: Default + Clone + 'static {
    const INFO: &'static RecordInfo;
    fn to_map(&self) -> Map<String, Value>;
    fn from_value(value: &Value) -> Self;
    /// O JSON (os mesmos nomes do registro).
    fn to_json_text(&self) -> String {
        Value::Object(self.to_map()).to_string()
    }
}

macro_rules! plain_field {
    ($($ty:ty, $kind:ident, |$v:ident| $read:expr);* $(;)?) => {
        $(impl RecordField for $ty {
            const KIND: PropKind = PropKind::$kind;
            fn to_json(&self) -> Value {
                Value::from(self.clone())
            }
            fn from_json($v: &Value) -> Self {
                $read
            }
        })*
    };
}

plain_field! {
    String, String, |v| v.as_str().unwrap_or_default().to_string();
    f64, Float, |v| v.as_f64().unwrap_or_default();
    i64, Int, |v| v.as_i64().or_else(|| v.as_f64().map(|n| n as i64)).unwrap_or_default();
    bool, Bool, |v| v.as_bool().unwrap_or_default();
    Vec<String>, List, |v| list(v, |i| i.as_str().unwrap_or_default().to_string());
    Vec<f64>, NumberList, |v| list(v, |i| i.as_f64().unwrap_or_default());
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> T) -> Vec<T> {
    value.as_array().map(|a| a.iter().map(read).collect()).unwrap_or_default()
}

impl<R: Record> RecordField for Vec<R> {
    const KIND: PropKind = PropKind::RecordList(R::INFO);
    fn to_json(&self) -> Value {
        self.iter().map(|r| Value::Object(r.to_map())).collect()
    }
    fn from_json(value: &Value) -> Self {
        list(value, R::from_value)
    }
}

/// Um registro: a `struct`, o [`RecordInfo`], o JSON e o argumento do evento.
macro_rules! record {
    ($($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? })*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Debug, Default, PartialEq)]
            pub struct $name {
                $($(#[$fmeta])* pub $field: $ty,)*
            }

            impl Record for $name {
                const INFO: &'static RecordInfo = &RecordInfo { name: stringify!($name), fields: &[$((stringify!($field), <$ty as RecordField>::KIND)),*] };
                fn to_map(&self) -> Map<String, Value> {
                    let mut map = Map::new();
                    $(map.insert(stringify!($field).to_string(), RecordField::to_json(&self.$field));)*
                    map
                }
                fn from_value(value: &Value) -> Self {
                    Self { $($field: <$ty as RecordField>::from_json(&value[stringify!($field)])),* }
                }
            }

            impl EventValue for $name {
                const ARG: EventArg = EventArg::Value(PropKind::Record(<$name as Record>::INFO));
                fn from_args(args: &EventArgs) -> Option<Self> {
                    let text = match args {
                        EventArgs::Text(t) | EventArgs::Value(PropValue::String(t)) => t,
                        _ => return None,
                    };
                    serde_json::from_str::<Value>(text).ok().map(|v| Self::from_value(&v))
                }
            }
        )*
    };
}

/// Um conjunto de escolhas fixas: o `enum`, os nomes e o campo de registro.
macro_rules! choices {
    ($($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),* $(,)? })*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
            pub enum $name {
                $($(#[$vmeta])* $variant,)*
            }

            impl PropEnum for $name {
                const NAMES: &'static [&'static str] = &[$($text),*];
                fn from_index(index: usize) -> Option<Self> {
                    [$(Self::$variant),*].get(index).copied()
                }
                fn index(self) -> usize {
                    self as usize
                }
            }

            impl RecordField for $name {
                const KIND: PropKind = PropKind::Enum(<$name as PropEnum>::NAMES);
                fn to_json(&self) -> Value {
                    Value::from(PropEnum::name(*self))
                }
                fn from_json(value: &Value) -> Self {
                    value.as_str().and_then(Self::from_name).unwrap_or_default()
                }
            }
        )*
    };
}

/// Zero ou mais valores de `E` (os formatos que o `BarcodeScanner` procura): a propriedade de
/// conjunto de um enum de até 32 nomes.
pub struct EnumSet<E>(u32, std::marker::PhantomData<E>);

impl<E> Clone for EnumSet<E> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E> Copy for EnumSet<E> {}
impl<E> PartialEq for EnumSet<E> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<E> Default for EnumSet<E> {
    fn default() -> Self {
        Self(0, std::marker::PhantomData)
    }
}

impl<E: PropEnum> std::fmt::Debug for EnumSet<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.names()).finish()
    }
}

impl<E: PropEnum> EnumSet<E> {
    pub fn contains(self, item: E) -> bool {
        self.0 & (1 << item.index()) != 0
    }
    #[must_use]
    pub fn with(mut self, item: E) -> Self {
        self.0 |= 1 << item.index();
        self
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = E> {
        (0..E::NAMES.len()).filter(move |i| self.0 & (1 << i) != 0).filter_map(E::from_index)
    }
    pub fn names(self) -> Vec<String> {
        self.iter().map(|e| e.name().to_string()).collect()
    }
}

impl<E: PropEnum> FromIterator<E> for EnumSet<E> {
    fn from_iter<T: IntoIterator<Item = E>>(items: T) -> Self {
        items.into_iter().fold(Self::default(), Self::with)
    }
}

impl<E: PropEnum> From<E> for EnumSet<E> {
    fn from(item: E) -> Self {
        Self::default().with(item)
    }
}

impl<E: PropEnum> From<EnumSet<E>> for PropValue {
    fn from(set: EnumSet<E>) -> Self {
        PropValue::Set(set.names())
    }
}

impl<E: PropEnum> PropType for EnumSet<E> {
    const KIND: PropKind = PropKind::Set(E::NAMES);
    fn to_value(&self) -> PropValue {
        (*self).into()
    }
    fn from_value(value: PropValue) -> crate::Result<Self> {
        let names: Vec<String> = match value {
            PropValue::Null => Vec::new(),
            PropValue::Set(names) | PropValue::List(names) => names,
            PropValue::String(s) | PropValue::Enum(s) => s.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
            other => return Err(crate::Error::TypeMismatch { property: String::new(), expected: "set", got: other.kind_name() }),
        };
        names
            .iter()
            .map(|n| E::from_name(n).ok_or_else(|| crate::Error::InvalidValue { property: String::new(), message: format!("'{n}'; use: {}", E::NAMES.join(", ")) }))
            .collect()
    }
}

choices! {
    /// O formato de um código de barras.
    BarcodeFormat {
        /// Desconhecido.
        #[default]
        Unknown = "unknown",
        Code128 = "code128",
        Code39 = "code39",
        Code93 = "code93",
        Codabar = "codabar",
        DataMatrix = "data_matrix",
        Ean13 = "ean13",
        Ean8 = "ean8",
        Itf = "itf",
        Qr = "qr",
        UpcA = "upc_a",
        UpcE = "upc_e",
        Pdf417 = "pdf417",
        Aztec = "aztec",
    }
    /// O que o texto de um código de barras diz ser.
    BarcodeContent {
        #[default]
        Text = "text",
        Url = "url",
        Email = "email",
        Phone = "phone",
        Sms = "sms",
        Wifi = "wifi",
        Contact = "contact",
        Geo = "geo",
        CalendarEvent = "calendar_event",
        DriverLicense = "driver_license",
        Product = "product",
        Isbn = "isbn",
    }
    /// Uma parte do rosto (`FaceDetector.landmarks`).
    FacePart {
        #[default]
        Unknown = "unknown",
        MouthBottom = "mouth_bottom",
        MouthLeft = "mouth_left",
        MouthRight = "mouth_right",
        LeftCheek = "left_cheek",
        RightCheek = "right_cheek",
        LeftEar = "left_ear",
        RightEar = "right_ear",
        LeftEye = "left_eye",
        RightEye = "right_eye",
        NoseBase = "nose_base",
    }
    /// Um contorno do rosto (`FaceDetector.contours`).
    FaceOutline {
        #[default]
        Face = "face",
        LeftEyebrowTop = "left_eyebrow_top",
        LeftEyebrowBottom = "left_eyebrow_bottom",
        RightEyebrowTop = "right_eyebrow_top",
        RightEyebrowBottom = "right_eyebrow_bottom",
        LeftEye = "left_eye",
        RightEye = "right_eye",
        UpperLipTop = "upper_lip_top",
        UpperLipBottom = "upper_lip_bottom",
        LowerLipTop = "lower_lip_top",
        LowerLipBottom = "lower_lip_bottom",
        NoseBridge = "nose_bridge",
        NoseBottom = "nose_bottom",
        LeftCheek = "left_cheek",
        RightCheek = "right_cheek",
    }
    /// Um ponto do corpo (`PoseDetector`), na ordem do ML Kit.
    BodyPart {
        #[default]
        Nose = "nose",
        LeftEyeInner = "left_eye_inner",
        LeftEye = "left_eye",
        LeftEyeOuter = "left_eye_outer",
        RightEyeInner = "right_eye_inner",
        RightEye = "right_eye",
        RightEyeOuter = "right_eye_outer",
        LeftEar = "left_ear",
        RightEar = "right_ear",
        MouthLeft = "mouth_left",
        MouthRight = "mouth_right",
        LeftShoulder = "left_shoulder",
        RightShoulder = "right_shoulder",
        LeftElbow = "left_elbow",
        RightElbow = "right_elbow",
        LeftWrist = "left_wrist",
        RightWrist = "right_wrist",
        LeftPinky = "left_pinky",
        RightPinky = "right_pinky",
        LeftIndex = "left_index",
        RightIndex = "right_index",
        LeftThumb = "left_thumb",
        RightThumb = "right_thumb",
        LeftHip = "left_hip",
        RightHip = "right_hip",
        LeftKnee = "left_knee",
        RightKnee = "right_knee",
        LeftAnkle = "left_ankle",
        RightAnkle = "right_ankle",
        LeftHeel = "left_heel",
        RightHeel = "right_heel",
        LeftFootIndex = "left_foot_index",
        RightFootIndex = "right_foot_index",
    }
    /// Rápido ou preciso.
    DetectionMode {
        #[default]
        Fast = "fast",
        Accurate = "accurate",
    }
    /// O que o `EntityExtractor` acha num texto.
    EntityKind {
        #[default]
        Address = "address",
        DateTime = "date_time",
        Email = "email",
        FlightNumber = "flight_number",
        Iban = "iban",
        Isbn = "isbn",
        Money = "money",
        PaymentCard = "payment_card",
        Phone = "phone",
        TrackingNumber = "tracking_number",
        Url = "url",
    }
    /// O que a tela do `DocumentScanner` oferece.
    DocumentScanMode {
        /// Cortar, girar e reordenar as páginas.
        Base = "base",
        /// Também os filtros de imagem.
        Filter = "filter",
        /// Também a limpeza de manchas e dedos.
        #[default]
        Full = "full",
    }
    /// A situação de um modelo no aparelho (`on_model`).
    ModelState {
        /// O aparelho não tem como rodar.
        #[default]
        Unavailable = "unavailable",
        /// Falta baixar.
        Downloadable = "downloadable",
        Downloading = "downloading",
        /// Pronto para usar.
        Available = "available",
    }
    /// O que fazer com um modelo.
    ModelAction {
        #[default]
        Status = "status",
        Download = "download",
        Delete = "delete",
    }
    /// Por que a resposta do `LanguageModel` acabou.
    FinishReason {
        #[default]
        Stop = "stop",
        MaxTokens = "max_tokens",
        Other = "other",
    }
    /// O tipo da pergunta do `DecisionModel`.
    QuestionKind {
        /// Sim ou não.
        #[default]
        Boolean = "boolean",
        /// Uma das `options`.
        Choice = "choice",
        /// Uma nota na escala das `options` (da menor para a maior).
        Score = "score",
    }
    /// O que o `TextSummarizer` recebe.
    SummaryInput {
        #[default]
        Article = "article",
        Conversation = "conversation",
    }
    /// Quantos tópicos o `TextSummarizer` devolve.
    SummaryLength {
        #[default]
        OneBullet = "one_bullet",
        TwoBullets = "two_bullets",
        ThreeBullets = "three_bullets",
    }
    /// De onde veio o texto que o `TextProofreader` corrige.
    ProofreadInput {
        #[default]
        Keyboard = "keyboard",
        Voice = "voice",
    }
    /// Como o `TextRewriter` reescreve.
    RewriteStyle {
        #[default]
        Rephrase = "rephrase",
        Elaborate = "elaborate",
        Emojify = "emojify",
        Shorten = "shorten",
        Friendly = "friendly",
        Professional = "professional",
    }
    /// Para que serve o vetor do `TextEmbedder`.
    EmbeddingTask {
        #[default]
        SemanticSimilarity = "semantic_similarity",
        RetrievalQuery = "retrieval_query",
        RetrievalDocument = "retrieval_document",
        Classification = "classification",
        Clustering = "clustering",
        QuestionAnswering = "question_answering",
        FactVerification = "fact_verification",
        CodeRetrieval = "code_retrieval",
    }
    /// O modelo que o `LanguageModel` prefere.
    ModelPreference {
        #[default]
        Full = "full",
        Fast = "fast",
    }
    /// A qualidade do `SpeechRecognizer`.
    SpeechMode {
        /// O do sistema (na maioria dos aparelhos).
        #[default]
        Basic = "basic",
        /// O modelo generativo (só nos aparelhos que o têm).
        Advanced = "advanced",
    }
}

/// Os formatos que o `BarcodeScanner` procura (nenhum: todos).
pub type BarcodeFormats = EnumSet<BarcodeFormat>;
/// Os tipos que o `EntityExtractor` procura (nenhum: todos).
pub type EntityKinds = EnumSet<EntityKind>;

record! {
    /// Um ponto da imagem, em pixels.
    MlPoint { x: f64, y: f64 }
    /// Um código de barras achado (o retângulo e os quatro cantos em pixels da imagem).
    ScannedBarcode {
        /// O texto gravado no código.
        text: String,
        /// O texto para mostrar (sem o `WIFI:`, `tel:`...).
        display_text: String,
        format: BarcodeFormat,
        kind: BarcodeContent,
        x: f64, y: f64, width: f64, height: f64,
        corners: Vec<MlPoint>,
    }
    /// Uma parte do rosto.
    FaceLandmark { part: FacePart, x: f64, y: f64 }
    /// Um contorno do rosto.
    FaceContour { outline: FaceOutline, points: Vec<MlPoint> }
    /// Um rosto achado.
    DetectedFace {
        /// O número do mesmo rosto de um quadro para o outro (-1 sem `tracking`).
        tracking_id: i64,
        x: f64, y: f64, width: f64, height: f64,
        /// Para cima e para baixo, em graus.
        pitch: f64,
        /// Para os lados.
        yaw: f64,
        /// Inclinado.
        roll: f64,
        /// A chance de sorriso, de 0 a 1 (-1 sem `classify`).
        smile: f64,
        left_eye_open: f64,
        right_eye_open: f64,
        landmarks: Vec<FaceLandmark>,
        contours: Vec<FaceContour>,
    }
    /// Um ponto da malha do rosto, com a profundidade.
    MeshPoint { x: f64, y: f64, z: f64 }
    /// A malha de um rosto: 468 pontos e os triângulos (três índices de `points` cada).
    MeshFace { x: f64, y: f64, width: f64, height: f64, points: Vec<MeshPoint>, triangles: Vec<f64> }
    /// O que aparece na imagem.
    ImageLabel { text: String, confidence: f64, index: i64 }
    /// Um objeto achado.
    DetectedObject { tracking_id: i64, x: f64, y: f64, width: f64, height: f64, labels: Vec<ImageLabel> }
    /// Um ponto do corpo, com a profundidade e a confiança (0 a 1).
    BodyPoint { part: BodyPart, x: f64, y: f64, z: f64, confidence: f64 }
    /// Um recorte: o retângulo na imagem.
    ImageSubject { x: f64, y: f64, width: f64, height: f64 }
    /// Um ponto do traço (`t`: milissegundos, 0 se não se sabe).
    InkPoint { x: f64, y: f64, t: f64 }
    /// Um traço, do toque até soltar.
    InkStroke { points: Vec<InkPoint> }
    /// Um texto possível para os traços (`score`: menor é melhor; 0 se o modelo não diz).
    InkCandidate { text: String, score: f64 }
    /// Uma língua possível (BCP-47; `und`: não se sabe).
    LanguageCandidate { language: String, confidence: f64 }
    /// Uma mensagem da conversa do `SmartReply`.
    ReplyMessage {
        text: String,
        /// Escrita por quem usa o app.
        mine: bool,
        /// Quem escreveu (se não foi quem usa o app).
        user: String,
        /// Quando, em milissegundos desde 1970.
        time: i64,
    }
    /// Um trecho reconhecido no texto (`start` e `end` contam caracteres).
    TextEntity {
        text: String,
        kind: EntityKind,
        start: i64,
        end: i64,
        /// O valor pronto para usar: a data em ISO, o valor em dinheiro, o IBAN, a companhia e o voo...
        value: String,
    }
    /// Uma palavra falada e quando.
    SpokenWord { text: String, time: f64 }
    /// Uma voz do `SpeechSynthesizer`.
    SpeechVoice { name: String, language: String, gender: String }
    /// Uma função do app que o `LanguageAgent` pode chamar. `parameters`: o JSON Schema (um
    /// objeto com `properties` e `required`).
    AgentFunction { name: String, description: String, parameters: String }
    /// Uma opção do `DecisionModel`.
    DecisionOption { label: String, description: String }
    /// Uma pergunta do `DecisionModel`.
    DecisionQuestion { name: String, question: String, kind: QuestionKind, options: Vec<DecisionOption> }
    /// Uma resposta do `DecisionModel`: `value` é `true`/`false`, a opção ou a nota.
    DecisionAnswer { name: String, value: String, confidence: f64, probabilities: Vec<f64> }
}

// Os resultados dos eventos: o `id` é o número que o método devolveu.
record! {
    /// Os códigos achados (`on_scanned`).
    BarcodeResult { id: i64, barcodes: Vec<ScannedBarcode> }
    FaceResult { id: i64, faces: Vec<DetectedFace> }
    FaceMeshResult { id: i64, faces: Vec<MeshFace> }
    LabelResult { id: i64, labels: Vec<ImageLabel> }
    ObjectResult { id: i64, objects: Vec<DetectedObject> }
    /// Os pontos do corpo (nenhum: ninguém na imagem).
    PoseResult { id: i64, points: Vec<BodyPoint> }
    /// O tamanho do recorte e os assuntos; a imagem fica no componente (`cutout`).
    SegmentResult { id: i64, width: i64, height: i64, subjects: Vec<ImageSubject> }
    /// `text`: o mais provável.
    InkResult { id: i64, text: String, candidates: Vec<InkCandidate> }
    /// `language`: a mais provável (`und`: não se sabe).
    LanguageResult { id: i64, language: String, candidates: Vec<LanguageCandidate> }
    /// `source`: a língua do texto original.
    TranslationResult { id: i64, text: String, source: String }
    ReplyResult { id: i64, suggestions: Vec<String> }
    EntityResult { id: i64, entities: Vec<TextEntity> }
    /// Os arquivos das páginas (JPEG) e o do PDF; nenhum: o usuário desistiu.
    DocumentScanResult { id: i64, pages: Vec<String>, pdf: String }
    /// `text`: a primeira resposta. `tokens`: quantos o pedido e a resposta usaram.
    GeneratedResult { id: i64, text: String, candidates: Vec<String>, reason: FinishReason, tokens: i64 }
    DecisionResult { id: i64, answers: Vec<DecisionAnswer> }
    /// `suggestions`: todas as sugestões, a começar pela de `text`.
    TextResult { id: i64, text: String, suggestions: Vec<String> }
    SpeechResult { id: i64, text: String, words: Vec<SpokenWord> }
    VoicesResult { id: i64, voices: Vec<SpeechVoice> }
    EmbeddingResult { id: i64, values: Vec<f64>, model: String }
    /// A situação de um modelo (`on_model`).
    ModelResult { id: i64, name: String, state: ModelState }
    /// Os modelos baixados (`on_models`).
    ModelsResult { id: i64, names: Vec<String> }
    /// Quanto de um modelo já foi baixado, em bytes (`total` 0: não se sabe).
    MlProgress { id: i64, done: i64, total: i64 }
    /// Um pedaço do texto, antes do fim (`finished`: uma frase da fala que não muda mais).
    PartialText { id: i64, text: String, finished: bool }
    /// O `LanguageAgent` quer que o app faça `name` com `arguments` (JSON) e responda com
    /// `answer(call, resultado)`.
    AgentCall { id: i64, call: i64, name: String, arguments: String }
    /// A falha de um pedido (`on_error`).
    MlFailure { id: i64, message: String }
}

// ---------------------------------------------------------------------------
// O pedido

/// Uma máscara: a confiança de cada pixel (0 a 255), linha a linha, no tamanho da imagem.
#[derive(Clone, Default, PartialEq)]
pub struct MlMask {
    pub width: u32,
    pub height: u32,
    pub data: Arc<Vec<u8>>,
}

impl std::fmt::Debug for MlMask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MlMask({} × {})", self.width, self.height)
    }
}

impl MlMask {
    /// O recorte de `rgba` (o que é do assunto, com o resto transparente).
    pub fn cut(&self, width: u32, height: u32, rgba: &[u8]) -> Option<Image> {
        if (width, height) != (self.width, self.height) || rgba.len() != self.data.len() * 4 {
            return None;
        }
        let mut pixels = rgba.to_vec();
        for (p, &m) in pixels.chunks_exact_mut(4).zip(self.data.iter()) {
            p[3] = (u16::from(p[3]) * u16::from(m) / 255) as u8;
        }
        Some(Image::rgba(width, height, pixels))
    }
}

/// Um modelo do app: o caminho da propriedade e o arquivo, já lido.
#[derive(Clone, Default, PartialEq)]
pub struct MlModelFile {
    pub path: String,
    pub data: Option<Arc<Vec<u8>>>,
}

impl std::fmt::Debug for MlModelFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MlModelFile({})", self.path)
    }
}

/// De onde vem o som do `SpeechRecognizer` e do `SpeechTranslator`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum MlAudio {
    #[default]
    Microphone,
    /// Um arquivo do aparelho.
    File(String),
}

/// Um pedido de um componente, com as propriedades dele.
#[derive(Clone, Debug)]
pub enum MlRequest {
    Barcodes { image: Image, formats: BarcodeFormats },
    Faces { image: Image, mode: DetectionMode, landmarks: bool, contours: bool, classify: bool, tracking: bool, min_size: f64 },
    FaceMesh { image: Image },
    /// `model`: um modelo do app (TensorFlow Lite); vazio, o padrão.
    Labels { image: Image, model: MlModelFile, min_confidence: f64, max_results: i64 },
    Objects { image: Image, model: MlModelFile, multiple: bool, classify: bool, tracking: bool, min_confidence: f64, max_results: i64 },
    Pose { image: Image, mode: DetectionMode, tracking: bool },
    Selfie { image: Image, tracking: bool },
    Subjects { image: Image },
    /// `before`: o texto que já está antes; `width`/`height`: a área onde se escreve (0: não se sabe).
    Ink { strokes: Vec<InkStroke>, language: String, before: String, width: f64, height: f64, max_results: i64 },
    IdentifyLanguage { text: String, min_confidence: f64 },
    /// `source` vazio: a língua é descoberta pelo texto.
    Translate { text: String, source: String, target: String },
    Replies { messages: Vec<ReplyMessage> },
    Entities { text: String, language: String, kinds: EntityKinds },
    ScanDocument { mode: DocumentScanMode, gallery: bool, max_pages: i64, pdf: bool },
    ScanCode { formats: BarcodeFormats, auto_zoom: bool, manual_input: bool },
    Generate { prompt: String, images: Vec<Image>, instructions: String, session: String, temperature: f64, top_k: i64, max_tokens: i64, candidates: i64, preference: ModelPreference },
    /// As funções são pedidas de volta pelo [`MlJob::call`].
    Agent { prompt: String, images: Vec<Image>, instructions: String, session: String, functions: Vec<AgentFunction>, max_turns: i64 },
    Decide { text: String, images: Vec<Image>, questions: Vec<DecisionQuestion> },
    Describe { image: Image },
    Summarize { text: String, input: SummaryInput, length: SummaryLength, language: String },
    Proofread { text: String, input: ProofreadInput, language: String },
    Rewrite { text: String, style: RewriteStyle, language: String },
    /// Reconhece até o [`MlJob::finish_requested`] (o microfone) ou o fim do arquivo.
    Transcribe { audio: MlAudio, language: String, mode: SpeechMode, word_times: bool },
    TranslateSpeech { audio: MlAudio, source: String, target: String, speak: bool },
    Speak { text: String, language: String, voice: String },
    /// As vozes do `SpeechSynthesizer`.
    Voices { language: String },
    Embed { text: String, image: Option<Image>, task: EmbeddingTask, title: String, dimensions: i64 },
    /// O modelo de um item (`name`: a língua, na tradução, na escrita e nas entidades).
    Model { task: MlTask, name: String, action: ModelAction },
    /// Os modelos já baixados de um item.
    Models { task: MlTask },
}

choices! {
    /// O item de um pedido.
    MlTask {
        #[default]
        Barcodes = "barcodes",
        Faces = "faces",
        FaceMesh = "face_mesh",
        Labels = "labels",
        Objects = "objects",
        Pose = "pose",
        Selfie = "selfie",
        Subjects = "subjects",
        Ink = "ink",
        IdentifyLanguage = "identify_language",
        Translate = "translate",
        Replies = "replies",
        Entities = "entities",
        ScanDocument = "scan_document",
        ScanCode = "scan_code",
        Generate = "generate",
        Agent = "agent",
        Decide = "decide",
        Describe = "describe",
        Summarize = "summarize",
        Proofread = "proofread",
        Rewrite = "rewrite",
        Transcribe = "transcribe",
        TranslateSpeech = "translate_speech",
        Speak = "speak",
        Embed = "embed",
    }
}

impl MlRequest {
    /// O item do pedido (o do modelo, nos pedidos de modelo).
    pub fn task(&self) -> MlTask {
        match self {
            Self::Barcodes { .. } => MlTask::Barcodes,
            Self::Faces { .. } => MlTask::Faces,
            Self::FaceMesh { .. } => MlTask::FaceMesh,
            Self::Labels { .. } => MlTask::Labels,
            Self::Objects { .. } => MlTask::Objects,
            Self::Pose { .. } => MlTask::Pose,
            Self::Selfie { .. } => MlTask::Selfie,
            Self::Subjects { .. } => MlTask::Subjects,
            Self::Ink { .. } => MlTask::Ink,
            Self::IdentifyLanguage { .. } => MlTask::IdentifyLanguage,
            Self::Translate { .. } => MlTask::Translate,
            Self::Replies { .. } => MlTask::Replies,
            Self::Entities { .. } => MlTask::Entities,
            Self::ScanDocument { .. } => MlTask::ScanDocument,
            Self::ScanCode { .. } => MlTask::ScanCode,
            Self::Generate { .. } => MlTask::Generate,
            Self::Agent { .. } => MlTask::Agent,
            Self::Decide { .. } => MlTask::Decide,
            Self::Describe { .. } => MlTask::Describe,
            Self::Summarize { .. } => MlTask::Summarize,
            Self::Proofread { .. } => MlTask::Proofread,
            Self::Rewrite { .. } => MlTask::Rewrite,
            Self::Transcribe { .. } => MlTask::Transcribe,
            Self::TranslateSpeech { .. } => MlTask::TranslateSpeech,
            Self::Speak { .. } | Self::Voices { .. } => MlTask::Speak,
            Self::Embed { .. } => MlTask::Embed,
            Self::Model { task, .. } | Self::Models { task } => *task,
        }
    }

    /// A recusa de quem não faz este item.
    pub fn unsupported(&self) -> String {
        crate::messages::tf("o provedor ligado não faz este item: {0}", &[&self.task().name()])
    }
}

/// O que um provedor devolve: o de cada pedido.
#[derive(Clone, Debug, PartialEq)]
pub enum MlAnswer {
    Barcodes(Vec<ScannedBarcode>),
    Faces(Vec<DetectedFace>),
    FaceMesh(Vec<MeshFace>),
    Labels(Vec<ImageLabel>),
    Objects(Vec<DetectedObject>),
    /// Vazio: ninguém na imagem.
    Pose(Vec<BodyPoint>),
    /// A máscara e o recorte (a imagem com o resto transparente). Os assuntos, só no `Subjects`.
    Cutout { mask: MlMask, image: Image, subjects: Vec<ImageSubject> },
    Ink(Vec<InkCandidate>),
    Languages(Vec<LanguageCandidate>),
    Translation { text: String, source: String },
    Replies(Vec<String>),
    Entities(Vec<TextEntity>),
    /// Os arquivos das páginas (JPEG) e o do PDF; nenhum: o usuário desistiu.
    Document { pages: Vec<String>, pdf: String },
    /// `None`: o usuário desistiu.
    Code(Option<ScannedBarcode>),
    Generated { text: String, candidates: Vec<String>, reason: FinishReason, tokens: i64 },
    Decisions(Vec<DecisionAnswer>),
    /// O texto (a descrição, o resumo, o corrigido, o reescrito) e as outras sugestões.
    Text { text: String, suggestions: Vec<String> },
    Speech { text: String, words: Vec<SpokenWord> },
    /// A fala acabou.
    Spoken,
    Voices(Vec<SpeechVoice>),
    Embedding { values: Vec<f64>, model: String },
    Model { name: String, state: ModelState },
    Models(Vec<String>),
}

/// Um pedaço do resultado, antes do fim ([`MlJob`]).
#[derive(Clone, Debug, PartialEq)]
pub enum MlPartial {
    /// O texto que chegou agora (ou o da fala até aqui, que substitui o anterior).
    Text(String),
    /// Uma frase pronta da fala (as seguintes começam do zero).
    Sentence(String),
    /// Quanto do modelo já foi baixado (`total` 0: não se sabe).
    Progress { done: i64, total: i64 },
    /// O volume do microfone (0 a 1).
    Level(f64),
}

type PartialFn = dyn Fn(MlPartial) + Send + Sync;
type CallFn = dyn Fn(&str, &str) -> Result<String, String> + Send + Sync;
type Hook = Box<dyn Fn(bool) + Send + Sync>;

/// O pedido em andamento, visto pelo provedor: os pedaços do resultado, o cancelar e as funções do
/// app. Barato de clonar; vale de qualquer thread.
#[derive(Clone, Default)]
pub struct MlJob(Arc<JobState>);

#[derive(Default)]
struct JobState {
    cancelled: AtomicBool,
    finish: AtomicBool,
    hooks: Mutex<Vec<Hook>>,
    partial: Option<Box<PartialFn>>,
    call: Option<Box<CallFn>>,
}

impl MlJob {
    /// `partial` recebe os pedaços; `call` faz uma função do app (o nome e os argumentos em JSON) e
    /// devolve o resultado em JSON.
    pub fn new(
        partial: impl Fn(MlPartial) + Send + Sync + 'static,
        call: impl Fn(&str, &str) -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(JobState { partial: Some(Box::new(partial)), call: Some(Box::new(call)), ..JobState::default() }))
    }

    pub fn partial(&self, part: MlPartial) {
        if !self.cancelled()
            && let Some(f) = &self.0.partial
        {
            f(part);
        }
    }

    /// Chama a função `name` do app e espera o resultado (o `LanguageAgent`).
    pub fn call(&self, name: &str, arguments: &str) -> Result<String, String> {
        match &self.0.call {
            Some(f) if !self.cancelled() => f(name, arguments),
            _ => Err(crate::messages::t("cancelado")),
        }
    }

    pub fn cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Parar de ouvir e devolver o que já foi reconhecido (o `stop` da fala).
    pub fn finish_requested(&self) -> bool {
        self.0.finish.load(Ordering::SeqCst)
    }

    /// `f` roda quando o pedido é cancelado (`true`) ou mandado terminar (`false`); na hora, se já
    /// foi. Não guarde o próprio `MlJob` em `f`: ele nunca seria liberado.
    pub fn on_stop(&self, f: impl Fn(bool) + Send + Sync + 'static) {
        if self.cancelled() || self.finish_requested() {
            f(self.cancelled());
        }
        if let Ok(mut hooks) = self.0.hooks.lock() {
            hooks.push(Box::new(f));
        }
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        self.stopped();
    }

    pub fn finish(&self) {
        self.0.finish.store(true, Ordering::SeqCst);
        self.stopped();
    }

    fn stopped(&self) {
        if let Ok(hooks) = self.0.hooks.lock() {
            hooks.iter().for_each(|f| f(self.cancelled()));
        }
    }
}

/// Quem faz: roda numa thread e pode demorar.
pub type MlRunner = Arc<dyn Fn(MlRequest, &MlJob) -> Result<MlAnswer, String> + Send + Sync>;

/// O provedor dos componentes de aprendizado de máquina.
///
/// ```
/// use aylis_core::providers::{MlAnswer, MlProvider, MlRequest, MlRunner};
///
/// struct UpperCase;
/// impl MlProvider for UpperCase {
///     fn runner(&self) -> MlRunner {
///         std::sync::Arc::new(|request, _job| match request {
///             MlRequest::Translate { text, source, .. } => Ok(MlAnswer::Translation { text: text.to_uppercase(), source }),
///             other => Err(other.unsupported()),
///         })
///     }
/// }
/// ```
pub trait MlProvider {
    fn runner(&self) -> MlRunner;
}

/// Quem tem uma imagem que muda (a `CameraView`, o `VideoPlayer`, o `Image`): o `source` dos
/// componentes que leem ao vivo.
pub trait FrameProvider {
    /// A imagem de agora (`None`: ainda não há).
    fn current_image(&self, ui: &crate::Ui) -> Option<Image>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O registro vai no evento e volta igual, com o nome do campo no catálogo.
    #[test]
    fn a_record_goes_through_the_event() {
        let face = DetectedFace {
            tracking_id: 7,
            yaw: -12.5,
            landmarks: vec![FaceLandmark { part: FacePart::LeftEye, x: 10.0, y: 20.0 }],
            contours: vec![FaceContour { outline: FaceOutline::NoseBridge, points: vec![MlPoint { x: 1.0, y: 2.0 }] }],
            ..Default::default()
        };
        assert_eq!(DetectedFace::from_args(&EventArgs::Text(face.to_json_text())), Some(face));
        let (name, kind) = DetectedFace::INFO.fields[11];
        assert_eq!((name, kind), ("landmarks", PropKind::RecordList(FaceLandmark::INFO)));
    }

    #[test]
    fn a_set_of_choices_is_a_property() {
        let set: BarcodeFormats = [BarcodeFormat::Qr, BarcodeFormat::Ean13].into_iter().collect();
        assert_eq!(set.to_value(), PropValue::Set(vec!["ean13".into(), "qr".into()]));
        assert_eq!(<BarcodeFormats as PropType>::from_value(PropValue::String("qr, EAN13".into())).ok(), Some(set));
        assert!(<BarcodeFormats as PropType>::from_value(PropValue::String("qrx".into())).is_err());
    }

    #[test]
    fn the_job_runs_the_hooks_once_stopped() {
        let job = MlJob::default();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = count.clone();
        job.on_stop(move |cancelled| {
            assert!(cancelled);
            c.fetch_add(1, Ordering::SeqCst);
        });
        job.cancel();
        assert!(job.cancelled() && job.call("x", "{}").is_err());
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_mask_cuts_the_image() {
        let mask = MlMask { width: 2, height: 1, data: Arc::new(vec![255, 0]) };
        let cut = mask.cut(2, 1, &[9, 9, 9, 255, 8, 8, 8, 255]).unwrap();
        assert_eq!(cut.source().to_rgba8().unwrap().2.as_ref(), &[9, 9, 9, 255, 8, 8, 8, 0]);
        assert!(mask.cut(1, 1, &[0; 4]).is_none());
    }
}
