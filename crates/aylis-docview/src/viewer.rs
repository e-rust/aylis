//! O componente [`DocViewer`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};

use aylis_core::providers::{
    CellHAlign, CellKind, CellRange, CellStyle, CellVAlign, DocumentError, DocumentFailure, PageChar, PagedDocument, PagedEvent, PagedEvents,
    PagedOpener, PagedOptions, PdfConversion, Provided, Sheet, SheetReader, TextBlock, TextDocument, TextReader, Workbook,
};
use aylis_core::{
    Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, FontWeight, GestureEvent, Image, KeyEvent, MethodInfo,
    PaintCtx, PointF, PointerButton, PointerEvent, PropKind, PropValue, RectF, Stroke, TextAlign, TextStyle, Ui, WheelEvent, properties,
};

mod select;
use select::Mark;

const GAP: f32 = 12.0;
const ROW: f32 = 26.0;
const HEADER: f32 = 24.0;
const ROW_NUMBERS: f32 = 48.0;
const TABS: f32 = 30.0;

/// O padrão do maior texto descompactado de um DOCX ou ODT (o `max_document_size` em 0).
pub const MAX_DOCUMENT: usize = 64 * 1024 * 1024;
/// O padrão do maior conteúdo descompactado de uma planilha.
pub const MAX_SHEETS: usize = 256 * 1024 * 1024;

/// Por que o documento não abriu (o `error_kind` do [`DocViewer`], lido no `on_error`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocErrorKind {
    /// Sem erro (o documento abriu, ou nada foi pedido).
    #[default]
    None,
    /// O arquivo não existe (nem no disco, nem nos do app).
    NotFound,
    /// O sistema negou a leitura.
    Permission,
    /// A extensão não é um formato que o visualizador (ou o provedor ligado) lê.
    Unsupported,
    /// O arquivo existe, mas não é o formato que diz ser, está estragado ou passa do limite.
    Corrupt,
    /// O PDF é cifrado (pede senha).
    Password,
}

