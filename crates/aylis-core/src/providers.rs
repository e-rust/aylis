//! Provedores (item 25): o que depende de projeto de terceiros vira um par. O componente que o
//! app usa diz **o que** faz (o `Barcode`, o `Export`, o `Report`, o `MapView`, com as
//! propriedades e os eventos de sempre); um componente provedor diz **quem** faz (com a
//! biblioteca). O componente aponta o provedor pela propriedade `provider`, como o
//! `data_source` aponta o dataset; sem provedor ligado, vale o provedor padrão do Aylis (não é
//! erro). Trocar de biblioteca é trocar o provedor; um formato novo é um provedor novo; o app
//! só leva o código dos provedores que os forms usam (o `aylis-build` registra por classe).
//!
//! Um contrato (trait) por assunto, aqui no núcleo (sem nada de sistema nem de biblioteca):
//! [`BarcodeProvider`], [`ExportProvider`], [`PdfProvider`], [`MapTileProvider`],
//! [`MediaTagsProvider`], [`HttpProvider`] e [`WebSocketProvider`] (os clientes de rede), e os
//! dos documentos do `DocViewer` ([`PagedDocumentProvider`], [`SpreadsheetProvider`],
//! [`TextDocumentProvider`] e [`DocumentConverterProvider`]; veja [`documents`]) e o do corretor
//! ortográfico dos campos ([`SpellProvider`], ligado pelo `spell_provider`) e o dos bancos de dados
//! do `Database` ([`DatabaseProvider`]; veja [`database`]) e o do reconhecimento de texto em imagem
//! do `TextRecognizer` ([`OcrProvider`]) e o do aprendizado de máquina no aparelho ([`MlProvider`];
//! veja [`ml`]). O componente provedor devolve o seu em [`Component::provided`](crate::Component::provided).

pub mod database;
pub mod documents;
pub mod ml;
pub use database::*;
pub use documents::*;
pub use ml::*;

use crate::pages::{Page, PageSet};
use crate::ui::Ui;
use crate::component::ComponentId;

