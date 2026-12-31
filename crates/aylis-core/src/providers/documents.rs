//! Os documentos que o `DocViewer` mostra: três contratos, um por tipo de documento, e o
//! modelo neutro de cada um (decidido em 09/12: o visualizador é só a vista, e quem lê o
//! arquivo é um provedor trocável). Os contratos cabem nos motores do mercado:
//!
//! - [`PagedDocumentProvider`]: páginas prontas (PDF). O documento aberto mede as páginas,
//!   rasteriza uma página numa escala e dá o texto com a caixa de cada letra (a seleção e a
//!   busca). Serve a um motor que responde na hora (hayro no navegador) e a um que responde
//!   depois, de outra thread ou de uma promessa (hayro numa thread, PDFium, MuPDF, PDF.js):
//!   o que não vem na hora chega por [`PagedEvent`].
//! - [`SpreadsheetProvider`]: abas com células (o texto como a planilha mostra, o tipo do
//!   valor e o estilo), as mescladas e as larguras e alturas quando o motor sabe (calamine,
//!   umya-spreadsheet, spreadsheet-ods).
//! - [`TextDocumentProvider`]: parágrafos com trechos formatados, títulos e tabelas (o leitor
//!   próprio de DOCX/ODT, docx-rs).
//!
//! O provedor ligado no componente vale; sem ele, o padrão de `Services` (o `aylis-providers`
//! põe os dele ao registrar). O [`DocumentConverterProvider`](super::DocumentConverterProvider)
//! continua: o PDF que ele gera é aberto pelo provedor paginado.

use std::sync::Arc;

use crate::{Color, RectF};

/// Por que um documento não abriu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocumentFailure {
    /// O arquivo não é o formato que diz ser ou está estragado.
    #[default]
    Corrupt,
    /// O documento é cifrado (pede senha).
    Password,
    /// Passa do limite de tamanho (o descompactado de um ZIP, uma bomba).
    TooBig,
    /// O leitor deste formato ficou fora do app.
    Missing,
}

/// A falha de um leitor: o tipo (o componente traduz a mensagem) e o detalhe do motor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentError {
    pub kind: DocumentFailure,
    pub detail: String,
}

impl DocumentError {
    pub fn corrupt(detail: impl Into<String>) -> Self {
        Self { kind: DocumentFailure::Corrupt, detail: detail.into() }
    }

    pub fn password(detail: impl Into<String>) -> Self {
        Self { kind: DocumentFailure::Password, detail: detail.into() }
    }

    pub fn missing(detail: impl Into<String>) -> Self {
        Self { kind: DocumentFailure::Missing, detail: detail.into() }
    }

    pub fn too_big() -> Self {
        Self { kind: DocumentFailure::TooBig, detail: "documento grande demais ou corrompido".into() }
    }
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

// ---------------------------------------------------------------------------
// Paginado (PDF)

/// Um caractere do texto da página: o texto (um glifo pode valer mais de uma letra, como a
/// ligadura "fi") e a caixa dele, em pontos, com a origem no canto de cima à esquerda.
#[derive(Clone, Debug, PartialEq)]
pub struct PageChar {
    pub text: String,
    pub rect: RectF,
}

/// Uma página rasterizada: a página (a partir de 0), a escala pedida (pixels por ponto) e a
/// imagem RGBA (não pré-multiplicada), `width` × `height`. A imagem pode sair menor que a
/// escala pedida (o limite de pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct RasterPage {
    pub page: usize,
    pub scale: f32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// O que um documento paginado entrega depois (de outra thread ou de uma promessa).
#[derive(Clone, Debug, PartialEq)]
pub enum PagedEvent {
    /// Terminou de abrir: o tamanho de cada página, em pontos.
    Opened(Vec<(f32, f32)>),
    /// Não abriu (o documento fica sem páginas).
    Failed(DocumentError),
    /// Uma página pedida em [`PagedDocument::request_page`] ficou pronta.
    Page(RasterPage),
    /// O texto de uma página pedido em [`PagedDocument::page_text`].
    Text(usize, Vec<PageChar>),
}

/// Onde os [`PagedEvent`] chegam, de qualquer thread (o componente leva para a da tela).
pub type PagedEvents = Arc<dyn Fn(PagedEvent) + Send + Sync>;

/// O que o componente pede ao abrir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagedOptions {
    /// A maior página rasterizada, em pixels; acima disso a escala diminui.
    pub max_pixels: f32,
}