impl aylis_core::prop::PropEnum for DocErrorKind {
    const NAMES: &'static [&'static str] = &["none", "not_found", "permission", "unsupported", "corrupt", "password"];

    fn from_index(index: usize) -> Option<Self> {
        use DocErrorKind::*;
        [None, NotFound, Permission, Unsupported, Corrupt, Password].get(index).copied()
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl DocErrorKind {
    /// A mensagem para o usuário, no idioma do app e sem o caminho do arquivo.
    pub fn message(self) -> String {
        aylis_core::messages::t(match self {
            DocErrorKind::None => "",
            DocErrorKind::NotFound => "O arquivo não foi encontrado.",
            DocErrorKind::Permission => "Sem permissão para abrir o arquivo.",
            DocErrorKind::Unsupported => "Formato de documento não suportado.",
            DocErrorKind::Corrupt => "O arquivo está corrompido ou não pôde ser lido.",
            DocErrorKind::Password => "O documento está protegido por senha.",
        })
    }

    /// O tipo da falha de leitura do disco.
    fn of_io(error: &std::io::Error) -> DocErrorKind {
        match error.kind() {
            std::io::ErrorKind::NotFound => DocErrorKind::NotFound,
            std::io::ErrorKind::PermissionDenied => DocErrorKind::Permission,
            _ => DocErrorKind::Corrupt,
        }
    }

    /// O tipo da falha de um provedor (o que passa do limite também é arquivo que não abre).
    fn of_reader(error: &DocumentError) -> DocErrorKind {
        match error.kind {
            DocumentFailure::Password => DocErrorKind::Password,
            DocumentFailure::Missing => DocErrorKind::Unsupported,
            DocumentFailure::Corrupt | DocumentFailure::TooBig => DocErrorKind::Corrupt,
        }
    }
}

/// Lê o arquivo do app ou do disco; a falha vem com o tipo.
fn read_file(packed: Option<Vec<u8>>, path: &str) -> Result<Vec<u8>, DocErrorKind> {
    match packed {
        Some(bytes) => Ok(bytes),
        None => std::fs::read(path).map_err(|e| DocErrorKind::of_io(&e)),
    }
}

/// O que está aberto.
enum Doc {
    None,
    /// Lendo numa thread (PDF, planilha ou texto grande não congela a tela).
    Loading,
    /// O provedor paginado ainda abre (o `Opened` chega pelos eventos).
    Opening(Box<dyn PagedDocument>),
    Error(DocErrorKind),
    Pdf { sizes: Vec<(f32, f32)>, doc: Box<dyn PagedDocument> },
    Sheets(Workbook),
    Text(TextDocument),
}

/// Visualizador de documentos: PDF, planilhas (XLSX, XLS, ODS, CSV) e textos (DOCX, ODT).
/// Quem lê cada formato é um provedor (`paged_provider`, `sheet_provider`, `text_provider`);
/// sem ele ligado, os padrões do Aylis (o `HayroPdf`, o `CalamineSheets` e o `OfficeText` do
/// `aylis-providers`). Roda/dedo rolam; Ctrl+roda e a pinça dão zoom. O arquivo é lido fora da
/// thread da tela (com o `async_load`, ligado por padrão): o `on_load` avisa quando ele abriu,
/// e o `on_error` traz a falha.
pub struct DocViewer {
    pub base: ControlBase,
    /// Arquivo do aplicativo (`assets/docs/manual.pdf`) ou caminho no disco.
    pub file: String,
    /// 1 = a página na largura do controle (PDF) ou o tamanho normal (planilha, texto).
    pub zoom: f32,
    /// A planilha mostrada (das abas de baixo).
    pub sheet: i64,
    /// O maior conteúdo descompactado aceito, em MB (0: o padrão, 64 para textos e 256 para
    /// planilhas). Arquivos de fora podem ser bombas de ZIP.
    pub max_document_size: i64,
    /// A maior página de PDF rasterizada, em megapixels; acima disso a página sai menos nítida.
    pub max_pixels: i64,
    /// Lê e mede o documento numa thread (ligado): a tela não para num arquivo grande, e o fim
    /// chega no `on_load` (ou no `on_error`). Desligado, o `load` lê na hora, na thread da tela.
    /// Na web, sem threads, lê na thread da tela de qualquer jeito.
    pub async_load: bool,
    /// O número da página e o total no canto (PDF), ligado por padrão.
    pub page_indicator: bool,
    /// Quem converte para PDF o que o visualizador não lê sozinho (um provedor de documentos,
    /// como o `OfficeConverter`: o Office ou o LibreOffice instalado). Sem ele, ou sem o
    /// programa, os textos e as planilhas são lidos pelos provedores deles.
    pub provider: Option<ComponentId>,
    /// Quem abre os documentos paginados (o PDF); sem ele, o padrão (o `HayroPdf`).
    pub paged_provider: Option<ComponentId>,
    /// Quem lê as planilhas; sem ele, o padrão (o `CalamineSheets`).
    pub sheet_provider: Option<ComponentId>,
    /// Quem lê os textos (DOCX, ODT); sem ele, o padrão (o `OfficeText`).
    pub text_provider: Option<ComponentId>,
    /// Por que o último arquivo não abriu (`none` quando abriu): o `on_error` lê daqui.
    pub error_kind: DocErrorKind,
    /// A página e o zoom do último aviso (`on_page_change`, `on_zoom_change`).
    notified: (usize, f32),
    doc: Doc,
    /// A contagem de páginas do documento sendo lido: o [`page_count`](Self::page_count) espera
    /// por ela.
    pending: Option<Arc<PendingCount>>,
    /// Sobe a cada arquivo aberto: o que o provedor manda de um documento anterior não vale.
    generation: u64,
    loaded: String,
    scroll: PointF,
    /// PDF: páginas prontas por (página, escala) e as já pedidas.
    pages: RefCell<HashMap<(usize, u32), Image>>,
    asked: RefCell<HashSet<(usize, u32)>>,
    /// Da última pintura: as abas das planilhas, o tamanho do conteúdo e a geometria da
    /// planilha mostrada.
    tabs: RefCell<Vec<(RectF, usize)>>,
    content: std::cell::Cell<(f32, f32)>,
    layout: RefCell<SheetLayout>,
    text_layout: RefCell<(f32, Vec<Line>)>,
    /// A seleção: a ponta onde começou e a que se move (`None`: nada selecionado).
    selection: Option<(Mark, Mark)>,
    /// O botão está apertado e o arrasto estende a seleção.
    selecting: bool,
    /// PDF: o texto de cada página, pedido ao provedor só quando a seleção precisa.
    pdf_text: RefCell<HashMap<usize, Vec<PageChar>>>,
    /// Texto: onde fica cada caractere das linhas já pintadas, (byte, x), para o clique.
    char_x: RefCell<HashMap<usize, Vec<(usize, f32)>>>,
    /// O menu de contexto (Copiar, Selecionar tudo), refeito a cada abertura.
    menu: Option<ComponentId>,
}

/// A geometria da planilha mostrada, no zoom 1: a largura de cada coluna (a do arquivo ou a
/// medida pelo texto) e, quando o arquivo dá a altura de alguma linha, o topo de cada uma.
#[derive(Default)]
struct SheetLayout {
    sheet: usize,
    ready: bool,
    cols: Vec<f32>,
    /// O topo de cada linha e o fim da última (vazio: todas com [`ROW`]).
    tops: Vec<f32>,
    rows: usize,
}

impl SheetLayout {
    fn top(&self, row: usize) -> f32 {
        if self.tops.is_empty() { row as f32 * ROW } else { self.tops[row.min(self.tops.len() - 1)] }
    }

    fn height(&self, row: usize) -> f32 {
        self.top(row + 1) - self.top(row)
    }

    /// A linha na altura `y` (do topo das linhas, no zoom 1).
    fn row_at(&self, y: f32) -> usize {
        let row = if self.tops.is_empty() { (y / ROW).floor().max(0.0) as usize } else { self.tops.partition_point(|&t| t <= y).saturating_sub(1) };
        row.min(self.rows.saturating_sub(1))
    }

    fn total(&self) -> f32 {
        self.top(self.rows)
    }
}

/// Uma linha já quebrada do texto (ou uma linha de tabela).
#[derive(Clone)]
enum Line {
    /// `cont`: a linha continua o parágrafo da anterior (a cópia junta com espaço). `from`: o
    /// bloco e o byte do texto dele onde a linha começa (a cópia em HTML lê a formatação de lá).
    Text { text: String, size: f32, bold: bool, y: f32, cont: bool, from: (usize, usize) },
    /// `from`: o bloco e a linha da tabela.
    Row { cells: Vec<String>, y: f32, height: f32, first: bool, from: (usize, usize) },
}

impl Default for DocViewer {
    fn default() -> Self {
        let mut base = ControlBase::new(480.0, 600.0);
        base.set_can_focus(true).set_clip_children(true);
        Self {
            base,
            file: String::new(),
            zoom: 1.0,
            sheet: 0,
            max_document_size: 0,
            max_pixels: 64,
            async_load: true,
            page_indicator: true,
            provider: None,
            paged_provider: None,
            sheet_provider: None,
            text_provider: None,
            error_kind: DocErrorKind::None,
            notified: (0, 1.0),
            doc: Doc::None,
            pending: None,
            generation: 0,
            loaded: String::new(),
            scroll: PointF::ZERO,
            pages: RefCell::default(),
            asked: RefCell::default(),
            tabs: RefCell::default(),
            content: std::cell::Cell::new((0.0, 0.0)),
            layout: RefCell::default(),
            text_layout: RefCell::default(),
            selection: None,
            selecting: false,
            pdf_text: RefCell::default(),
            char_x: RefCell::default(),
            menu: None,
        }
    }
}

/// A contagem de páginas de um documento lido em outra thread, entregue direto a quem espera (o
/// fim que vai pela fila da tela não serviria: o `page_count` roda na thread da tela).
#[derive(Default)]
struct PendingCount {
    count: Mutex<Option<usize>>,
    ready: Condvar,
}

impl PendingCount {
    /// Entrega a contagem (a primeira vale).
    fn set(&self, n: usize) {
        let mut count = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if count.is_none() {
            *count = Some(n);
            self.ready.notify_all();
        }
    }

    fn get(&self) -> Option<usize> {
        *self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn wait(&self) -> usize {
        let mut count = self.count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(n) = *count {
                return n;
            }
            count = self.ready.wait(count).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// Solta quem espera a contagem quando a leitura não chega ao fim (a thread caiu num pânico ou
/// nem começou): 0 páginas, em vez de esperar para sempre.
struct CountGuard(Option<Arc<PendingCount>>);

impl CountGuard {
    fn set(&mut self, n: usize) {
        if let Some(p) = self.0.take() {
            p.set(n);
        }
    }
}

impl Drop for CountGuard {
    fn drop(&mut self) {
        self.set(0);
    }
}

/// Quem lê o arquivo, escolhido pela extensão (na thread da tela, antes de ler).
#[derive(Clone)]
enum Route {
    Paged(PagedOpener),
    Sheets(SheetReader),
    Text(TextReader),
}

/// O que vai para a thread que lê: a conversão (com quem abre o PDF dela), quem lê o formato e
/// os limites.
struct Plan {
    convert: Option<(PdfConversion, PagedOpener)>,
    route: Option<Route>,
    max_sheets: usize,
    max_text: usize,
    options: PagedOptions,
    events: PagedEvents,
}

/// O documento paginado aberto: com as páginas medidas, ou ainda abrindo.
fn paged_doc(doc: Box<dyn PagedDocument>) -> Doc {
    match doc.page_sizes().map(<[(f32, f32)]>::to_vec) {
        Some(sizes) => Doc::Pdf { sizes, doc },
        None => Doc::Opening(doc),
    }
}

/// Lê o arquivo (fora da tela): pelo conversor, quando ele cobre a extensão (e, se a conversão
/// falha, pelo provedor do formato); senão, pelo provedor do formato.
fn read_document(bytes: Vec<u8>, ext: &str, plan: &Plan) -> Doc {
    if let Some((convert, open)) = &plan.convert {
        if let Ok(pdf) = convert(&bytes, ext) {
            if let Ok(doc) = open(Arc::new(pdf), &plan.options, plan.events.clone()) {
                return paged_doc(doc);
            }
        }
    }
    let error = |e: DocumentError| Doc::Error(DocErrorKind::of_reader(&e));
    match &plan.route {
        Some(Route::Paged(open)) => open(Arc::new(bytes), &plan.options, plan.events.clone()).map_or_else(error, paged_doc),
        Some(Route::Sheets(read)) => read(&bytes, ext, plan.max_sheets).map_or_else(error, Doc::Sheets),
        Some(Route::Text(read)) => read(&bytes, ext, plan.max_text).map_or_else(error, Doc::Text),
        None => Doc::Error(DocErrorKind::Unsupported),
    }
}

fn extension(file: &str) -> String {
    std::path::Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase()
}

fn covers(extensions: &[String], ext: &str) -> bool {
    extensions.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// Quem lê a extensão `ext`: o provedor ligado de cada tipo (o paginado, o de planilhas, o de
/// textos), ou o padrão de `Services` quando nada está ligado.
fn route_for(ui: &Ui, ext: &str, (paged, sheets, text): (Option<ComponentId>, Option<ComponentId>, Option<ComponentId>)) -> Option<Route> {
    let services = ui.services();
    let opener = |p: &dyn aylis_core::providers::PagedDocumentProvider| covers(&p.extensions(), ext).then(|| Route::Paged(p.opener()));
    let paged = match paged.and_then(|p| ui.provided(p)) {
        Some(Provided::PagedDocument(p)) => opener(p),
        _ => services.paged_document.as_deref().and_then(opener),
    };
    let reader = |p: &dyn aylis_core::providers::SpreadsheetProvider| covers(&p.extensions(), ext).then(|| Route::Sheets(p.sheet_reader()));
    let sheets = || match sheets.and_then(|p| ui.provided(p)) {
        Some(Provided::Spreadsheet(p)) => reader(p),
        _ => services.spreadsheet.as_deref().and_then(reader),
    };
    let texts = |p: &dyn aylis_core::providers::TextDocumentProvider| covers(&p.extensions(), ext).then(|| Route::Text(p.text_reader()));
    let text = || match text.and_then(|p| ui.provided(p)) {
        Some(Provided::TextDocument(p)) => texts(p),
        _ => services.text_document.as_deref().and_then(texts),
    };
    paged.or_else(sheets).or_else(text)
}

/// Quem abre o PDF (o que o conversor gera).
fn pdf_opener(ui: &Ui, paged: Option<ComponentId>) -> Option<PagedOpener> {
    match route_for(ui, "pdf", (paged, None, None)) {
        Some(Route::Paged(open)) => Some(open),
        _ => None,
    }
}

/// O texto da planilha à vista no alinhamento "geral": números e datas à direita (um texto só
/// de algarismos, como no CSV, também), verdadeiro/falso e erros no centro.
fn general_align(kind: CellKind, text: &str) -> TextAlign {
    match kind {
        CellKind::Number | CellKind::Date => TextAlign::Trailing,
        CellKind::Bool | CellKind::Error => TextAlign::Center,
        _ if !text.is_empty() && text.replace(['.', ',', '-'], "").chars().all(|ch| ch.is_ascii_digit()) => TextAlign::Trailing,
        _ => TextAlign::Leading,
    }
}

/// A luminância relativa (0 escuro, 1 claro).
fn luminance(c: Color) -> f32 {
    (0.2126 * f32::from(c.r) + 0.7152 * f32::from(c.g) + 0.0722 * f32::from(c.b)) / 255.0
}

/// Das duas cores do tema, a que mais aparece sobre `fill` (o texto sem cor própria numa célula
/// com fundo próprio).
fn readable_on(fill: Color, a: Color, b: Color) -> Color {
    let l = luminance(fill);
    if (luminance(a) - l).abs() >= (luminance(b) - l).abs() { a } else { b }
}

/// As linhas da aba (as das células e as cobertas por mescladas).
fn sheet_rows(sheet: &Sheet) -> usize {
    sheet.merged.iter().map(|m| m.last_row + 1).max().unwrap_or(0).max(sheet.rows.len())
}

impl DocViewer {
    pub fn new(file: impl Into<String>) -> Self {
        Self { file: file.into(), ..Default::default() }
    }

    /// Quantas páginas (PDF) ou planilhas. Com o documento ainda sendo lido em outra thread
    /// (`async_load`), 0 até a contagem chegar (sem travar a tela: o fim vem no `on_load`);
    /// se a leitura falha, 0 (e o erro vai no `on_error`). Quem precisa esperar usa
    /// [`wait_page_count`](Self::wait_page_count).
    pub fn page_count(&self) -> usize {
        match &self.doc {
            Doc::Loading => self.pending.as_ref().and_then(|p| p.get()).unwrap_or(0),
            _ => self.wait_page_count(),
        }
    }

    /// Como o [`page_count`](Self::page_count), mas com o documento ainda sendo lido espera a
    /// contagem real (a thread da tela fica parada até a leitura terminar).
    pub fn wait_page_count(&self) -> usize {
        match &self.doc {
            Doc::Pdf { sizes, .. } => sizes.len(),
            Doc::Sheets(book) => book.sheets.len(),
            Doc::Loading => self.pending.as_ref().map_or(0, |p| p.wait()),
            // O motor abre do jeito dele (uma promessa no navegador): sem esperar.
            Doc::Opening(_) => self.pending.as_ref().and_then(|p| p.get()).unwrap_or(0),
            _ => 0,
        }
    }

    /// O documento ainda está sendo lido em outra thread (o fim chega no `on_load` ou no
    /// `on_error`).
    pub fn loading(&self) -> bool {
        matches!(self.doc, Doc::Loading | Doc::Opening(_))
    }

    /// A página do PDF no meio da área visível (a partir de 0).
    pub fn current_page(&self) -> usize {
        let Doc::Pdf { sizes, .. } = &self.doc else { return 0 };
        let middle = self.scroll.y + self.base.bounds().height / 2.0;
        let mut y = GAP;
        for (i, (w, h)) in sizes.iter().enumerate() {
            y += h * self.page_scale(*w) + GAP;
            if y > middle {
                return i;
            }
        }
        sizes.len().saturating_sub(1)
    }

    /// A mensagem do erro ao abrir, se houve (no idioma do app, sem o caminho; o tipo está em
    /// `error_kind`).
    pub fn error(&self) -> Option<String> {
        match &self.doc {
            Doc::Error(kind) => Some(kind.message()),
            _ => None,
        }
    }

    /// A planilha aberta (as abas, as células com o estilo e as mescladas), se for uma.
    pub fn workbook(&self) -> Option<&Workbook> {
        match &self.doc {
            Doc::Sheets(book) => Some(book),
            _ => None,
        }
    }

    /// O texto aberto (DOCX, ODT), se for um.
    pub fn text_document(&self) -> Option<&TextDocument> {
        match &self.doc {
            Doc::Text(doc) => Some(doc),
            _ => None,
        }
    }

    /// Abre o arquivo (`file`) agora. O `aylis` chama sozinho quando `file` muda. Com o
    /// `async_load` (o padrão), o arquivo é lido e convertido numa thread (fora do navegador): o
    /// resultado chega depois, com `on_load` ou `on_error`. Com um conversor ligado (`provider`)
    /// e o programa dele instalado, o que ele converte vira PDF.
    pub fn load(ui: &mut Ui, id: ComponentId) {
        let Some((file, max_mb, max_pixels, async_load, provider, links, generation)) = ui.get_mut::<DocViewer>(id).map(|d| {
            d.generation += 1;
            (d.file.clone(), d.max_document_size, d.max_pixels, d.async_load, d.provider, (d.paged_provider, d.sheet_provider, d.text_provider), d.generation)
        }) else {
            return;
        };
        let limit = |default: usize| if max_mb > 0 { max_mb as usize * 1024 * 1024 } else { default };
        let ext = extension(&file);
        // A conversão do provedor, quando ele cobre a extensão e o programa está instalado (e há
        // quem abra o PDF que ela gera).
        let convert = provider.and_then(|p| match ui.provided(p) {
            Some(Provided::DocumentConverter(c)) if covers(&c.extensions(), &ext) => c.pdf_conversion(),
            _ => None,
        });
        let convert = convert.and_then(|c| Some((c, pdf_opener(ui, links.0)?)));
        let route = route_for(ui, &ext, links);
        if convert.is_none() && route.is_none() {
            DocViewer::show(ui, id, file, Doc::Error(DocErrorKind::Unsupported));
            return;
        }
        let pending = Arc::new(PendingCount::default());
        let events: PagedEvents = {
            let poster = ui.poster();
            let pending = pending.clone();
            Arc::new(move |event| {
                // A contagem vai direto a quem espera (o `page_count` na thread da tela).
                match &event {
                    PagedEvent::Opened(sizes) => pending.set(sizes.len()),
                    PagedEvent::Failed(_) => pending.set(0),
                    _ => {}
                }
                poster.post(move |ui| DocViewer::paged_event(ui, id, generation, event));
            })
        };
        let plan = Plan {
            convert,
            route,
            max_sheets: limit(MAX_SHEETS),
            max_text: limit(MAX_DOCUMENT),
            options: PagedOptions { max_pixels: (max_pixels.max(1) as f32) * 1_000_000.0 },
            events,
        };
        let packed = ui.services().resources.as_ref().and_then(|r| r.read(&file));
        if !async_load {
            // Na hora, na thread da tela.
            let doc = match read_file(packed, &file) {
                Err(kind) => Doc::Error(kind),
                Ok(bytes) => read_document(bytes, &ext, &plan),
            };
            DocViewer::show(ui, id, file, doc);
            if let Some(d) = ui.get_mut::<DocViewer>(id) {
                if matches!(d.doc, Doc::Opening(_)) {
                    d.pending = Some(pending);
                }
            }
            return;
        }
        // O arquivo do disco também é lido na thread (um PDF grande numa pasta lenta), e a
        // conversão (segundos, com o programa de fora) também.
        let guard = CountGuard(Some(pending.clone()));
        let wanted = file.clone();
        let path = file.clone();
        ui.background(
            id,
            move || {
                let mut guard = guard;
                let doc = match read_file(packed, &path) {
                    Err(kind) => Doc::Error(kind),
                    Ok(bytes) => read_document(bytes, &ext, &plan),
                };
                match &doc {
                    Doc::Pdf { sizes, .. } => guard.set(sizes.len()),
                    Doc::Sheets(book) => guard.set(book.sheets.len()),
                    // A contagem chega com o `Opened` (pelos eventos).
                    Doc::Opening(_) => guard.0 = None,
                    _ => guard.set(0),
                }
                doc
            },
            move |ui, doc| {
                // Outro arquivo foi pedido no meio: este resultado não vale mais.
                if !ui.get::<DocViewer>(id).is_some_and(|d| d.file == wanted && d.generation == generation) {
                    return;
                }
                let opening = matches!(doc, Doc::Opening(_));
                let pending = ui.get::<DocViewer>(id).and_then(|d| d.pending.clone());
                DocViewer::show(ui, id, wanted, doc);
                if opening {
                    if let Some(d) = ui.get_mut::<DocViewer>(id) {
                        d.pending = pending;
                    }
                }
            },
        );
        // Na web o trabalho já rodou (sem threads) e o fim está na fila; a contagem também já
        // está pronta.
        DocViewer::show(ui, id, file, Doc::Loading);
        if let Some(d) = ui.get_mut::<DocViewer>(id) {
            d.pending = Some(pending);
        }
    }

    /// O que o provedor paginado mandou depois: uma página pronta, o texto de uma página, o fim
    /// da abertura ou a falha. O de um documento anterior não vale.
    fn paged_event(ui: &mut Ui, id: ComponentId, generation: u64, event: PagedEvent) {
        let Some(d) = ui.get_mut::<DocViewer>(id) else { return };
        if d.generation != generation {
            return;
        }
        match event {
            PagedEvent::Page(r) => {
                d.pages.borrow_mut().insert((r.page, (r.scale * 100.0).round() as u32), Image::rgba(r.width, r.height, r.rgba));
            }
            PagedEvent::Text(page, chars) => {
                d.pdf_text.borrow_mut().insert(page, chars);
            }
            PagedEvent::Opened(sizes) => {
                if let Doc::Opening(_) = d.doc {
                    // Sem páginas: o `show` mostra como arquivo estragado.
                    let Doc::Opening(doc) = std::mem::replace(&mut d.doc, Doc::Loading) else { return };
                    let file = d.loaded.clone();
                    DocViewer::show(ui, id, file, Doc::Pdf { sizes, doc });
                    return;
                }
            }
            PagedEvent::Failed(e) => {
                if matches!(d.doc, Doc::Opening(_) | Doc::Pdf { .. }) {
                    let file = d.loaded.clone();
                    DocViewer::show(ui, id, file, Doc::Error(DocErrorKind::of_reader(&e)));
                    return;
                }
            }
        }
        ui.request_repaint();
    }

    /// Mostra o que foi lido e avisa (`on_load`, `on_error`); `Loading` e `Opening` só marcam o
    /// arquivo.
    fn show(ui: &mut Ui, id: ComponentId, file: String, doc: Doc) {
        // Um PDF sem nenhuma página (o arquivo cortado no meio) é um arquivo estragado, não um
        // documento vazio: antes abria com "1 / 0", sem `on_error`.
        let doc = match doc {
            Doc::Pdf { sizes, .. } if sizes.is_empty() => Doc::Error(DocErrorKind::Corrupt),
            doc => doc,
        };
        let loading = matches!(doc, Doc::Loading | Doc::Opening(_));
        let error = if let Doc::Error(kind) = &doc { Some(*kind) } else { None };
        if let Some(d) = ui.get_mut::<DocViewer>(id) {
            d.reset(file, doc);
        }
        if let Some(kind) = error {
            ui.fire(id, "on_error", &EventArgs::Text(kind.message()));
        } else if !loading {
            ui.fire(id, "on_load", &EventArgs::None);
        }
        ui.request_repaint();
    }

    /// Fecha o documento (o `file` vazio): o visualizador volta ao vazio, sem evento, e o que
    /// ainda está sendo lido do anterior não vale mais.
    fn close(&mut self) {
        self.generation += 1;
        self.reset(String::new(), Doc::None);
    }

    /// Troca o documento e volta a rolagem, a seleção e os guardados ao começo.
    fn reset(&mut self, file: String, doc: Doc) {
        {
            let d = self;
            d.error_kind = if let Doc::Error(kind) = &doc { *kind } else { DocErrorKind::default() };
            d.doc = doc;
            d.pending = None;
            d.loaded = file;
            d.scroll = PointF::ZERO;
            d.sheet = 0;
            d.notified = (0, d.zoom);
            d.pages.borrow_mut().clear();
            d.asked.borrow_mut().clear();
            *d.layout.borrow_mut() = SheetLayout::default();
            d.text_layout.borrow_mut().1.clear();
            d.selection = None;
            d.selecting = false;
            d.pdf_text.borrow_mut().clear();
            d.char_x.borrow_mut().clear();
        }
    }

    /// O topo da página `index` (PDF) no conteúdo, em pixels da tela.
    fn page_top(&self, index: usize) -> f32 {
        let Doc::Pdf { sizes, .. } = &self.doc else { return 0.0 };
        GAP + sizes.iter().take(index).map(|(w, h)| h * self.page_scale(*w) + GAP).sum::<f32>()
    }

    /// Vai para a página `index` (PDF, a partir de 0; planilhas: a aba).
    pub fn go_to_page(&mut self, index: usize) {
        match &self.doc {
            Doc::Pdf { sizes, .. } => {
                let index = index.min(sizes.len().saturating_sub(1));
                self.scroll.y = (self.page_top(index) - GAP).max(0.0);
                self.clamp_scroll();
            }
            Doc::Sheets(book) => {
                self.sheet = index.min(book.sheets.len().saturating_sub(1)) as i64;
                self.scroll = PointF::ZERO;
            }
            _ => {}
        }
    }

    /// Avisa (`on_page_change`, `on_zoom_change`) o que mudou desde o último aviso.
    fn notify(&mut self, ctx: &mut EventCtx<'_>) {
        let page = if matches!(self.doc, Doc::Sheets(_)) { self.sheet.max(0) as usize } else { self.current_page() };
        let (last_page, last_zoom) = self.notified;
        self.notified = (page, self.zoom);
        if (self.zoom - last_zoom).abs() > f32::EPSILON {
            ctx.fire("on_zoom_change", EventArgs::Value(f64::from(self.zoom).into()));
        }
        if page != last_page {
            ctx.fire("on_page_change", EventArgs::Value((page as i64).into()));
        }
    }

    /// Pixels de tela por ponto do PDF para uma página de largura `width` (pontos).
    fn page_scale(&self, width: f32) -> f32 {
        let view = (self.base.bounds().width - 2.0 * GAP).max(50.0);
        view / width.max(1.0) * self.zoom
    }

    fn zoom_by(&mut self, factor: f32, at: PointF) {
        let old = self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.25, 6.0);
        let k = self.zoom / old;
        // O ponto sob o mouse continua sob ele.
        self.scroll = PointF::new(((self.scroll.x + at.x) * k - at.x).max(0.0), ((self.scroll.y + at.y) * k - at.y).max(0.0));
    }

    fn clamp_scroll(&mut self) {
        let b = self.base.bounds();
        // O PDF se mede pelas páginas (vale antes da primeira pintura, para o `go_to_page`).
        if let Doc::Pdf { sizes, .. } = &self.doc {
            let widest = sizes.iter().map(|(w, _)| w * self.page_scale(*w)).fold(0.0, f32::max);
            self.content.set((widest + 2.0 * GAP, self.page_top(sizes.len())));
        }
        let (w, h) = self.content.get();
        let bottom = if matches!(&self.doc, Doc::Sheets(b) if b.sheets.len() > 1) { TABS } else { 0.0 };
        self.scroll.x = self.scroll.x.clamp(0.0, (w - b.width).max(0.0));
        self.scroll.y = self.scroll.y.clamp(0.0, (h - b.height + bottom).max(0.0));
    }

    fn paint_pdf(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, sizes: &[(f32, f32)], doc: &dyn PagedDocument) {
        let r = ctx.rect;
        // O fundo atrás das páginas é do tema; a página é papel (branca, como o PDF).
        canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("background")));
        let mut y = GAP;
        let mut widest: f32 = 0.0;
        let mut ready = Vec::new();
        for (i, (pw, ph)) in sizes.iter().enumerate() {
            let s = self.page_scale(*pw);
            let (w, h) = (pw * s, ph * s);
            widest = widest.max(w);
            let x = ((r.width - w) / 2.0).max(GAP) - self.scroll.x;
            let page = RectF::new(r.x + x, r.y + y - self.scroll.y, w, h);
            y += h + GAP;
            if page.bottom() < r.y || page.y > r.bottom() {
                continue;
            }
            canvas.draw_shadow(page, 0.0, &aylis_core::Shadow::new(Color::rgba(0, 0, 0, 90), 8.0, 0.0, 2.0));
            canvas.fill_rect(page, 0.0, &Brush::Solid(Color::WHITE));
            // Rasteriza no dobro (telas de alta densidade), em degraus de 25% do zoom.
            let key = (i, ((s * 2.0 * 4.0).round() / 4.0 * 100.0) as u32);
            let image = self.pages.borrow().get(&key).cloned().or_else(|| {
                // Enquanto não chega: a mesma página em outra escala, se houver.
                self.pages.borrow().iter().find(|((p, _), _)| *p == i).map(|(_, img)| img.clone())
            });
            if let Some(img) = image {
                if let Some(size) = canvas.image_size(&img) {
                    canvas.draw_image(&img, RectF::from_size(size), page, 1.0);
                }
            }
            self.paint_pdf_selection(canvas, ctx, i, page, s);
            if !self.pages.borrow().contains_key(&key) && self.asked.borrow_mut().insert(key) {
                if let Some(done) = doc.request_page(key.0, key.1 as f32 / 100.0) {
                    ready.push(done);
                }
            }
        }
        self.content.set((widest + 2.0 * GAP, y));
        // A página que saiu na hora (o navegador): guarda depois da pintura.
        if !ready.is_empty() {
            let (id, generation) = (ctx.id, self.generation);
            ctx.ui.poster().post(move |ui| {
                for p in ready {
                    DocViewer::paged_event(ui, id, generation, PagedEvent::Page(p));
                }
            });
        }
        // Página atual.
        if !self.page_indicator {
            return;
        }
        let label = format!("{} / {}", self.current_page() + 1, sizes.len());
        // As cores da dica (`Hint`): invertidas no tema claro, a superfície elevada no escuro.
        let (fill, text) = if ctx.theme.dark { ("surface_2", "text") } else { ("text", "surface") };
        let mut t = ctx.text_style();
        t.color = ctx.theme.color(text);
        t.h_align = TextAlign::Center;
        t.font.size = 12.0;
        let w = canvas.measure_text(&label, &t).width + 20.0;
        let pill = RectF::new(r.right() - w - 12.0, r.bottom() - 34.0, w, 24.0);
        canvas.fill_rect(pill, 12.0, &Brush::Solid(ctx.theme.color(fill)));
        canvas.draw_text(&label, pill, &t);
    }

    fn column_name(mut i: usize) -> String {
        let mut s = String::new();
        loop {
            s.insert(0, (b'A' + (i % 26) as u8) as char);
            if i < 26 {
                return s;
            }
            i = i / 26 - 1;
        }
    }

    /// A aba mostrada (o índice e a planilha).
    fn shown_sheet<'a>(&self, book: &'a Workbook) -> Option<(usize, &'a Sheet)> {
        let index = (self.sheet.max(0) as usize).min(book.sheets.len().saturating_sub(1));
        book.sheets.get(index).map(|s| (index, s))
    }

    /// Mede a aba `index` uma vez: a largura de cada coluna (a do arquivo, ou a do maior texto
    /// das 300 primeiras linhas) e, se o arquivo dá a altura de alguma linha, os topos.
    fn measure_sheet(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, index: usize, sheet: &Sheet) {
        let mut layout = self.layout.borrow_mut();
        if layout.ready && layout.sheet == index {
            return;
        }
        let cols = sheet.columns().max(sheet.column_widths.len());
        let mut w: Vec<f32> = (0..cols).map(|c| sheet.column_widths.get(c).copied().flatten().unwrap_or(60.0)).collect();
        let style = ctx.text_style();
        for row in sheet.rows.iter().take(300) {
            for (c, cell) in row.iter().enumerate() {
                if sheet.column_widths.get(c).copied().flatten().is_none() && !cell.text.is_empty() {
                    w[c] = w[c].max((canvas.measure_text(&cell.text, &style).width + 16.0).min(320.0));
                }
            }
        }
        let rows = sheet_rows(sheet);
        let tops = if sheet.row_heights.iter().any(Option::is_some) {
            let mut tops = Vec::with_capacity(rows + 1);
            let mut y = 0.0;
            for r in 0..rows {
                tops.push(y);
                y += sheet.row_heights.get(r).copied().flatten().unwrap_or(ROW);
            }
            tops.push(y);
            tops
        } else {
            Vec::new()
        };
        *layout = SheetLayout { sheet: index, ready: true, cols: w, tops, rows };
    }

    fn paint_sheets(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, book: &Workbook) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface")));
        let Some((index, sheet)) = self.shown_sheet(book) else { return };
        let z = self.zoom;
        self.measure_sheet(canvas, ctx, index, sheet);
        let layout = self.layout.borrow();
        let widths: Vec<f32> = layout.cols.iter().map(|w| w * z).collect();
        let (header_h, nums_w) = (HEADER * z, ROW_NUMBERS * z);
        let total_w = nums_w + widths.iter().sum::<f32>();
        let total_h = header_h + layout.total() * z;
        self.content.set((total_w, total_h));
        let grid = Stroke::new(theme.color("border"), 1.0);
        let head_bg = Brush::Solid(theme.color("background"));
        let bottom = if book.sheets.len() > 1 { r.bottom() - TABS } else { r.bottom() };
        canvas.save();
        canvas.clip_rect(RectF::new(r.x, r.y, r.width, bottom - r.y));
        // As linhas e as colunas à vista.
        let rows = layout.rows;
        let first = layout.row_at(self.scroll.y / z).min(rows);
        let last = if rows == 0 { 0 } else { layout.row_at((self.scroll.y + bottom - r.y - header_h) / z) + 1 };
        let row_y = |n: usize| r.y + header_h + layout.top(n) * z - self.scroll.y;
        let mut col_x = Vec::with_capacity(widths.len() + 1);
        let mut x = r.x + nums_w - self.scroll.x;
        for w in &widths {
            col_x.push(x);
            x += w;
        }
        col_x.push(x);
        let (first_col, last_col) = {
            let first = col_x.partition_point(|&x| x < r.x).saturating_sub(1);
            let last = col_x.partition_point(|&x| x <= r.right()).min(widths.len());
            (first.min(widths.len()), last)
        };
        // As mescladas que aparecem (uma vez por quadro: a lista costuma ser curta).
        let merges: Vec<&CellRange> =
            sheet.merged.iter().filter(|m| m.last_row >= first && m.first_row < last && m.last_col >= first_col && m.first_col < last_col).collect();
        let rect_of = |m: &CellRange| {
            let (x0, y0) = (col_x[m.first_col.min(widths.len())], row_y(m.first_row));
            RectF::new(x0, y0, col_x[(m.last_col + 1).min(widths.len())] - x0, row_y(m.last_row + 1) - y0)
        };
        let mut base = ctx.text_style();
        base.font.size *= z;
        // O tamanho da fonte do arquivo é relativo ao do estilo padrão: o padrão sai no tamanho
        // do tema.
        let normal = book.style(0).font.size.filter(|s| *s > 0.0).unwrap_or(11.0);
        let cell_text = |cell: RectF, row: usize, col: usize, canvas: &mut dyn Canvas| {
            let Some(c) = sheet.cell(row, col) else { return };
            if c.text.is_empty() {
                return;
            }
            let style = book.style(c.style);
            let mut t = base.clone();
            self::apply_font(&mut t, style, normal, ctx);
            t.h_align = match style.h_align {
                CellHAlign::General => general_align(c.kind, &c.text),
                CellHAlign::Left | CellHAlign::Justify => TextAlign::Leading,
                CellHAlign::Center => TextAlign::Center,
                CellHAlign::Right => TextAlign::Trailing,
            };
            t.v_align = match style.v_align {
                CellVAlign::Top => TextAlign::Leading,
                CellVAlign::Center => TextAlign::Center,
                CellVAlign::Bottom => TextAlign::Trailing,
            };
            t.wrap = style.wrap;
            canvas.save();
            canvas.clip_rect(cell);
            canvas.draw_text(&c.text, RectF::new(cell.x + 6.0 * z, cell.y + 2.0 * z, (cell.width - 12.0 * z).max(1.0), (cell.height - 4.0 * z).max(1.0)), &t);
            canvas.restore();
        };
        let cell_back = |cell: RectF, row: usize, col: usize, style: &CellStyle, canvas: &mut dyn Canvas| {
            match style.fill {
                Some(fill) => canvas.fill_rect(cell, 0.0, &Brush::Solid(fill)),
                None => {}
            }
            self.paint_cell_selection(canvas, ctx, cell, row, col);
            if style.fill.is_none() {
                canvas.stroke_rect(cell, 0.0, &grid);
            }
        };
        let covered = |row: usize, col: usize| merges.iter().any(|m| m.contains(row, col));
        // 1. Os fundos, a seleção e a grade das células comuns.
        for n in first..last.min(rows) {
            let (y, h) = (row_y(n), layout.height(n) * z);
            for c in first_col..last_col {
                if widths[c] <= 0.0 || covered(n, c) {
                    continue;
                }
                let cell = RectF::new(col_x[c], y, widths[c], h);
                let style = sheet.cell(n, c).map_or_else(|| book.style(0), |cell| book.style(cell.style));
                cell_back(cell, n, c, style, canvas);
            }
        }
        // As mescladas: o fundo da primeira célula vale para o retângulo todo.
        for m in &merges {
            let style = sheet.cell(m.first_row, m.first_col).map_or_else(|| book.style(0), |cell| book.style(cell.style));
            cell_back(rect_of(m), m.first_row, m.first_col, style, canvas);
        }
        // 2. Os textos.
        for n in first..last.min(rows) {
            let (y, h) = (row_y(n), layout.height(n) * z);
            for c in first_col..last_col {
                if widths[c] > 0.0 && !covered(n, c) {
                    cell_text(RectF::new(col_x[c], y, widths[c], h), n, c, canvas);
                }
            }
        }
        for m in &merges {
            cell_text(rect_of(m), m.first_row, m.first_col, canvas);
        }
        // 3. As bordas próprias, por cima da grade (e a célula ativa, por cima de tudo).
        let text_color = theme.color("text");
        let border = |a: PointF, b: PointF, edge: Option<aylis_core::providers::CellBorder>, canvas: &mut dyn Canvas| {
            if let Some(e) = edge {
                canvas.draw_line(a, b, &Stroke::new(e.color.unwrap_or(text_color), (e.line.width() * z).max(1.0)));
            }
        };
        let edges = |cell: RectF, style: &CellStyle, canvas: &mut dyn Canvas| {
            let b = style.borders;
            if b == Default::default() {
                return;
            }
            let (x0, y0, x1, y1) = (cell.x, cell.y, cell.right(), cell.bottom());
            border(PointF::new(x0, y0), PointF::new(x1, y0), b.top, canvas);
            border(PointF::new(x0, y1), PointF::new(x1, y1), b.bottom, canvas);
            border(PointF::new(x0, y0), PointF::new(x0, y1), b.left, canvas);
            border(PointF::new(x1, y0), PointF::new(x1, y1), b.right, canvas);
        };
        for n in first..last.min(rows) {
            let (y, h) = (row_y(n), layout.height(n) * z);
            for c in first_col..last_col {
                if let Some(cell) = sheet.cell(n, c).filter(|cell| cell.style != 0 && widths[c] > 0.0 && !covered(n, c)) {
                    edges(RectF::new(col_x[c], y, widths[c], h), book.style(cell.style), canvas);
                }
            }
        }
        for m in &merges {
            if let Some(cell) = sheet.cell(m.first_row, m.first_col) {
                edges(rect_of(m), book.style(cell.style), canvas);
            }
        }
        if let Some((Mark::Cell(..), Mark::Cell(ar, ac))) = self.selection {
            if (first..last).contains(&ar) && ac < widths.len() {
                let cell = match merges.iter().find(|m| m.contains(ar, ac)) {
                    Some(m) => rect_of(m),
                    None => RectF::new(col_x[ac], row_y(ar), widths[ac], layout.height(ar) * z),
                };
                self.paint_active_cell(canvas, ctx, cell);
            }
        }
        // Os números das linhas.
        let mut ht = base.clone();
        ht.h_align = TextAlign::Center;
        ht.color = theme.color("text_muted");
        for n in first..last.min(rows) {
            let num = RectF::new(r.x, row_y(n), nums_w, layout.height(n) * z);
            canvas.fill_rect(num, 0.0, &head_bg);
            canvas.stroke_rect(num, 0.0, &grid);
            canvas.draw_text(&(n + 1).to_string(), num, &ht);
        }
        // Cabeçalho das colunas.
        for c in first_col..last_col {
            let cell = RectF::new(col_x[c], r.y, widths[c], header_h);
            if widths[c] > 0.0 {
                canvas.fill_rect(cell, 0.0, &head_bg);
                canvas.stroke_rect(cell, 0.0, &grid);
                canvas.draw_text(&Self::column_name(c), cell, &ht);
            }
        }
        canvas.fill_rect(RectF::new(r.x, r.y, nums_w, header_h), 0.0, &head_bg);
        canvas.restore();
        drop(layout);
        // Abas das planilhas.
        let mut tabs = Vec::new();
        if book.sheets.len() > 1 {
            let bar = RectF::new(r.x, bottom, r.width, TABS);
            canvas.fill_rect(bar, 0.0, &head_bg);
            canvas.draw_line(PointF::new(bar.x, bar.y), PointF::new(bar.right(), bar.y), &grid);
            let mut x = bar.x + 8.0;
            let mut tt = ctx.text_style();
            tt.h_align = TextAlign::Center;
            for (i, s) in book.sheets.iter().enumerate() {
                let w = canvas.measure_text(&s.name, &tt).width + 24.0;
                let tab = RectF::new(x, bar.y + 3.0, w, TABS - 6.0);
                if i == index {
                    canvas.fill_rect(tab, 6.0, &Brush::Solid(theme.color("surface")));
                    canvas.stroke_rect(tab, 6.0, &Stroke::new(theme.color("primary"), 1.5));
                    tt.font.weight = FontWeight::SemiBold;
                } else {
                    tt.font.weight = FontWeight::Normal;
                }
                canvas.draw_text(&s.name, tab, &tt);
                tabs.push((tab, i));
                x += w + 4.0;
            }
        }
        *self.tabs.borrow_mut() = tabs;
    }

    /// Quebra o texto em linhas da largura `width`.
    fn layout_text(canvas: &mut dyn Canvas, blocks: &[TextBlock], width: f32, base: &TextStyle, zoom: f32) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut y = 16.0;
        for (index, block) in blocks.iter().enumerate() {
            match block {
                TextBlock::Paragraph(p) => {
                    let (text, level) = (p.text(), p.level);
                    let size = match level {
                        0 => base.font.size,
                        1 => base.font.size * 1.8,
                        2 => base.font.size * 1.45,
                        _ => base.font.size * 1.2,
                    } * zoom;
                    let mut style = base.clone();
                    style.font.size = size;
                    if level > 0 {
                        style.font.weight = FontWeight::Bold;
                        y += size * 0.4;
                    }
                    let line_h = size * 1.45;
                    // Onde está cada palavra no texto do parágrafo, e onde a linha começou.
                    let mut at = 0;
                    for para in text.split('\n') {
                        let mut current = String::new();
                        let mut cont = false;
                        let mut start = at;
                        for word in para.split(' ') {
                            let place = at;
                            at += word.len() + 1;
                            if current.is_empty() {
                                start = place;
                            }
                            let candidate = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
                            if !current.is_empty() && canvas.measure_text(&candidate, &style).width > width {
                                lines.push(Line::Text { text: std::mem::take(&mut current), size, bold: level > 0, y, cont, from: (index, start) });
                                start = place;
                                cont = true;
                                y += line_h;
                                current = word.to_string();
                            } else {
                                current = candidate;
                            }
                        }
                        lines.push(Line::Text { text: current, size, bold: level > 0, y, cont, from: (index, start) });
                        y += line_h;
                    }
                    y += size * 0.5;
                }
                TextBlock::Table(rows) => {
                    let height = base.font.size * zoom * 1.9;
                    for (i, row) in rows.iter().enumerate() {
                        let cells = row.iter().map(|c| c.text().replace('\n', " ")).collect();
                        lines.push(Line::Row { cells, y, height, first: i == 0, from: (index, i) });
                        y += height;
                    }
                    y += 12.0;
                }
            }
        }
        lines.push(Line::Text { text: String::new(), size: 0.0, bold: false, y: y + 16.0, cont: false, from: (blocks.len(), 0) });
        lines
    }

    fn paint_text(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>, blocks: &[TextBlock]) {
        let r = ctx.rect;
        let theme = ctx.theme;
        canvas.fill_rect(r, 0.0, &Brush::Solid(theme.color("surface")));
        let margin = select::TEXT_MARGIN;
        let width = (r.width - 2.0 * margin).max(80.0);
        let key = width * 1000.0 + self.zoom;
        if self.text_layout.borrow().0 != key || self.text_layout.borrow().1.is_empty() {
            *self.text_layout.borrow_mut() = (key, Self::layout_text(canvas, blocks, width, &ctx.text_style(), self.zoom));
            self.char_x.borrow_mut().clear();
        }
        let layout = self.text_layout.borrow();
        let bottom = layout.1.last().map_or(0.0, |l| match l {
            Line::Text { y, .. } => *y,
            Line::Row { y, height, .. } => y + height,
        });
        self.content.set((r.width, bottom));
        let grid = Stroke::new(theme.color("border"), 1.0);
        for (index, line) in layout.1.iter().enumerate() {
            match line {
                Line::Text { text, size, bold, y, .. } => {
                    let top = r.y + y - self.scroll.y;
                    if top + size * 2.0 < r.y || top > r.bottom() || text.is_empty() {
                        continue;
                    }
                    let mut t = ctx.text_style();
                    t.font.size = *size;
                    if *bold {
                        t.font.weight = FontWeight::Bold;
                    }
                    self.paint_text_selection(canvas, ctx, (index, text, &t), r.x + margin, top, size * 1.45);
                    canvas.draw_text(text, RectF::new(r.x + margin, top, width, size * 1.45), &t);
                }
                Line::Row { cells, y, height, first, .. } => {
                    let top = r.y + y - self.scroll.y;
                    if top + height < r.y || top > r.bottom() || cells.is_empty() {
                        continue;
                    }
                    let w = width / cells.len() as f32;
                    if self.row_selected(index) {
                        canvas.fill_rect(RectF::new(r.x + margin, top, width, *height), 0.0, &select::selection_brush(ctx));
                    }
                    let mut t = ctx.text_style();
                    t.font.size *= self.zoom;
                    if *first {
                        t.font.weight = FontWeight::SemiBold;
                    }
                    for (i, c) in cells.iter().enumerate() {
                        let cell = RectF::new(r.x + margin + w * i as f32, top, w, *height);
                        canvas.stroke_rect(cell, 0.0, &grid);
                        canvas.draw_text(c, cell.inflate(-6.0), &t);
                    }
                }
            }
        }
    }
}