/// O que um componente provedor oferece (um assunto por vez).
#[derive(Clone, Copy)]
pub enum Provided<'a> {
    Barcode(&'a dyn BarcodeProvider),
    Export(&'a dyn ExportProvider),
    Pdf(&'a dyn PdfProvider),
    MapTiles(&'a dyn MapTileProvider),
    MediaTags(&'a dyn MediaTagsProvider),
    Http(&'a dyn HttpProvider),
    WebSocket(&'a dyn WebSocketProvider),
    DocumentConverter(&'a dyn DocumentConverterProvider),
    PagedDocument(&'a dyn PagedDocumentProvider),
    Spreadsheet(&'a dyn SpreadsheetProvider),
    TextDocument(&'a dyn TextDocumentProvider),
    Spell(&'a dyn SpellProvider),
    Database(&'a dyn DatabaseProvider),
    Ocr(&'a dyn OcrProvider),
    Ml(&'a dyn MlProvider),
    Frames(&'a dyn FrameProvider),
}

/// O assunto de um provedor, sem o provedor: o que a propriedade `provider` de um componente
/// espera ([`Ui::expected_provider`]) e o que um componente provê ([`Provided::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderKind {
    Barcode,
    Export,
    Pdf,
    MapTiles,
    MediaTags,
    Http,
    WebSocket,
    DocumentConverter,
    PagedDocument,
    Spreadsheet,
    TextDocument,
    Spell,
    Database,
    Ocr,
    Ml,
    Frames,
}

impl ProviderKind {
    /// O assunto por extenso, para os avisos.
    pub fn label(self) -> &'static str {
        match self {
            Self::Barcode => "código de barras",
            Self::Export => "exportação",
            Self::Pdf => "PDF",
            Self::MapTiles => "blocos de mapa",
            Self::MediaTags => "tags de mídia",
            Self::Http => "HTTP",
            Self::WebSocket => "WebSocket",
            Self::DocumentConverter => "conversão de documentos",
            Self::PagedDocument => "documentos paginados",
            Self::Spreadsheet => "planilhas",
            Self::TextDocument => "documentos de texto",
            Self::Spell => "correção ortográfica",
            Self::Database => "banco de dados",
            Self::Ocr => "reconhecimento de texto em imagem",
            Self::Ml => "aprendizado de máquina",
            Self::Frames => "imagens",
        }
    }
}

impl Provided<'_> {
    pub fn kind(&self) -> ProviderKind {
        match self {
            Self::Barcode(_) => ProviderKind::Barcode,
            Self::Export(_) => ProviderKind::Export,
            Self::Pdf(_) => ProviderKind::Pdf,
            Self::MapTiles(_) => ProviderKind::MapTiles,
            Self::MediaTags(_) => ProviderKind::MediaTags,
            Self::Http(_) => ProviderKind::Http,
            Self::WebSocket(_) => ProviderKind::WebSocket,
            Self::DocumentConverter(_) => ProviderKind::DocumentConverter,
            Self::PagedDocument(_) => ProviderKind::PagedDocument,
            Self::Spreadsheet(_) => ProviderKind::Spreadsheet,
            Self::TextDocument(_) => ProviderKind::TextDocument,
            Self::Spell(_) => ProviderKind::Spell,
            Self::Database(_) => ProviderKind::Database,
            Self::Ocr(_) => ProviderKind::Ocr,
            Self::Ml(_) => ProviderKind::Ml,
            Self::Frames(_) => ProviderKind::Frames,
        }
    }
}

/// As propriedades que apontam um provedor, por classe, e o assunto que cada uma espera. Vale
/// para as classes que estendem estas. Propriedade nova entra aqui (o teste
/// `every_provider_property_has_its_kind` confere).
const PROVIDER_PROPERTIES: &[(&str, &str, ProviderKind)] = &[
    ("Barcode", "provider", ProviderKind::Barcode),
    ("BarcodeScanner", "provider", ProviderKind::Ml),
    ("CodeScanner", "provider", ProviderKind::Ml),
    ("Database", "provider", ProviderKind::Database),
    ("DecisionModel", "provider", ProviderKind::Ml),
    ("DocViewer", "provider", ProviderKind::DocumentConverter),
    ("DocViewer", "paged_provider", ProviderKind::PagedDocument),
    ("DocViewer", "sheet_provider", ProviderKind::Spreadsheet),
    ("DocViewer", "text_provider", ProviderKind::TextDocument),
    ("DocumentScanner", "provider", ProviderKind::Ml),
    ("Edit", "spell_provider", ProviderKind::Spell),
    ("EntityExtractor", "provider", ProviderKind::Ml),
    ("Export", "provider", ProviderKind::Export),
    ("FaceDetector", "provider", ProviderKind::Ml),
    ("FaceMeshDetector", "provider", ProviderKind::Ml),
    ("HttpClient", "provider", ProviderKind::Http),
    ("HunspellSpellChecker", "fallback", ProviderKind::Spell),
    ("ImageDescriber", "provider", ProviderKind::Ml),
    ("ImageLabeler", "provider", ProviderKind::Ml),
    ("InkRecognizer", "provider", ProviderKind::Ml),
    ("LanguageAgent", "provider", ProviderKind::Ml),
    ("LanguageIdentifier", "provider", ProviderKind::Ml),
    ("LanguageModel", "provider", ProviderKind::Ml),
    ("MapView", "provider", ProviderKind::MapTiles),
    ("MediaInfo", "provider", ProviderKind::MediaTags),
    ("Memo", "spell_provider", ProviderKind::Spell),
    ("ObjectDetector", "provider", ProviderKind::Ml),
    ("PoseDetector", "provider", ProviderKind::Ml),
    ("Report", "provider", ProviderKind::Pdf),
    ("SelfieSegmenter", "provider", ProviderKind::Ml),
    ("SmartReply", "provider", ProviderKind::Ml),
    ("SpeechRecognizer", "provider", ProviderKind::Ml),
    ("SpeechSynthesizer", "provider", ProviderKind::Ml),
    ("SpeechTranslator", "provider", ProviderKind::Ml),
    ("SubjectSegmenter", "provider", ProviderKind::Ml),
    ("TextEmbedder", "provider", ProviderKind::Ml),
    ("TextProofreader", "provider", ProviderKind::Ml),
    ("TextRecognizer", "provider", ProviderKind::Ocr),
    ("TextRewriter", "provider", ProviderKind::Ml),
    ("TextSummarizer", "provider", ProviderKind::Ml),
    ("Translator", "provider", ProviderKind::Ml),
    ("WebSocketClient", "provider", ProviderKind::WebSocket),
    ("WordListSpellChecker", "fallback", ProviderKind::Spell),
];

// ---------------------------------------------------------------------------
// Corretor ortográfico

/// Quem confere depois de um provedor do corretor as palavras que ele não conhece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpellFallback {
    /// Ninguém: o provedor sozinho decide (uma lista de termos vira um dicionário fechado).
    #[default]
    None,
    /// O corretor do sistema (`Services::text_assist`).
    System,
    /// Outro provedor do corretor (o `fallback` do componente).
    Provider(ComponentId),
}

/// Quem corrige e sugere o texto dos campos (`spell_provider` do `Edit` e do `Memo`): o motor
/// ([`TextAssist`](crate::textassist::TextAssist)) e quem vem depois dele. Sem provedor ligado,
/// o campo usa o de `Services::text_assist` (o nativo do sistema). [`Ui::text_assist`] monta a
/// cadeia.
pub trait SpellProvider {
    /// O motor; `None`: este provedor não confere nada (o `SystemSpellChecker`, que só aponta o
    /// do sistema).
    fn engine(&self) -> Option<crate::textassist::SharedAssist>;
    /// Quem vem depois.
    fn fallback(&self) -> SpellFallback {
        SpellFallback::None
    }
}

// ---------------------------------------------------------------------------
// Códigos de barras

/// Um código pronto para desenhar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarcodeImage {
    /// De barras (1D): os módulos da esquerda para a direita (`true` = barra escura), e o
    /// texto legível que vai embaixo.
    Linear { modules: Vec<bool>, text: String },
    /// Em matriz (2D, como o QR Code): `width` módulos por linha, linha a linha.
    Matrix { width: usize, modules: Vec<bool> },
}

/// O nível de correção de erro de um código em matriz (o QR Code): quanto do código pode
/// estar estragado (sujo, rasgado, com um logo por cima) e ainda ser lido. Mais correção é
/// um código maior para o mesmo dado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorCorrection {
    /// L: cerca de 7%.
    Low,
    /// M: cerca de 15% (o padrão).
    #[default]
    Medium,
    /// Q: cerca de 25%.
    Quartile,
    /// H: cerca de 30%.
    High,
}

impl crate::prop::PropEnum for ErrorCorrection {
    const NAMES: &'static [&'static str] = &["low", "medium", "quartile", "high"];

    fn from_index(index: usize) -> Option<Self> {
        [ErrorCorrection::Low, ErrorCorrection::Medium, ErrorCorrection::Quartile, ErrorCorrection::High].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// O que o componente pede além do formato e do dado (o provedor usa o que o formato tem).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarcodeOptions {
    /// A correção de erro dos códigos em matriz (o QR Code); os de barras não têm.
    pub error_correction: ErrorCorrection,
}

/// Quem gera os códigos de barras.
pub trait BarcodeProvider {
    /// Os formatos que sabe gerar (`code128`, `ean13`, `qr`...), em minúsculas.
    fn formats(&self) -> Vec<&'static str>;
    /// O código de `data` no formato `format`, com as opções do componente. Dado que não cabe
    /// no formato: `Err` com o motivo (o controle mostra o motivo no lugar do código).
    fn encode(&self, format: &str, data: &str, options: &BarcodeOptions) -> Result<BarcodeImage, String>;
}

// ---------------------------------------------------------------------------
// Exportação de tabelas (planilha, CSV...)

/// O tipo de uma coluna exportada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnKind {
    #[default]
    Text,
    Integer,
    /// Número com casas (dinheiro, quantidade).
    Number,
    Date,
    DateTime,
    Bool,
}

/// Um valor de uma célula exportada.
#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
    /// Data (ano, mês, dia).
    Date(i32, u32, u32),
    /// Data e hora (ano, mês, dia, hora, minuto, segundo).
    DateTime(i32, u32, u32, u32, u32, u32),
}

/// Uma coluna: o título, o tipo e o formato de exibição (`#,##0.00`; vazio: o padrão).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportColumn {
    pub title: String,
    pub kind: ColumnKind,
    pub format: String,
}

/// Uma tabela para exportar (uma aba da planilha).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportTable {
    pub name: String,
    pub columns: Vec<ExportColumn>,
    pub rows: Vec<Vec<CellValue>>,
}

/// Quem grava tabelas num formato de arquivo.
pub trait ExportProvider {
    /// A extensão do arquivo, sem o ponto (`xlsx`, `csv`).
    fn extension(&self) -> &'static str;
    /// O tipo do conteúdo (`text/csv`...).
    fn mime(&self) -> &'static str;
    /// O arquivo com as tabelas (uma aba por tabela, onde o formato tem abas).
    fn write(&self, tables: &[ExportTable]) -> Result<Vec<u8>, String>;
}

// ---------------------------------------------------------------------------
// PDF

/// Quem transforma as páginas gravadas (um relatório) em PDF. O documento é montado página
/// por página ([`PdfProvider::begin`]): um relatório enorme não precisa de todas as páginas na
/// memória ao mesmo tempo. O padrão (sem provedor ligado no `Report`) é o de
/// [`Services::pdf`](crate::Services::pdf), que o `aylis-providers` põe (o `KrillaPdfProvider`);
/// o núcleo não escreve PDF (decidido pelo autor em 15/11).
pub trait PdfProvider {
    /// Começa um documento com páginas de `width` × `height` pontos.
    fn begin(&self, width: f32, height: f32) -> Result<Box<dyn PdfDocument>, String>;

    /// O PDF de todas as páginas de uma vez.
    fn write(&self, pages: &PageSet) -> Result<Vec<u8>, String> {
        let mut doc = self.begin(pages.width, pages.height)?;
        for page in &pages.pages {
            doc.add_page(page)?;
        }
        doc.finish()
    }
}

/// Um PDF sendo montado ([`PdfProvider::begin`]).
pub trait PdfDocument {
    fn add_page(&mut self, page: &Page) -> Result<(), String>;
    /// Os bytes do arquivo.
    fn finish(self: Box<Self>) -> Result<Vec<u8>, String>;
}

// ---------------------------------------------------------------------------
// Mapas

/// Quem fornece as imagens (tiles) do mapa.
pub trait MapTileProvider {
    /// O endereço da imagem do quadro `x`, `y` no nível de zoom `z`.
    fn tile_url(&self, z: u32, x: u32, y: u32) -> String;
    /// O crédito que o mapa mostra no canto (exigido pela maioria dos servidores).
    fn attribution(&self) -> String;
}

/// Um servidor de blocos pelo endereço: `url` com `{z}`, `{x}` e `{y}` (e `{s}`, trocado por
/// `a`, `b` ou `c` para dividir os pedidos), e o crédito que a licença dele pede. O padrão é
/// o OpenStreetMap, o que o `MapView` usa sem provedor ligado; o `TileServerProvider` é este
/// como componente (outro servidor é só outro endereço nele).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileServer {
    pub url: String,
    pub attribution: String,
}

impl Default for TileServer {
    fn default() -> Self {
        Self { url: "https://tile.openstreetmap.org/{z}/{x}/{y}.png".into(), attribution: "© OpenStreetMap".into() }
    }
}

impl TileServer {
    /// O endereço do bloco a partir do modelo (`{z}`, `{x}`, `{y}` e `{s}`).
    pub fn expand(template: &str, z: u32, x: u32, y: u32) -> String {
        let shard = ["a", "b", "c"][((x + y) % 3) as usize];
        template.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string()).replace("{s}", shard)
    }

    /// Por que o endereço não vira bloco de mapa (vazio, sem `{z}`, `{x}` ou `{y}`, ou de outro
    /// esquema que não `http` e `https`): o mapa ficaria vazio, sem aviso. `None`: serve.
    pub fn url_problem(template: &str) -> Option<String> {
        let url = template.trim();
        if url.is_empty() {
            return Some("o `url` está vazio: o mapa fica sem blocos (use o endereço do servidor, com {z}, {x} e {y})".into());
        }
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            return Some(format!("o `url` precisa começar com http:// ou https:// (está '{url}')"));
        }
        let missing: Vec<&str> = ["{z}", "{x}", "{y}"].into_iter().filter(|m| !url.contains(m)).collect();
        (!missing.is_empty()).then(|| format!("falta {} no `url`: todo bloco do mapa viria igual", missing.join(" e ")))
    }
}

impl MapTileProvider for TileServer {
    fn tile_url(&self, z: u32, x: u32, y: u32) -> String {
        Self::expand(&self.url, z, x, y)
    }

    fn attribution(&self) -> String {
        self.attribution.clone()
    }
}

// ---------------------------------------------------------------------------

impl Ui {
    /// O que o componente `id` provê (um componente provedor), se for um.
    pub fn provided(&self, id: ComponentId) -> Option<Provided<'_>> {
        self.component(id)?.provided()
    }

    /// O assunto do provedor que a propriedade `property` do componente `id` espera; `None`:
    /// ela não aponta um provedor (ou é de uma classe do app, que o Aylis não conhece).
    pub fn expected_provider(&self, id: ComponentId, property: &str) -> Option<ProviderKind> {
        // Pelo nome antes: a cadeia de classes só é montada para as propriedades da tabela.
        if !PROVIDER_PROPERTIES.iter().any(|(_, p, _)| *p == property) {
            return None;
        }
        let mut chain = Vec::new();
        self.component(id)?.class_chain(&mut chain);
        PROVIDER_PROPERTIES.iter().find(|(class, p, _)| *p == property && chain.contains(class)).map(|(_, _, kind)| *kind)
    }

    /// Por que `target` não serve na propriedade `property` do componente `id`: ela espera um
    /// provedor de outro assunto (um `CsvProvider` no `provider` do `Barcode`), e o componente
    /// usaria o padrão em silêncio. `None`: serve, ou a propriedade não é de provedor.
    pub fn wrong_provider(&self, id: ComponentId, property: &str, target: ComponentId) -> Option<String> {
        let expected = self.expected_provider(id, property)?;
        if self.provided(target).is_some_and(|p| p.kind() == expected) {
            return None;
        }
        let class = |id| self.component(id).map_or("", |c| c.class_name());
        Some(format!("o `{property}` do {} espera um provedor de {}, e {} é um {}: vale o padrão", class(id), expected.label(), self.name(target).unwrap_or("o componente"), class(target)))
    }
}

// ---------------------------------------------------------------------------
// Tags de mídia

/// O que se lê de um arquivo de áudio ou vídeo: as tags, a duração e a capa embutida (o
/// `MediaInfo`; decidido em 21/11: um componente com provedor, não propriedades do player).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaTags {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// O número da faixa no álbum (0: sem).
    pub track: u32,
    /// O ano (0: sem).
    pub year: u32,
    /// Em segundos (0: não se sabe).
    pub duration: f64,
    /// A imagem embutida (a capa do álbum), como está no arquivo (PNG, JPEG).
    pub cover: Option<Vec<u8>>,
}