impl Default for PagedOptions {
    fn default() -> Self {
        Self { max_pixels: 64_000_000.0 }
    }
}

/// Um documento paginado aberto. Fica com o componente, na thread da tela; o trabalho
/// demorado (rasterizar) é do motor, na thread ou na promessa dele.
pub trait PagedDocument: Send {
    /// O tamanho de cada página, em pontos (1/72 de polegada); `None` enquanto o motor ainda
    /// abre (o [`PagedEvent::Opened`] chega depois).
    fn page_sizes(&self) -> Option<&[(f32, f32)]>;
    /// Pede a página `page` com `scale` pixels por ponto. Pronta na hora, volta aqui; senão
    /// chega no [`PagedEvent::Page`].
    fn request_page(&self, page: usize, scale: f32) -> Option<RasterPage>;
    /// O texto da página `page`, na ordem de leitura. Pronto na hora, volta aqui; senão chega
    /// no [`PagedEvent::Text`] (e a seleção fica sem as letras até lá).
    fn page_text(&self, page: usize) -> Option<Vec<PageChar>>;
}

/// Abre um documento (os bytes, sem o ponto da extensão já conferida): roda fora da thread da
/// tela quando o componente lê em segundo plano.
pub type PagedOpener = Arc<dyn Fn(Arc<Vec<u8>>, &PagedOptions, PagedEvents) -> Result<Box<dyn PagedDocument>, DocumentError> + Send + Sync>;

/// Quem abre documentos paginados (o PDF).
pub trait PagedDocumentProvider {
    /// As extensões que abre, em minúsculas e sem o ponto (`pdf`).
    fn extensions(&self) -> Vec<String>;
    /// Quem abre (vai para outra thread).
    fn opener(&self) -> PagedOpener;
}

/// Junta os caracteres `chars` num texto: quebra de linha quando a linha muda, espaço quando
/// há um vão entre as letras sem um espaço no documento. Vale para qualquer motor.
pub fn join_page_text(chars: &[PageChar]) -> String {
    let mut out = String::new();
    let mut last: Option<&PageChar> = None;
    for c in chars {
        if let Some(p) = last {
            let height = p.rect.height.max(c.rect.height).max(0.1);
            let same_line = (p.rect.y + p.rect.height / 2.0 - (c.rect.y + c.rect.height / 2.0)).abs() < height * 0.5;
            let spaced = out.ends_with(char::is_whitespace) || c.text.starts_with(char::is_whitespace);
            if !same_line {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push('\n');
            } else if !spaced && c.rect.x - p.rect.right() > height * 0.15 {
                out.push(' ');
            }
        }
        out.push_str(&c.text);
        last = Some(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Formatação de texto (a fonte de uma célula ou de um trecho)

/// A fonte de uma célula ou de um trecho de texto; o que o documento não diz fica com o
/// padrão do componente (`None`, `false`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunFormat {
    /// O nome da fonte, como está no documento (o componente usa se o sistema tiver).
    pub name: Option<String>,
    /// Em pontos.
    pub size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Sem cor: a do tema.
    pub color: Option<Color>,
}

impl RunFormat {
    /// Sem nada além do padrão.
    pub fn is_plain(&self) -> bool {
        *self == RunFormat::default()
    }
}

// ---------------------------------------------------------------------------
// Planilhas

/// O tipo do valor de uma célula (o alinhamento "geral" põe números e datas à direita).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellKind {
    #[default]
    Empty,
    Text,
    Number,
    Bool,
    Date,
    Error,
}

/// Uma célula: o texto como a planilha mostra, o tipo do valor e o estilo (índice em
/// [`Workbook::styles`]; 0: o padrão).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetCell {
    pub text: String,
    pub kind: CellKind,
    pub style: u32,
}

