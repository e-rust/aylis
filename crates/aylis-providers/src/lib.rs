//! # aylis-providers
//!
//! Os provedores (item 25): o que depende de projeto de terceiros vira um par, o componente
//! que o app usa e o provedor que faz (veja `aylis_core::providers`). Aqui ficam:
//!
//! - [`Barcode`]: código de barras e QR Code, com o provedor padrão [`AylisBarcodeProvider`]
//!   (Code 128, EAN-13, EAN-8, UPC-A, Code 39, ITF e QR Code);
//! - [`Export`]: os registros de um dataset num arquivo, pelo [`CsvProvider`] (o padrão) ou
//!   pelo [`XlsxProvider`] (planilha do Excel);
//! - [`KrillaPdfProvider`]: o PDF do `Report` e da impressão fora do Windows, pelo krilla (o
//!   padrão: o [`register`] põe em `Services::pdf`), com as fontes embutidas;
//! - [`TileServerProvider`]: o servidor dos blocos do `MapView` (o endereço e o crédito);
//! - `LoftyTagsProvider` (feature `tags`): as tags de mídia do `MediaInfo` pelo lofty;
//! - [`OleObject`]: a automação OLE de um programa instalado (Excel, Word...), no Windows;
//! - [`WmiQuery`]: consultas e eventos do WMI (hardware, discos, processos), no Windows;
//! - [`OfficeConverter`]: o provedor de documentos do `DocViewer` (o LibreOffice instalado
//!   converte os do Office para PDF);
//! - [`docs`] (features `docs-pdf`, `docs-sheets`, `docs-text`): os leitores padrão do
//!   `DocViewer`, o `HayroPdf`, o `CalamineSheets` e o `OfficeText`;
//! - `update` (feature `update`): a atualização do app publicado no Windows, com o
//!   componente `Updater` (o manifesto, o SHA-256 e a assinatura do mesmo publicador).
//! - [`spell`]: os provedores do corretor ortográfico dos campos (`spell_provider`): o
//!   [`SystemSpellChecker`], o [`WordListSpellChecker`] e, com a feature `hunspell`, o
//!   `HunspellSpellChecker` (o padrão no navegador);
//! - `net` (features `http` e `websocket`): o `HttpClient` e o `WebSocketClient`, com os
//!   provedores `AylisHttpProvider` e `AylisWebSocketProvider` (o ureq e o tungstenite, ou o
//!   `fetch` e o `WebSocket` do navegador).
//! - `ocr`: o reconhecimento de texto em imagem, o `TextRecognizer`, com o
//!   provedor `WindowsOcr` (o `Windows.Media.Ocr`; fora do Windows, recusa) e o `TesseractOcr` (a
//!   `libtesseract` do Linux);
//! - [`ml`]: o aprendizado de máquina no aparelho (`BarcodeScanner`, `FaceDetector`, `Translator`,
//!   `LanguageModel`...), com o ML Kit do Google no Android e no iPhone (feature `ml`).
//!
//! Os provedores ficam na aba "Providers" da paleta.

mod barcode;
pub mod barcodes;
pub mod docs;
mod export;
#[cfg(any(feature = "http", feature = "websocket"))]
pub mod net;
pub mod ml;
pub mod ocr;
pub mod ole;
pub mod office;
pub mod spell;
#[cfg(feature = "update")]
pub mod update;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "tags")]
pub mod tags;
pub mod wmi;

pub use barcode::{Barcode, AylisBarcodeProvider};
pub use barcodes::BuiltinBarcodes;
#[cfg(feature = "docs-sheets")]
pub use docs::CalamineSheets;
#[cfg(feature = "docs-pdf")]
pub use docs::HayroPdf;
#[cfg(feature = "docs-text")]
pub use docs::OfficeText;
pub use docs::install_documents;
pub use export::{CsvProvider, Export, XlsxProvider};
pub use ocr::{RecognitionError, RecognizedLine, RecognizedText, RecognizedWord, TesseractOcr, TextRecognizer, WindowsOcr};
pub use ole::OleObject;
pub use office::OfficeConverter;
pub use spell::{SystemSpellChecker, WordListSpellChecker};
#[cfg(feature = "hunspell")]
pub use spell::HunspellSpellChecker;
#[cfg(feature = "update")]
pub use update::Updater;
#[cfg(feature = "pdf")]
pub use pdf::{KrillaPdf, KrillaPdfProvider};
pub use wmi::WmiQuery;
#[cfg(feature = "tags")]
pub use tags::LoftyTagsProvider;