/// De onde ler: um caminho do disco ou os bytes (um arquivo do projeto), com a extensão.
#[derive(Clone, Debug)]
pub enum MediaInput {
    Path(String),
    Bytes(Vec<u8>, String),
}

/// Quem lê as tags: roda em outra thread (uma playlist inteira em segundo plano).
pub type TagReader = std::sync::Arc<dyn Fn(&MediaInput) -> Result<MediaTags, String> + Send + Sync>;

/// O provedor de tags de mídia: devolve o leitor (que vai para outra thread).
pub trait MediaTagsProvider {
    fn tag_reader(&self) -> TagReader;
}

// ---------------------------------------------------------------------------
// Reconhecimento de texto em imagem (OCR)

/// Uma linha de texto achada na imagem, com o retângulo dela em pixels da imagem (a origem no
/// canto de cima à esquerda).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// As palavras da linha, na ordem, cada uma com o retângulo dela (para selecionar o texto
    /// palavra por palavra). Vazio: o provedor não separa as palavras.
    pub words: Vec<OcrWord>,
}

/// Uma palavra de uma [`OcrLine`], com o retângulo em pixels da imagem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrWord {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// O que o OCR achou: o texto inteiro (as linhas separadas por `\n`) e as linhas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrResult {
    pub text: String,
    pub lines: Vec<OcrLine>,
}