impl SheetCell {
    /// Uma célula de texto sem estilo.
    pub fn text(text: impl Into<String>) -> Self {
        let text = text.into();
        let kind = if text.is_empty() { CellKind::Empty } else { CellKind::Text };
        Self { text, kind, style: 0 }
    }
}

/// O alinhamento horizontal de uma célula.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellHAlign {
    /// O da planilha: textos à esquerda, números e datas à direita, o resto no centro.
    #[default]
    General,
    Left,
    Center,
    Right,
    Justify,
}

/// O alinhamento vertical de uma célula (o padrão das planilhas é embaixo).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellVAlign {
    Top,
    Center,
    #[default]
    Bottom,
}

/// O traço de uma borda.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderLine {
    #[default]
    Thin,
    Medium,
    Thick,
    Double,
    Dashed,
    Dotted,
    Hair,
}

impl BorderLine {
    /// A espessura em pixels no zoom 1.
    pub fn width(self) -> f32 {
        match self {
            BorderLine::Hair => 0.5,
            BorderLine::Thin | BorderLine::Dashed | BorderLine::Dotted => 1.0,
            BorderLine::Medium => 2.0,
            BorderLine::Thick | BorderLine::Double => 3.0,
        }
    }
}

/// Uma borda: o traço e a cor (sem cor: a do texto do tema).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellBorder {
    pub line: BorderLine,
    pub color: Option<Color>,
}

/// As bordas de uma célula (`None`: sem borda própria; a grade da vista continua).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellBorders {
    pub left: Option<CellBorder>,
    pub right: Option<CellBorder>,
    pub top: Option<CellBorder>,
    pub bottom: Option<CellBorder>,
}

/// O estilo de uma célula.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellStyle {
    pub font: RunFormat,
    /// O fundo (sem: o do tema).
    pub fill: Option<Color>,
    pub borders: CellBorders,
    pub h_align: CellHAlign,
    pub v_align: CellVAlign,
    /// Quebra o texto em linhas dentro da célula.
    pub wrap: bool,
}

/// Um retângulo de células (inclusivo), como o de uma mesclada.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellRange {
    pub first_row: usize,
    pub first_col: usize,
    pub last_row: usize,
    pub last_col: usize,
}

impl CellRange {
    pub fn new(first_row: usize, first_col: usize, last_row: usize, last_col: usize) -> Self {
        Self { first_row: first_row.min(last_row), first_col: first_col.min(last_col), last_row: first_row.max(last_row), last_col: first_col.max(last_col) }
    }

    pub fn contains(&self, row: usize, col: usize) -> bool {
        (self.first_row..=self.last_row).contains(&row) && (self.first_col..=self.last_col).contains(&col)
    }

    pub fn rows(&self) -> usize {
        self.last_row - self.first_row + 1
    }

    pub fn cols(&self) -> usize {
        self.last_col - self.first_col + 1
    }
}

/// Uma aba: as células nas posições da planilha (a linha 0 é a 1, a coluna 0 é a A), as
/// mescladas e, quando o motor sabe, a largura das colunas e a altura das linhas em pixels no
/// zoom 1 (`None`: o componente mede).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<SheetCell>>,
    pub merged: Vec<CellRange>,
    pub column_widths: Vec<Option<f32>>,
    pub row_heights: Vec<Option<f32>>,
}

impl Sheet {
    /// Uma aba de textos (o CSV), sem estilo.
    pub fn from_text(name: impl Into<String>, rows: Vec<Vec<String>>) -> Self {
        Self { name: name.into(), rows: rows.into_iter().map(|r| r.into_iter().map(SheetCell::text).collect()).collect(), ..Default::default() }
    }