/// A fonte da célula no estilo do texto: negrito, itálico, sublinhado, tachado, o tamanho
/// (relativo ao do estilo padrão do arquivo, `normal`) e a cor. Sem cor própria, a do tema; com
/// fundo próprio, das cores do tema a que mais aparece sobre ele.
fn apply_font(t: &mut TextStyle, style: &CellStyle, normal: f32, ctx: &PaintCtx<'_>) {
    let f = &style.font;
    if f.bold {
        t.font.weight = FontWeight::Bold;
    }
    t.font.italic = f.italic;
    t.font.underline = f.underline;
    t.font.strikeout = f.strike;
    if let Some(size) = f.size.filter(|s| *s > 0.0) {
        t.font.size *= (size / normal).clamp(0.25, 6.0);
    }
    t.color = match (f.color, style.fill) {
        (Some(c), _) => c,
        (None, Some(fill)) => readable_on(fill, ctx.theme.color("text"), ctx.theme.color("surface")),
        (None, None) => ctx.theme.color("text"),
    };
}

impl Component for DocViewer {
    fn class_name(&self) -> &'static str {
        "DocViewer"
    }

    fn control(&self) -> Option<&ControlBase> {
        Some(&self.base)
    }

    fn control_mut(&mut self) -> Option<&mut ControlBase> {
        Some(&mut self.base)
    }

    properties! {
        file: String => "Behavior",
        zoom: f32 => "Appearance",
        sheet: i64 => "Behavior",
        max_document_size: i64 => "Behavior",
        max_pixels: i64 => "Behavior",
        async_load: bool => "Behavior",
        page_indicator: bool => "Appearance",
        provider: Option<ComponentId> => "Behavior",
        paged_provider: Option<ComponentId> => "Behavior",
        sheet_provider: Option<ComponentId> => "Behavior",
        text_provider: Option<ComponentId> => "Behavior",
        error_kind: DocErrorKind => "Behavior";
        events: on_load: (), on_error: String, on_change: i64, on_page_change: i64, on_zoom_change: f64
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("go_to_page", &[PropKind::Int], None).params(&["page"]),
            MethodInfo::new("next_page", &[], None),
            MethodInfo::new("previous_page", &[], None),
            MethodInfo::new("zoom_in", &[], None),
            MethodInfo::new("zoom_out", &[], None),
            MethodInfo::new("current_page", &[], Some(PropKind::Int)),
            MethodInfo::new("page_count", &[], Some(PropKind::Int)),
            MethodInfo::new("select_all", &[], None),
            MethodInfo::new("clear_selection", &[], None),
            MethodInfo::new("copy", &[], Some(PropKind::Bool)),
            MethodInfo::new("selected_text", &[], Some(PropKind::String)),
            MethodInfo::new("selected_html", &[], Some(PropKind::String)),
        ];
        METHODS
    }

    /// A página (a partir de 0) e o zoom pelos métodos; o `on_page_change` e o `on_zoom_change`
    /// avisam como na roda e na pinça.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let page = || if matches!(self.doc, Doc::Sheets(_)) { self.sheet.max(0) as usize } else { self.current_page() };
        match method {
            "go_to_page" => {
                let n = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0).max(0) as usize;
                self.go_to_page(n);
            }
            "next_page" => {
                let n = page() + 1;
                self.go_to_page(n);
            }
            "previous_page" => {
                let n = page().saturating_sub(1);
                self.go_to_page(n);
            }
            "zoom_in" | "zoom_out" => {
                let b = self.base.bounds();
                let center = PointF::new(b.width / 2.0, b.height / 2.0);
                self.zoom_by(if method == "zoom_in" { 1.25 } else { 0.8 }, center);
                self.clamp_scroll();
            }
            "current_page" => return Ok(PropValue::Int(page() as i64)),
            "page_count" => return Ok(PropValue::Int(self.page_count() as i64)),
            "select_all" => self.select_all(),
            "clear_selection" => self.clear_selection(),
            "copy" => return Ok(PropValue::Bool(self.copy_to(ctx.ui))),
            "selected_text" => return Ok(PropValue::String(self.selected_text())),
            "selected_html" => return Ok(PropValue::String(self.selected_html().unwrap_or_default())),
            _ => return Err(format!("DocViewer não tem o método '{method}'")),
        }
        self.notify(ctx);
        ctx.repaint();
        Ok(PropValue::Null)
    }

    fn notification(&mut self, freed: ComponentId) {
        for link in [&mut self.provider, &mut self.paged_provider, &mut self.sheet_provider, &mut self.text_provider] {
            if *link == Some(freed) {
                *link = None;
            }
        }
        if self.menu == Some(freed) {
            self.menu = None;
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        match name {
            "sheet" => {
                self.scroll = PointF::ZERO;
                self.selection = None;
                ctx.repaint();
            }
            "zoom" => {
                self.zoom = self.zoom.clamp(0.25, 6.0);
                ctx.repaint();
            }
            // Sem arquivo: fecha o que estava aberto (antes continuava na tela).
            "file" if self.file.is_empty() && (!self.loaded.is_empty() || !matches!(self.doc, Doc::None)) => {
                self.close();
                ctx.repaint();
            }
            // Outro provedor: o arquivo é lido de novo (por ele, ou pelo padrão).
            "provider" | "paged_provider" | "sheet_provider" | "text_provider" => {
                self.loaded.clear();
                ctx.repaint();
            }
            _ => {}
        }
    }

    fn wheel(&mut self, ctx: &mut EventCtx<'_>, event: &WheelEvent) {
        if event.modifiers.ctrl {
            self.zoom_by(if event.delta.y > 0.0 { 1.1 } else { 1.0 / 1.1 }, event.position);
        } else if event.modifiers.shift && !event.touch {
            self.scroll.x -= event.delta.y;
        } else {
            self.scroll.x -= event.delta.x;
            self.scroll.y -= event.delta.y;
        }
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn gesture(&mut self, ctx: &mut EventCtx<'_>, event: &GestureEvent) {
        self.scroll = PointF::new(self.scroll.x - event.pan.x, self.scroll.y - event.pan.y);
        self.zoom_by(event.delta_scale.max(0.01), event.center);
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        if self.select_key(ctx, event) {
            self.notify(ctx);
            ctx.repaint();
            ctx.set_handled();
            return;
        }
        // Ctrl++, Ctrl+- e Ctrl+0: o zoom em volta do meio (o 0 volta ao tamanho normal).
        if event.modifiers.ctrl && !event.modifiers.alt {
            let factor = match event.key {
                aylis_core::Key::Char('+' | '=') => 1.1,
                aylis_core::Key::Char('-' | '_') => 1.0 / 1.1,
                aylis_core::Key::Char('0') => 1.0 / self.zoom,
                _ => 0.0,
            };
            if factor > 0.0 {
                let b = self.base.bounds();
                self.zoom_by(factor, PointF::new(b.width / 2.0, b.height / 2.0));
                // Cada conta deixa um resto: o 0 volta exato.
                if (self.zoom - 1.0).abs() < 1e-3 {
                    self.zoom = 1.0;
                }
                self.clamp_scroll();
                self.notify(ctx);
                ctx.repaint();
                ctx.set_handled();
                return;
            }
        }
        let page = self.base.bounds().height - 40.0;
        match event.key {
            aylis_core::Key::Down => self.scroll.y += 40.0,
            aylis_core::Key::Up => self.scroll.y -= 40.0,
            aylis_core::Key::PageDown | aylis_core::Key::Space => self.scroll.y += page,
            aylis_core::Key::PageUp => self.scroll.y -= page,
            aylis_core::Key::Home => self.scroll = PointF::ZERO,
            aylis_core::Key::End => self.scroll.y = f32::MAX,
            _ => return,
        }
        self.clamp_scroll();
        self.notify(ctx);
        ctx.repaint();
        ctx.set_handled();
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // As abas das planilhas são do clique (no soltar), não da seleção.
        if self.tabs.borrow().iter().any(|(r, _)| r.contains(event.position)) {
            return;
        }
        if self.select_down(event) {
            ctx.repaint();
        }
    }

    fn pointer_move(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if self.select_move(event.position) {
            self.notify(ctx);
            ctx.repaint();
        }
    }

    fn context_menu(&mut self, ctx: &mut EventCtx<'_>, at: PointF, _touch: bool) -> bool {
        self.open_menu(ctx, at)
    }

    fn pointer_up(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        if event.button != PointerButton::Primary {
            return;
        }
        self.selecting = false;
        let hit = self.tabs.borrow().iter().find(|(r, _)| r.contains(event.position)).map(|(_, i)| *i);
        if let Some(i) = hit {
            self.sheet = i as i64;
            self.scroll = PointF::ZERO;
            self.selection = None;
            ctx.fire("on_change", EventArgs::Value((i as i64).into()));
            self.notify(ctx);
            ctx.repaint();
        }
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        if self.loaded != self.file && !ctx.design {
            let id = ctx.id;
            if self.file.is_empty() {
                // O `file` esvaziado direto no campo (sem o `set_prop`): fecha também.
                ctx.ui.poster().post(move |ui| {
                    if let Some(d) = ui.get_mut::<DocViewer>(id).filter(|d| d.file.is_empty()) {
                        d.close();
                    }
                    ui.request_repaint();
                });
            } else {
                ctx.ui.poster().post(move |ui| DocViewer::load(ui, id));
            }
        }
        canvas.save();
        canvas.clip_rect(r);
        match &self.doc {
            Doc::Pdf { sizes, doc } => self.paint_pdf(canvas, ctx, sizes, doc.as_ref()),
            Doc::Sheets(book) => self.paint_sheets(canvas, ctx, book),
            Doc::Text(doc) => self.paint_text(canvas, ctx, &doc.blocks),
            Doc::Error(kind) => {
                canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("surface")));
                let mut t = ctx.text_style();
                t.h_align = TextAlign::Center;
                t.wrap = true;
                t.color = ctx.theme.color("error");
                canvas.draw_text(&format!("⚠ {}", kind.message()), r.inflate(-16.0), &t);
            }
            Doc::None | Doc::Loading | Doc::Opening(_) => {
                canvas.fill_rect(r, 0.0, &Brush::Solid(ctx.theme.color("surface")));
                let mut t = ctx.text_style();
                t.h_align = TextAlign::Center;
                t.color = ctx.theme.color("text_muted");
                let text = match (&self.doc, self.file.is_empty()) {
                    (_, true) => "DocViewer (PDF, XLSX, ODS, CSV, DOCX, ODT)".to_string(),
                    // Só o nome do arquivo: o caminho inteiro (a pasta do usuário) não vai para a
                    // tela, como não vai no `on_error`.
                    (Doc::Loading | Doc::Opening(_), _) => format!("{} {}…", aylis_core::messages::t("Carregando"), file_name(&self.file)),
                    _ => format!("📄 {}", file_name(&self.file)),
                };
                canvas.draw_text(&text, r, &t);
            }
        }
        canvas.restore();
    }
}

/// O nome do arquivo sem a pasta (as duas barras: o caminho pode vir do Windows ou não).
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}