/// Quem reconhece: recebe a imagem e a língua (código BCP-47 como `pt-BR`; vazio, a do
/// sistema) e devolve o texto. Roda fora da thread da tela (o reconhecimento leva de dezenas de
/// milissegundos a segundos): o componente leva para uma thread e volta à tela por `post`.
pub type OcrRecognizer = std::sync::Arc<dyn Fn(&crate::Image, &str) -> Result<OcrResult, String> + Send + Sync>;

/// O provedor do reconhecimento de texto em imagem (o `TextRecognizer`): devolve o
/// reconhecedor, que vai para outra thread, como o [`MediaTagsProvider`].
pub trait OcrProvider {
    /// As línguas que sabe reconhecer (códigos BCP-47, como `pt-BR` e `en-US`).
    fn languages(&self) -> Vec<String>;
    /// O reconhecedor (que roda em qualquer thread).
    fn recognizer(&self) -> OcrRecognizer;
}

// ---------------------------------------------------------------------------
// Rede: HTTP e WebSocket

/// Um pedido HTTP: o método, o endereço, os cabeçalhos e o corpo, com os limites que o
/// provedor respeita (o prazo, o tamanho da resposta e os redirecionamentos).
#[derive(Clone, Debug, PartialEq)]
pub struct HttpRequest {
    /// `GET`, `POST`, `PUT`, `PATCH`, `DELETE`... (em maiúsculas).
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// O prazo do pedido inteiro (conectar, mandar e ler), em milissegundos; 0: sem prazo.
    pub timeout_ms: u32,
    /// O prazo só para conectar (achar o endereço, abrir a conexão e o TLS), em milissegundos: o
    /// servidor fora do ar falha logo, e a resposta grande continua com o `timeout_ms`. 0: só o
    /// `timeout_ms`. No navegador não vale (quem conecta é ele).
    pub connect_timeout_ms: u32,
    /// Cancela o pedido de outra thread ([`HttpCancel::cancel`]): a conexão é fechada, onde
    /// estiver (conectando, esperando ou lendo), e a resposta vem com o erro "cancelado".
    pub cancel: Option<HttpCancel>,
    /// A maior resposta aceita, em bytes (acima disso, erro); 0: o padrão (16 MB).
    pub max_response_bytes: u64,
    /// Quantos redirecionamentos seguir (0: nenhum; a resposta 3xx volta como está).
    pub max_redirects: u32,
    /// Aceita `http://` (sem TLS) para fora deste computador, também num redirecionamento.
    /// Desligado, só `https://`, e `http://` só para `localhost`/`127.0.0.1`/`::1`.
    pub allow_http: bool,
    /// Grava o corpo da resposta neste arquivo, aos poucos, em vez de guardá-lo na memória (o
    /// [`HttpResponse::file`]). Só uma resposta 2xx; a de erro vem no `body`. O arquivo só
    /// aparece inteiro: até o fim, ele tem `.part` no nome. No navegador, ele vai
    /// para os downloads, e do caminho vale só o nome.
    pub save_to: Option<std::path::PathBuf>,
    /// Por onde o pedido sai: o proxy do sistema (o padrão), direto ou o de
    /// [`proxy_url`](Self::proxy_url). No navegador não muda nada (quem decide é ele).
    pub proxy: HttpProxy,
    /// O proxy do [`HttpProxy::Custom`] (`http://10.0.0.1:3128`, com `usuário:senha@` se
    /// precisar); nos outros modos, não vale.
    pub proxy_url: String,
    /// Quem recebe o progresso da resposta (recebidos e total; total 0 quando o servidor não
    /// manda o tamanho). O provedor chama juntando (no máximo ~10 vezes por segundo) e sempre
    /// uma vez no fim, com recebidos = total. Roda na thread do provedor.
    pub on_progress: Option<HttpOnProgress>,
}