use aylis_core::providers::{MapTileProvider, Provided, TileServer};
use aylis_core::{Component, Ui, properties};

/// Um servidor de blocos de mapa (o único caminho para o `MapView` trocar de servidor): `url`
/// com `{z}`, `{x}` e `{y}` (e `{s}`, trocado por `a`, `b` ou `c` para dividir os pedidos), e
/// o crédito que a licença dele pede. O padrão é o OpenStreetMap (o mesmo do `MapView` sem
/// provedor); um servidor pago ou próprio é só outro endereço.
pub struct TileServerProvider {
    /// O endereço dos blocos, com `{z}`, `{x}` e `{y}` (e `{s}`, trocado por `a`, `b` ou `c`).
    pub url: String,
    /// O crédito que a licença do servidor pede, mostrado no canto do mapa.
    pub attribution: String,
}

impl Default for TileServerProvider {
    fn default() -> Self {
        let TileServer { url, attribution } = TileServer::default();
        Self { url, attribution }
    }
}

impl Component for TileServerProvider {
    fn class_name(&self) -> &'static str {
        "TileServerProvider"
    }

    properties! {
        url: String => "Data",
        attribution: String => "Data",
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::MapTiles(self))
    }
}

impl MapTileProvider for TileServerProvider {
    fn tile_url(&self, z: u32, x: u32, y: u32) -> String {
        TileServer::expand(&self.url, z, x, y)
    }

    fn attribution(&self) -> String {
        self.attribution.clone()
    }
}

/// Registra as classes deste crate.
pub fn register(ui: &mut Ui) {
    ui.register_class::<Barcode>("Reports");
    ui.register_class::<Export>("Data");
    ui.register_class::<OleObject>("System");
    ui.register_class::<WmiQuery>("System");
    ui.register_class::<AylisBarcodeProvider>("Providers");
    ui.register_class::<CsvProvider>("Providers");
    ui.register_class::<XlsxProvider>("Providers");
    #[cfg(feature = "tags")]
    ui.register_class::<LoftyTagsProvider>("Providers");
    #[cfg(feature = "pdf")]
    {
        ui.register_class::<KrillaPdfProvider>("Providers");
        // O PDF padrão do `Report` sem provedor ligado e da impressão fora do Windows.
        if ui.services().pdf.is_none() {
            ui.services_mut().pdf = Some(Box::new(KrillaPdf));
        }
    }
    ui.register_class::<TileServerProvider>("Providers");
    ui.register_class::<OfficeConverter>("Providers");
    ui.register_class::<SystemSpellChecker>("Providers");
    ui.register_class::<WordListSpellChecker>("Providers");
    #[cfg(feature = "hunspell")]
    {
        ui.register_class::<HunspellSpellChecker>("Providers");
        // No navegador não há corretor do sistema que o app alcance: o padrão é o Hunspell,
        // com o dicionário do idioma nos assets (`assets/dictionaries/pt_BR.aff` e `.dic`).
        #[cfg(target_arch = "wasm32")]
        if ui.services().text_assist.is_none() {
            ui.services_mut().text_assist = Some(Box::new(spell::HunspellEngine::new(spell::DEFAULT_DICTIONARIES, "")));
        }
    }
    docs::register_documents(ui);
    #[cfg(feature = "update")]
    ui.register_class::<Updater>("System");
    #[cfg(any(feature = "http", feature = "websocket"))]
    net::register(ui);
    // Sempre registrados: sem a feature `ocr` (ou fora do Windows), o `WindowsOcr` recusa com o
    // motivo, e o form carrega igual.
    ui.register_class::<TextRecognizer>("System");
    ui.register_class::<WindowsOcr>("Providers");
    ui.register_class::<TesseractOcr>("Providers");
    // Também sempre: sem a feature `ml` (ou fora do Android e do iPhone), o pedido volta com o motivo.
    ml::register(ui);
}