    pub fn cell(&self, row: usize, col: usize) -> Option<&SheetCell> {
        self.rows.get(row)?.get(col)
    }

    /// O texto da célula (vazio fora dela).
    pub fn text(&self, row: usize, col: usize) -> &str {
        self.cell(row, col).map_or("", |c| c.text.as_str())
    }

    /// Quantas colunas (a linha mais comprida e as mescladas).
    pub fn columns(&self) -> usize {
        let cells = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        self.merged.iter().map(|m| m.last_col + 1).max().unwrap_or(0).max(cells)
    }

    /// A mesclada que cobre a célula, se houver.
    pub fn merge_at(&self, row: usize, col: usize) -> Option<&CellRange> {
        self.merged.iter().find(|m| m.contains(row, col))
    }
}

/// Uma planilha inteira: as abas e os estilos (o índice 0 é o padrão).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    pub styles: Vec<CellStyle>,
}

static PLAIN: std::sync::OnceLock<CellStyle> = std::sync::OnceLock::new();

impl Workbook {
    /// O estilo de índice `index` (o padrão quando não há).
    pub fn style(&self, index: u32) -> &CellStyle {
        self.styles.get(index as usize).unwrap_or_else(|| PLAIN.get_or_init(CellStyle::default))
    }
}

/// Lê uma planilha: os bytes, a extensão (sem o ponto) e o maior conteúdo descompactado
/// aceito, em bytes. Roda fora da thread da tela.
pub type SheetReader = Arc<dyn Fn(&[u8], &str, usize) -> Result<Workbook, DocumentError> + Send + Sync>;

/// Quem lê planilhas.
pub trait SpreadsheetProvider {
    /// As extensões que lê, em minúsculas e sem o ponto (`xlsx`, `ods`, `csv`...).
    fn extensions(&self) -> Vec<String>;
    fn sheet_reader(&self) -> SheetReader;
}

// ---------------------------------------------------------------------------
// Textos

/// Um trecho de texto com a mesma formatação.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub format: RunFormat,
}

/// Um parágrafo: os trechos e o nível de título (0: texto; 1: o maior título).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paragraph {
    pub runs: Vec<TextRun>,
    pub level: u8,
}

impl Paragraph {
    /// Um parágrafo de um trecho só, sem formatação.
    pub fn plain(text: impl Into<String>, level: u8) -> Self {
        Self { runs: vec![TextRun { text: text.into(), format: RunFormat::default() }], level }
    }

    /// O texto do parágrafo (os trechos juntos).
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

/// Uma célula de tabela: os parágrafos dela.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableCell {
    pub paragraphs: Vec<Paragraph>,
}

impl TableCell {
    /// O texto da célula (os parágrafos separados por quebra de linha; os vazios do começo não
    /// contam).
    pub fn text(&self) -> String {
        let mut out = String::new();
        for p in &self.paragraphs {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&p.text());
        }
        out
    }
}

/// Um bloco do texto.
#[derive(Clone, Debug, PartialEq)]
pub enum TextBlock {
    Paragraph(Paragraph),
    /// Linhas de células.
    Table(Vec<Vec<TableCell>>),
}

/// Um texto (DOCX, ODT...): os blocos em ordem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextDocument {
    pub blocks: Vec<TextBlock>,
}

/// Lê um texto: os bytes, a extensão (sem o ponto) e o maior conteúdo descompactado aceito,
/// em bytes. Roda fora da thread da tela.
pub type TextReader = Arc<dyn Fn(&[u8], &str, usize) -> Result<TextDocument, DocumentError> + Send + Sync>;

/// Quem lê textos.
pub trait TextDocumentProvider {
    /// As extensões que lê, em minúsculas e sem o ponto (`docx`, `odt`).
    fn extensions(&self) -> Vec<String>;
    fn text_reader(&self) -> TextReader;
}