/// Por onde os pedidos HTTP saem (a propriedade `proxy` do `HttpClient`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HttpProxy {
    /// O proxy do sistema: no Windows, o configurado nas opções de internet (`ProxyEnable`,
    /// `ProxyServer` e as exceções do `ProxyOverride`, com o `<local>`); no Linux, no macOS e no
    /// celular, as variáveis `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY`/`NO_PROXY`. O arquivo de
    /// configuração automática (PAC) fica de fora. Este computador (`localhost`, `127.0.0.1`,
    /// `::1`) vai sempre direto.
    #[default]
    System,
    /// Direto, sem proxy.
    None,
    /// O proxy do `proxy_url`, para todo endereço.
    Custom,
}

impl crate::prop::PropEnum for HttpProxy {
    const NAMES: &'static [&'static str] = &["system", "none", "custom"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::System, Self::None, Self::Custom].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O cancelamento de um pedido ([`HttpRequest::cancel`]), de qualquer thread: o pedido leva um
/// clone, e quem quiser parar chama [`cancel`](Self::cancel).
#[derive(Clone, Default)]
pub struct HttpCancel(std::sync::Arc<CancelState>);

#[derive(Default)]
struct CancelState {
    cancelled: std::sync::atomic::AtomicBool,
    hooks: std::sync::Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

/// O erro de um pedido cancelado.
pub const HTTP_CANCELLED: &str = "HTTP: cancelado";

impl HttpCancel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancela: o pedido para onde estiver e responde com [`HTTP_CANCELLED`]. Repetir não faz nada.
    pub fn cancel(&self) {
        if self.0.cancelled.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let hooks = self.0.hooks.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default();
        for hook in hooks {
            hook();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Para o provedor: o que fazer ao cancelar (fechar a conexão). Já cancelado, roda na hora.
    pub fn on_cancel(&self, hook: impl FnOnce() + Send + 'static) {
        if let Ok(mut hooks) = self.0.hooks.lock() {
            if !self.is_cancelled() {
                hooks.push(Box::new(hook));
                return;
            }
        }
        hook();
    }
}

impl std::fmt::Debug for HttpCancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HttpCancel({})", self.is_cancelled())
    }
}

/// Dois são iguais quando são o mesmo cancelamento.
impl PartialEq for HttpCancel {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// O progresso de uma resposta ([`HttpRequest::on_progress`]): recebidos e total, em bytes.
#[derive(Clone)]
pub struct HttpOnProgress(pub std::sync::Arc<dyn Fn(u64, u64) + Send + Sync>);

impl HttpOnProgress {
    pub fn new(f: impl Fn(u64, u64) + Send + Sync + 'static) -> Self {
        Self(std::sync::Arc::new(f))
    }

    pub fn call(&self, received: u64, total: u64) {
        (self.0)(received, total);
    }
}

impl std::fmt::Debug for HttpOnProgress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HttpOnProgress")
    }
}

/// Dois são iguais quando são o mesmo receptor.
impl PartialEq for HttpOnProgress {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// O tamanho padrão da maior resposta aceita (16 MB).
pub const HTTP_MAX_RESPONSE: u64 = 16 * 1024 * 1024;

impl Default for HttpRequest {
    fn default() -> Self {
        Self {
            method: "GET".into(),
            url: String::new(),
            headers: Vec::new(),
            body: Vec::new(),
            timeout_ms: 30_000,
            connect_timeout_ms: 0,
            cancel: None,
            max_response_bytes: HTTP_MAX_RESPONSE,
            max_redirects: 5,
            allow_http: false,
            save_to: None,
            proxy: HttpProxy::System,
            proxy_url: String::new(),
            on_progress: None,
        }
    }
}

impl HttpRequest {
    /// Um pedido com o método e o endereço.
    pub fn new(method: &str, url: impl Into<String>) -> Self {
        Self { method: method.trim().to_ascii_uppercase(), url: url.into(), ..Default::default() }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self::new("GET", url)
    }

    pub fn post(url: impl Into<String>) -> Self {
        Self::new("POST", url)
    }

    pub fn put(url: impl Into<String>) -> Self {
        Self::new("PUT", url)
    }

    pub fn patch(url: impl Into<String>) -> Self {
        Self::new("PATCH", url)
    }

    pub fn delete(url: impl Into<String>) -> Self {
        Self::new("DELETE", url)
    }

    /// Põe um cabeçalho (troca o de mesmo nome, sem diferença de maiúsculas).
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.set_header(name, value);
        self
    }

    /// Como [`header`](Self::header), sem consumir o pedido.
    pub fn set_header(&mut self, name: &str, value: impl Into<String>) {
        self.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
        self.headers.push((name.to_string(), value.into()));
    }

    /// O valor de um cabeçalho do pedido.
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// Grava a resposta no arquivo `path` ([`save_to`](Self::save_to)).
    pub fn save_to(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.save_to = Some(path.into());
        self
    }

    /// `Authorization: Bearer <token>`.
    pub fn bearer(self, token: &str) -> Self {
        self.header("Authorization", format!("Bearer {token}"))
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// O corpo em texto JSON já montado, com `Content-Type: application/json`.
    pub fn json_text(self, json: impl Into<String>) -> Self {
        self.header("Content-Type", "application/json").body(json.into().into_bytes())
    }

    pub fn timeout_ms(mut self, ms: u32) -> Self {
        self.timeout_ms = ms;
        self
    }

    pub fn max_response_bytes(mut self, bytes: u64) -> Self {
        self.max_response_bytes = bytes;
        self
    }

    pub fn max_redirects(mut self, n: u32) -> Self {
        self.max_redirects = n;
        self
    }

    pub fn allow_http(mut self, allow: bool) -> Self {
        self.allow_http = allow;
        self
    }

    /// Por onde o pedido sai ([`proxy`](Self::proxy)); `url` só vale com [`HttpProxy::Custom`].
    pub fn proxy(mut self, proxy: HttpProxy, url: impl Into<String>) -> Self {
        self.proxy = proxy;
        self.proxy_url = url.into();
        self
    }

    /// Recebe o progresso da resposta ([`on_progress`](Self::on_progress)).
    pub fn progress(mut self, f: impl Fn(u64, u64) + Send + Sync + 'static) -> Self {
        self.on_progress = Some(HttpOnProgress::new(f));
        self
    }

    /// O limite da resposta valendo (0 vira o padrão).
    pub fn response_limit(&self) -> u64 {
        if self.max_response_bytes == 0 { HTTP_MAX_RESPONSE } else { self.max_response_bytes }
    }

    /// Confere o esquema de `url` (`https`, ou `http` como diz [`allow_http`](Self::allow_http)).
    /// Todo provedor chama antes de mandar e a cada redirecionamento.
    pub fn check_url(&self, url: &str) -> Result<(), String> {
        check_scheme(url, "https", "http", self.allow_http)
    }
}

static SYSTEM_ROOTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Confere o TLS do HTTP do app (o `HttpClient` e o serviço HTTP da plataforma) pelo verificador
/// do sistema, com as raízes que a empresa instalou (um proxy que inspeciona o tráfego), em vez
/// das raízes do Mozilla embutidas, o padrão. O projeto liga pela chave `system_roots` do
/// `.aylisproj`, lida na partida. Vale no Windows, no macOS e no Linux; no Android (o verificador
/// de lá exige o JNI) e no iOS não liga nada, e no navegador quem confere é ele.
pub fn set_system_roots(on: bool) {
    SYSTEM_ROOTS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// O TLS do HTTP vai pelas raízes do sistema ([`set_system_roots`]).
pub fn system_roots() -> bool {
    SYSTEM_ROOTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// O `User-Agent` de um app sem nome (sem projeto): `aylis/<versão>`.
pub const DEFAULT_USER_AGENT: &str = concat!("aylis/", env!("CARGO_PKG_VERSION"));

static USER_AGENT: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// O `User-Agent` que os pedidos HTTP do app mandam quando o pedido não traz um (o serviço HTTP
/// da plataforma e o `HttpClient`). A partida põe o nome e a versão do app (`MeuApp/1.2.0`, ou o
/// `publish.user_agent` do projeto); vazio volta ao [`DEFAULT_USER_AGENT`]. Quebras de linha
/// e caracteres de controle saem (não viram outro cabeçalho).
pub fn set_http_user_agent(agent: &str) {
    let clean: String = agent.trim().chars().filter(|c| !c.is_control()).collect();
    *USER_AGENT.write().unwrap_or_else(std::sync::PoisonError::into_inner) = clean;
}

/// O `User-Agent` valendo ([`set_http_user_agent`]).
pub fn http_user_agent() -> String {
    let agent = USER_AGENT.read().unwrap_or_else(std::sync::PoisonError::into_inner);
    if agent.is_empty() { DEFAULT_USER_AGENT.to_string() } else { agent.clone() }
}

impl Ui {
    /// Troca em execução o `User-Agent` dos pedidos HTTP do app ([`set_http_user_agent`]); pelo
    /// protocolo, o método `set_http_user_agent` do `HttpClient`.
    pub fn set_http_user_agent(&mut self, agent: &str) {
        set_http_user_agent(agent);
    }

    /// O `User-Agent` valendo ([`http_user_agent`]).
    pub fn http_user_agent(&self) -> String {
        http_user_agent()
    }
}

static APP_VERSION: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// A versão do app em execução (a do projeto embutido, já com a da tag do git ou do
/// `Cargo.toml` quando o projeto pede), posta na partida: o `Updater` compara com a publicada.
pub fn set_app_version(version: &str) {
    *APP_VERSION.write().unwrap_or_else(std::sync::PoisonError::into_inner) = version.trim().to_string();
}

/// A versão do app ([`set_app_version`]); vazia sem projeto.
pub fn app_version() -> String {
    APP_VERSION.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

static APP_USER_MODEL_ID: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// O AppUserModelID do app no Windows (`publish.windows.app_user_model_id`, posto na partida):
/// a plataforma põe no processo antes da primeira janela, e as notificações usam o mesmo. Vazio:
/// nenhum (o Windows deriva do executável). Nos outros sistemas, só guardado.
pub fn set_app_user_model_id(id: &str) {
    *APP_USER_MODEL_ID.write().unwrap_or_else(std::sync::PoisonError::into_inner) = id.trim().to_string();
}

/// O AppUserModelID do projeto ([`set_app_user_model_id`]), ou `None`.
pub fn app_user_model_id() -> Option<String> {
    let id = APP_USER_MODEL_ID.read().unwrap_or_else(std::sync::PoisonError::into_inner);
    (!id.is_empty()).then(|| id.clone())
}

// ---------------------------------------------------------------------------
// Documentos: o que o `DocViewer` não lê sozinho, convertido para PDF

/// A conversão de um documento para PDF, que roda fora da thread da tela: recebe os bytes e a
/// extensão (`docx`, sem o ponto) e devolve o PDF.
pub type PdfConversion = std::sync::Arc<dyn Fn(&[u8], &str) -> Result<Vec<u8>, String> + Send + Sync>;

/// Quem converte documentos para PDF (o Office ou o LibreOffice instalado, por exemplo): o
/// `DocViewer` com o provedor ligado mostra o PDF em vez do texto que ele mesmo extrai.
pub trait DocumentConverterProvider {
    /// As extensões que converte, em minúsculas e sem o ponto.
    fn extensions(&self) -> Vec<String>;
    /// A conversão, se o programa estiver instalado; `None`: o visualizador segue sozinho.
    fn pdf_conversion(&self) -> Option<PdfConversion>;
}

/// O esquema seguro (`https`/`wss`) sempre; o inseguro (`http`/`ws`) só para este computador
/// ou com `allow_insecure`.
pub fn check_scheme(url: &str, secure: &str, insecure: &str, allow_insecure: bool) -> Result<(), String> {
    let lower = url.trim().to_ascii_lowercase();
    let (scheme, rest) = lower.split_once("://").ok_or_else(|| format!("endereço sem esquema: '{url}'"))?;
    if scheme == secure {
        return Ok(());
    }
    if scheme != insecure {
        return Err(format!("esquema não aceito: '{scheme}' (use {secure}://)"));
    }
    if allow_insecure || is_loopback_host(url_host(rest)) {
        return Ok(());
    }
    Err(format!("{insecure}:// sem TLS só para este computador; use {secure}:// (ou ligue o allow_http/allow_insecure do componente)"))
}

/// O host de `rest` (o endereço sem o `esquema://`): sem usuário, porta e caminho.
pub fn url_host(rest: &str) -> &str {
    let rest = rest.split_once("://").map_or(rest, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    if let Some(v6) = host.strip_prefix('[') {
        return v6.split(']').next().unwrap_or_default();
    }
    host.split(':').next().unwrap_or_default()
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "::1") || host.starts_with("127.")
}

/// A resposta: o status, os cabeçalhos (nomes em minúsculas), o corpo e o endereço final
/// (depois dos redirecionamentos).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub url: String,
    /// Onde o corpo foi gravado, se o pedido tinha [`HttpRequest::save_to`] (o `body` fica vazio).
    pub file: Option<std::path::PathBuf>,
}

impl HttpResponse {
    /// Status 2xx.
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// O valor de um cabeçalho da resposta.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// O corpo como texto (UTF-8; o que não for vira `�`).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Onde a resposta volta, de qualquer thread (o componente leva para a thread da tela).
pub type HttpDone = Box<dyn FnOnce(Result<HttpResponse, String>) + Send>;

/// Quem faz os pedidos HTTP (o `ureq` no desktop e no celular, o `fetch` no navegador). Erro
/// é só falha de transporte (endereço, TLS, prazo, limite); um 404 é resposta. O provedor
/// respeita o [`HttpRequest::proxy`] e chama o [`HttpRequest::on_progress`] quando sabe; um
/// que não sabe ignora os dois.
pub trait HttpProvider {
    /// Manda `request` sem travar a tela; `done` recebe a resposta, uma vez só.
    fn send(&self, request: HttpRequest, done: HttpDone);

    /// Abre uma resposta que não acaba (os eventos do `EventStreamClient`) e entrega o corpo em
    /// pedaços, à medida que chega. Aqui o `timeout_ms` é só o prazo até os cabeçalhos da
    /// resposta, e `idle_ms` (0: sem limite), o maior silêncio depois deles. Soltar o que volta
    /// encerra a conexão. Um provedor que não sabe fazer isso fica com este padrão, que recusa.
    fn stream(&self, request: HttpRequest, idle_ms: u32, mut events: HttpStreamEvents) -> Option<Box<dyn HttpStream>> {
        let _ = (request, idle_ms);
        events(HttpStreamEvent::Closed { reason: "o provedor HTTP não lê respostas aos poucos".into() });
        None
    }
}

/// O que acontece numa resposta lida aos poucos ([`HttpProvider::stream`]).
#[derive(Clone, Debug, PartialEq)]
pub enum HttpStreamEvent {
    /// Chegaram o status e os cabeçalhos (nomes em minúsculas).
    Open { status: u16, headers: Vec<(String, String)> },
    Data(Vec<u8>),
    /// Acabou: vazio quando o servidor encerrou, ou a falha. É sempre o último.
    Closed { reason: String },
}

/// Onde a resposta chega, de qualquer thread; `false` pede para encerrar.
pub type HttpStreamEvents = Box<dyn FnMut(HttpStreamEvent) -> bool + Send>;

/// Uma resposta aberta por [`HttpProvider::stream`]: soltar encerra a conexão.
pub trait HttpStream {}

/// Um pedido de conexão WebSocket.
#[derive(Clone, Debug, PartialEq)]
pub struct WebSocketRequest {
    pub url: String,
    /// Os subprotocolos oferecidos (`Sec-WebSocket-Protocol`).
    pub protocols: Vec<String>,
    /// Cabeçalhos do pedido de abertura (no navegador não valem: o `WebSocket` não deixa).
    pub headers: Vec<(String, String)>,
    /// O prazo para abrir, em milissegundos; 0: sem prazo.
    pub connect_timeout_ms: u32,
    /// A maior mensagem aceita, em bytes (acima disso, a conexão fecha com 1009).
    pub max_message_bytes: u64,
    /// Aceita `ws://` (sem TLS) para fora deste computador.
    pub allow_insecure: bool,
}

impl Default for WebSocketRequest {
    fn default() -> Self {
        Self { url: String::new(), protocols: Vec::new(), headers: Vec::new(), connect_timeout_ms: 10_000, max_message_bytes: HTTP_MAX_RESPONSE, allow_insecure: false }
    }
}

impl WebSocketRequest {
    pub fn check_url(&self) -> Result<(), String> {
        check_scheme(&self.url, "wss", "ws", self.allow_insecure)
    }

    /// O limite das mensagens valendo (0 vira o padrão).
    pub fn message_limit(&self) -> u64 {
        if self.max_message_bytes == 0 { HTTP_MAX_RESPONSE } else { self.max_message_bytes }
    }
}

/// O que acontece numa conexão WebSocket.
#[derive(Clone, Debug, PartialEq)]
pub enum WebSocketEvent {
    /// Abriu (com o subprotocolo que o servidor escolheu, vazio se nenhum).
    Open { protocol: String },
    Text(String),
    Binary(Vec<u8>),
    /// Uma falha (não abriu, caiu); o `Closed` vem depois.
    Error(String),
    /// Fechou (o código e o motivo; 1006 quando caiu sem o fechamento do protocolo). É sempre
    /// o último evento da conexão.
    Closed { code: u16, reason: String },
}

/// Onde os eventos chegam, de qualquer thread.
pub type WebSocketEvents = Box<dyn FnMut(WebSocketEvent) + Send>;

/// Uma conexão aberta por um [`WebSocketProvider`]: mandar e fechar, da thread da tela.
pub trait WebSocketConnection {
    fn send_text(&mut self, text: &str) -> Result<(), String>;
    fn send_binary(&mut self, data: &[u8]) -> Result<(), String>;
    /// Fecha (o `Closed` chega pelos eventos).
    fn close(&mut self, code: u16, reason: &str);
}

/// Quem abre conexões WebSocket (o `tungstenite` no desktop e no celular, o `WebSocket` do
/// navegador na web).
pub trait WebSocketProvider {
    /// Começa a abrir (sem travar): o `Open`, ou o `Error` e o `Closed`, chegam por `events`.
    fn connect(&self, request: WebSocketRequest, events: WebSocketEvents) -> Box<dyn WebSocketConnection>;
}
