//! # aylis
//!
//! Interfaces visuais em Rust, com designer e desenho próprio igual em todas as
//! plataformas. Este crate junta as partes:
//!
//! | Módulo | O que tem |
//! |---|---|
//! | [`core`] | `Ui`, componentes, propriedades, layout, eventos, temas, forms |
//! | [`controls`] | Button, Edit, Label, Panel, ComboBox, Image... |
//! | [`data`] | ClientDataSet, Field, DataSource |
//! | [`dbcontrols`] | DataGrid, DataNavigator, DataRepeater, DBImage, DBChart, relatórios |
//! | [`providers`] | Barcode (código de barras e QR Code), Export (CSV, XLSX) e os provedores |
//! | [`json`] | layouts e temas em JSON |
//! | [`media`] | MediaPlayer (áudio), VideoPlayer, decodificadores |
//! | [`vector`] | Lottie (animações After Effects, pacote Noto) e Svg (imagens vetoriais) |
//! | [`markdown`] | Markdown (texto rico: títulos, listas, tabelas, código, links) |
//! | [`docview`] | DocViewer (PDF, XLSX/XLS/ODS/CSV, DOCX/ODT, sem programa externo) |
//! | [`webview`] | WebView (navegador embutido: WebView2, WKWebView, iframe) |
//! | [`scene3d`] | Model3D (modelos glTF/GLB animados, com controles por cima) |
//! | [`mcp`] | McpServer, McpTool, McpResource e McpPrompt: o app como servidor MCP (agentes de IA usam o app pelos componentes) |
//! | [`project`] | projetos (`.aylisproj`), geração de código |
//! | [`platform`] | janelas (desktop, celular, navegador) |
//! | [`headless`] | o modo sem plataforma: testes e fotos sem janela (clicar, digitar, avançar o relógio, PNG) |
//! | [`console`], [`service`], [`library`] | os projetos sem janela (console, serviço do sistema) e a biblioteca (DLL) |
//!
//! O jeito mais simples de começar é um projeto criado pela IDE. O código gerado é:
//!
//! ```ignore
//! // src/lib.rs
//! #[path = "../generated/mod.rs"]
//! pub mod generated;
//!
//! pub fn app() -> Result<aylis::Application, aylis::Error> {
//!     // forms, temas e assets embutidos pelo build.rs (aylis_build::project())
//!     let mut app = aylis::Application::bundled(aylis::include_project!())?;
//!     generated::register(&mut app.ui);
//!     Ok(app)
//! }
//!
//! // src/forms/principal.rs: os handlers são métodos da struct do form (gerada), com
//! // os componentes resolvidos e o estado de cada janela aberta.
//! impl FrmPrincipal {
//!     pub fn somar_click(&mut self, ui: &mut Ui, sender: ComponentId, args: &EventArgs) {
//!         self.data.total += 1;
//!         self.lblTotal.set_text(ui, self.data.total.to_string());
//!     }
//! }
//!
//! // src/main.rs
//! fn main() -> Result<(), aylis::Error> {
//!     vendas::app()?.run()
//! }
//! ```
//!
//! Sem `build.rs`, [`Application::open`] lê o projeto de uma pasta.
//!
//! ## App enxuto
//!
//! O app publicado registra só as classes que os forms usam (o `build.rs` gera a lista,
//! veja [`classes`]): o código dos outros componentes nem entra no executável. Crates
//! inteiros (dados, controles de dados, mídia) saem desligando as features `data`,
//! `dbcontrols`, `media` e `mcp`.
//!
//! O console e o serviço ficam sem a feature `ui`: nem os controles, nem a camada de janelas, nem
//! o renderizador entram (no Linux, o programa não pede as bibliotecas gráficas do sistema). A
//! IDE liga a `ui` num deles só quando um DataModule usa um componente que precisa dela.

#[cfg(feature = "ui")]
pub use aylis_controls as controls;
/// Sem a feature `ui` (console, serviço), só os componentes não visuais.
#[cfg(not(feature = "ui"))]
pub use aylis_controls_system as controls;
pub use aylis_core as core;
/// O texto no idioma do app de qualquer lugar e thread (o mesmo dicionário do `ui.tr`):
/// `aylis::tr("Gravando")`, `aylis::tr_with("{0} de {1}", &[&a, &b])`.
pub use aylis_core::{tr, tr_plural, tr_plural_with, tr_with};

/// Utilitários de texto para o app: [`text::fold`] (sem acento e sem maiúscula, para comparar
/// numa busca), a mesma função do filtro do `ComboBox` e da `CommandPalette`.
pub mod text {
    pub use aylis_core::text::fold;
}

/// Carrega as traduções do projeto embutido (`locales/<idioma>.json`) para o [`tr`], sem o
/// `Ui`: o app que precisa traduzir antes de a janela existir. Com a janela aberta, o
/// [`Application::set_language`] faz isto e traduz a tela.
pub fn load_translations(embedded: &EmbeddedProject, language: &str) {
    aylis_core::messages::set_language(language);
    let catalog = aylis_project::Bundle::parse(embedded.bundle)
        .ok()
        .and_then(|b| aylis_project::Files::Bundle(b).read(&aylis_project::i18n::locale_file(language)))
        .map(|text| aylis_project::i18n::parse(language, &String::from_utf8_lossy(&text)))
        .unwrap_or_else(|| aylis_core::i18n::Catalog { language: language.to_string(), ..Default::default() });
    aylis_core::i18n::set_app_catalog(&catalog);
}
mod ui_ext;
pub use ui_ext::{Progress, UiExt};
/// As placas de vídeo da máquina (o nome, o fabricante e, no Linux, o driver e os nós do DRM),
/// para escolher o codificador por hardware ou a tela de diagnóstico.
pub use aylis_controls_system::{GpuInfo, gpus};
/// Imagens fora da tela: o PNG comprimido (o do `aylis::core::image` é sem compressão).
#[cfg(feature = "ui")]
pub mod image {
    pub use aylis_controls::png::{encode_png, to_png};
}
/// O serviço em segundo plano: a lógica sem tela do projeto (`src/background.rs`).
pub use aylis_core::background;
#[cfg(feature = "data")]
pub use aylis_data as data;
#[cfg(feature = "dbcontrols")]
pub use aylis_dbcontrols as dbcontrols;
#[cfg(feature = "providers")]
pub use aylis_providers as providers;
/// O aprendizado de máquina no aparelho: os componentes, os resultados e o [`MlProvider`](ml::MlProvider),
/// para o app pôr outro provedor. O prelude traz quase tudo; os registros que o acesso tipado também gera
/// (`InkStroke`, `ReplyMessage`, `DecisionQuestion`...) ficam só aqui.
#[cfg(feature = "providers")]
pub mod ml {
    pub use aylis_core::providers::ml::*;
    pub use aylis_providers::ml::*;
}
/// A atualização do app publicado no Windows: [`update::check`] lê o manifesto que a publicação
/// grava, [`update::download`] baixa e confere (o SHA-256 e a assinatura do mesmo publicador) e
/// [`update::apply`] troca o `.exe` e reabre; o componente [`update::Updater`] faz o mesmo pelo
/// nome.
#[cfg(feature = "update")]
pub use aylis_providers::update;
/// O que o cliente gerado de uma API usa (Projeto → APIs usadas…).
#[cfg(feature = "http")]
pub use aylis_providers::net::api_client;
pub use aylis_json as json;
#[cfg(feature = "media")]
pub use aylis_media as media;
#[cfg(feature = "vector")]
pub use aylis_vector as vector;
#[cfg(feature = "markdown")]
pub use aylis_markdown as markdown;
#[cfg(feature = "docview")]
pub use aylis_docview as docview;
#[cfg(feature = "webview")]
pub use aylis_webview as webview;
#[cfg(feature = "3d")]
pub use aylis_3d as scene3d;
#[cfg(feature = "mcp")]
pub use aylis_automation::mcp;
/// O banco de dados do lado do servidor (`Database`): o pool, as transações e as medidas.
#[cfg(feature = "db")]
pub use aylis_db as db;
/// As APIs: as rotas como componentes (`ApiServer`, `ApiModule`, `ApiRoute`, `ApiOpenId`).
#[cfg(feature = "api")]
pub use aylis_api as api;
#[cfg(feature = "ui")]
pub use aylis_platform_winit as platform;
/// O programa sem janela: o serviço do Windows, o pedido de parar e o Log de Eventos.
#[cfg(not(target_arch = "wasm32"))]
pub use aylis_platform_console as platform_console;
pub use aylis_project as project;
/// Os ícones de pacote como constantes (`aylis::icons::material::ADD`,
/// `aylis::icons::fluent::PAUSE_FILL`): o compilador recusa o nome que não existe, e citar a
/// constante no código faz o app levar o ícone.
pub use aylis_icons as icons;
/// O valor das propriedades de ícone no acesso tipado (a constante, `IconRef::pack`,
/// `IconRef::image` ou o texto de sempre).
pub use aylis_icons::IconRef;

/// O que o código de um form costuma usar: `use aylis::prelude::*;`.
pub mod prelude {
    #[cfg(not(feature = "ui"))]
    pub use aylis_controls_system::{
        ApplicationEvents, CrashReportEvent, DataModule, EventInterceptor, ExceptionEvent, FolderChange, FolderChangeEvent, FolderChangeKind, FolderWatcher, FrameTimer, InterceptScope, NotificationEvent,
        HelperProcess, NotificationInputValue, ProcessWatcher, ElevatedExit, FirewallChange, ServiceEvents, ServiceSession, ServiceSessionChange, Timer, register,
    };
    // Os controles por uma lista explícita, e não `aylis_controls::*`: as structs que têm o
    // nome de um registro do acesso tipado (`TreeNode`, `MapMarker`, `PushButton`...) ficam de
    // fora, senão `use aylis::prelude::*` junto de `use generated::*` deixa o nome ambíguo. Elas seguem pelo caminho completo
    // (`aylis::controls::TreeNode`). O teste `prelude_names` do `aylis-tools` confere.
    #[cfg(feature = "ui")]
    pub use aylis_controls::{
        action_sheet, ActionSheet, ActivityIndicator, ActivityRings, Aggregate, AjaxBar, Analytics, AngleDial,
        AnimatedText, AppBar, AppBarSize, AnimatedImage, ApplicationEvents, AppLink, apply_mask, Avatar, AvatarInitials,
        AvatarGroup, BackgroundService, Badge, BadgeAnchor, Banner, Battery, bi, Biometrics, Bitmap,
        BLOCK_PART, block_end, BlockEditor, Bluetooth, BLUETOOTH_DEVICE, BLUETOOTH_VALUE, BluetoothValue, Bookmark, BorderStyle,
        BottomNavigation, BottomSheet, Breadcrumb, Button, ButtonGroup, Calendar, FolderChange, FolderChangeEvent, FolderChangeKind, FolderWatcher, HelperProcess, ProcessWatcher,
        CalendarEventClick, CalendarView, CALL_RECORD, Card, CaretStyle, Carousel, Chart, CHART_SERIES,
        ChartKind, ChartSync, ChatBubble, ChatMessage, ChatView, check_rules, CheckBox, CheckState, Chip, ChipGroup,
        Clipboard, CloseAction, CodeEditor, ColorEdit, COLOR_PICK, ColorPick, ColorPicker, ComboArrow, ComboBox, ComboSearch, CommandPalette, CrashReportEvent,
        Compass, confirm, confirm_with, confirm_with_icon, Conveyor, CropBox, CropSelection, CursorConfine, DataModule, DateEdit, DateTimeEdit,
        Day, days_in_month, Diagnostic, DialDirection, DialogKind, DirectionPad, Divider, DlgKind, docking, DragImage,
        DrawMode, EasingEditor, Edit, ElectricalSymbol, EmergencyStop, EMOJI_HINT, emoji_groups, emoji_list, emoji_name, EmojiGroups, EmojiHint, EmojiInfo,
        EmojiPicker, EmptyState, EventCalendar, EventInterceptor, EventRecorder, ExceptionEvent, Expander,
        Fan, field, FileDropZone, FileInput, find_matches, FlowLayout, FlowMeter, fold, Form, format_time,
        FormPosition, FpsMeter, Frame, FrameTimer, FrameView, FullScreenMode, Gamepad, GAMEPAD_DEVICE, GamepadDevice, GATT_CHARACTERISTIC,
        Gauge, GraphSelection, GridLayout, GroupBox, HEADER_COLUMN, HOVER_WORD, HoverWord, hotkey_text,
        HotkeyEdit, IconPosition, IconView, image_list, IMAGE_LIST_ITEM, IMAGE_SIZE, ImageList, ImageView, ZoomBounds,
        industrial, InnerLoading, InterceptScope, InputSimulator, Joystick, JoystickPosition, KeepAwake, KeyboardCapture, Kinder, Knob, Label, Layout,
        LegendPosition, LevelMeter, LightSensor, LINE_COLOR, LineDirection, list_header, LIST_VIEW_ITEM, ListBox, LocalStorage,
        ListHeader, ListItem, ListAnchor, HighlightMode, ListOrientation, LoadMoreAt, ListView, LoadingIndicator, Location, LockScreen, looks,
        LowerPanel, MainMenu, Manometer, MAP_MARKER, MAP_POINT, MapView, markup_plain, markup_runs,
        markup_spans, MarkupSpan, MarkupTable, MediaCard, Memo, MenuItem, message_dlg, MessageDialog,
        MessageStatus, MotionSensor, Motor, name_color, NavigationDrawer, NavigationRail, Network, Nfc,
        NFC_RECORD, NodeGraph, Notification, NOTIFICATION_BUTTON, NOTIFICATION_MESSAGE, NOTIFICATION_REPLY, NotificationEvent, NotificationInputValue, NotificationReply, notify, NotifyAction, NumberBox, OpenDialog,
        OptionGroup, OptionKind, OtpInput, PageControl, Pagination, paint_glass, paint_spinner, PaintCanvas, PAINT_CURSOR, PaintCursor,
        PaintTool, PAIRED_DEVICE, PALETTE_SELECTION, PaletteSelection, Panel, Parallax, parse_events,
        parse_filter, parse_hex, parse_shortcut, parse_time, PERMISSION_ANSWER, PERMISSION_REASON,
        PERMISSION_RESULT, PermissionAnswer, PermissionResult, Permissions, Phone, Picture, PictureInPicture, Pipe, PivotSeparator, PointStyle,
        Popover, PopoverPlacement, PopupEdit, PopupMenu, PropertyInspector, Port, Presence, ProgressBar, ProgressCircle, project,
        prompt, ProximitySensor, Pump, PUSH_BUTTON, PushButtons, PushNotifications, PushTrigger, quasar,
        RadioButton, RadioGroup, RangeSlider, Rating, RecordButton, recorder, Recording, RECORDING_EXTENSION,
        Rectangle, recycler, register, RenderSettings, RICH_EDITOR_TOOLBAR, RichBlock, RichBlockKind,
        RichEditor, RichFormat, Ringtone, RowSource, SaveDialog, Screen, ScreenItem, ScreenLayout, scroll_bar,
        ScrollAlign, ScrollBarMode, ScrollBox, search, SeekBar, SegmentedControl, SelectionMode, SelectorSwitch, Series, ElevatedExit, FirewallChange, ServiceEvents, ServiceSession, ServiceSessionChange, ServiceTypes,
        SeriesFill, SeriesKind, set_dialog_icon, set_prompt_required, SevenSegment, ShadowEditor, shapes,
        SHARED_CONTENT, SharedContent, show_message, SideSheet, SignalLight, SignalState, Silo, Sizer,
        SkeletonLoader, SlideItem, SmoothScroll, SnackAction, Snackbar, snackbar, SpeedDial, SpinnerKind,
        SplitButton, Splitter, StatusBar, Stepper, SUGGESTION, SUGGESTION_PICK, SuggestionPick, SwipeAction, Switch, Symbol, SyncEvent,
        SyncKind, syntax, SystemBars, SYSTEM_CALL_AUDIO, SYSTEM_CALL_DTMF, SYSTEM_CALL_END, SYSTEM_CALL_HOLD, SystemCall, SystemCallAudio, SystemCallDtmf,
        SystemCallEnd, SystemCallHold, Tab, TabControl, TabDrop, TabItem, TableSeparator, TabMove, TabPosition,
        TabStrip, TankLevel, Taskbar, TEXT_EFFECT, TEXT_RANGE, TEXT_RECT, TEXT_STYLE_RANGE, textmate, textmate_theme, Thermometer, TimeEdit, Timeline,
        TimePicker, Timer, TimingEditor, TitleAlign, TitleBar, toast, ToastKind, ToastStack, ToolBar, TOPMOST_LOST, TopmostLost,
        TrackBar, trader, TrayIcon, BadgePosition, BalloonStyle, GlobalHotkey, TREE_NODE, TreeLeafLayout, TreeNodeRects, TreeView, unproject, UpDown,
        Uploader, UrlScheme, SchemeRegister, validate_form, ValueFormat, Valve, ValveState, Vibration, VirtualList,
        WakeAppAction, Waveform, WheelPicker, window_state_commands, WindowCorners, WindowSettings,
        WindowSettingsScope, WindowShape, WindowState, Wire,
    };
    pub use crate::UiExt;
    pub use aylis_core::*;
    // Do `aylis_core::*`, as que também são registros do acesso tipado (o mesmo motivo): a
    // importação privada esconde o nome do `*` público (`aylis::core::JumpTask` e
    // `aylis::core::LockKeys` seguem valendo).
    #[allow(unused_imports, hidden_glob_reexports)]
    use aylis_core::{JumpTask, LockKeys, ThumbButton};
    #[cfg(feature = "data")]
    pub use aylis_data::{
        ApplyMode, ApplyResult, Change, ChangeKind, ClientDataSet, DataSet, DataSource, Date, DateTime, Decimal, Delta, Field, FieldKind, FieldType,
        Rounding, RowBatch, Time, Value as DataValue, data_set, view,
        FieldValue, GetTextRequest, MasterChange, ServerQuery, SetTextRequest,
    };
    #[cfg(feature = "dbcontrols")]
    pub use aylis_dbcontrols::{BandKind, Column, ColumnKind, ColumnLayout, DBChart, DBImage, DataGrid, DataNavigator, DataRepeater, GridColumn, HorizontalWheel, NavButton, NavButtons};
    #[cfg(feature = "media")]
    pub use aylis_core::platform::AudioContent;
    #[cfg(feature = "media")]
    pub use aylis_media::{AudioFocusChange, AudioLevels, AudioSpectrum, PacketAudioCodec, PacketContainer, PacketRecorder, PacketVideoCodec, RecordFormat, VideoPacketDecoder, CameraQuality, CaptureCursor, ScreenCapture, ScreenSource, MediaInfo, MediaPlayer, MediaTagsInfo, MediaSession, Playlist, RepeatMode, ScopeKind, SpectrumStyle, VideoDecode, VideoPlayer, VideoScope};
    #[cfg(feature = "vector")]
    pub use aylis_vector::{Lottie, Svg};
    #[cfg(feature = "markdown")]
    pub use aylis_markdown::{CsvSeparator, Markdown};
    #[cfg(feature = "docview")]
    pub use aylis_docview::DocViewer;
    #[cfg(feature = "webview")]
    pub use aylis_webview::WebView;
    #[cfg(feature = "3d")]
    pub use aylis_3d::Model3D;
    #[cfg(feature = "mcp")]
    pub use aylis_automation::mcp::{McpPrompt, McpResource, McpResult, McpServer, McpTool};
    #[cfg(feature = "api")]
    pub use aylis_api::{ApiAccess, ApiAuth, ApiAuthModes, ApiBusy, ApiCacheBy, ApiCompression, ApiCompressionChoice, ApiContext, ApiCredentials, ApiDocs, ApiError, ApiFiles, ApiFilesSource, ApiInherit, ApiLog, ApiMethod, ApiMethods, ApiModule, ApiOpenId, ApiRateBy, ApiRepeat, ApiResponse, ApiRoute, ApiRouteKind, ApiServer, ApiStats, ApiTable, ApiTableActions, ApiTask, ApiTokens, ApiUser};
    #[cfg(all(feature = "api", not(target_arch = "wasm32")))]
    pub use aylis_api::{ApiChange, ApiChangeKind, ApiFile, ApiMessage, ApiSocket, ApiSockets};
    #[cfg(feature = "db")]
    pub use aylis_db::{Database, Db, DbError, DbErrorKind, DbIsolation, DbLog, DbPool, DbRow, DbStatementLog, DbTls, FirebirdDriver, MySqlDriver, OracleDriver, PostgresDriver, SqlServerDriver, SqliteDriver};
    #[cfg(feature = "http")]
    pub use aylis_core::providers::{HttpRequest, HttpResponse};
    #[cfg(feature = "http")]
    pub use aylis_providers::net::{HttpClient, HttpError, HttpErrorKind, HttpProgress, HttpProxy, HttpRequestQuery, HttpResult};
    #[cfg(feature = "providers")]
    pub use aylis_providers::{RecognitionError, RecognizedLine, RecognizedText, RecognizedWord, TesseractOcr, TextRecognizer, WindowsOcr};
    #[cfg(feature = "providers")]
    pub use aylis_core::providers::ml::{
        AgentCall, BarcodeContent, BarcodeFormat, BarcodeFormats, BarcodeResult, BodyPart, BodyPoint, DecisionAnswer, DecisionResult, DetectedFace, DetectedObject,
        DetectionMode, DocumentScanMode, DocumentScanResult, EmbeddingResult, EmbeddingTask, EntityKind, EntityKinds, EntityResult, EnumSet, FaceContour, FaceLandmark,
        FaceMeshResult, FaceOutline, FacePart, FaceResult, FinishReason, FrameProvider, GeneratedResult, ImageLabel, ImageSubject, InkCandidate, InkResult, LabelResult,
        LanguageCandidate, LanguageResult, MeshFace, MeshPoint, MlAnswer, MlAudio, MlFailure, MlJob, MlMask, MlModelFile, MlPartial, MlPoint, MlProgress, MlProvider,
        MlRequest, MlRunner, MlTask, ModelAction, ModelPreference, ModelResult, ModelState, ModelsResult, ObjectResult, PartialText, PoseResult, ProofreadInput,
        QuestionKind, ReplyResult, RewriteStyle, ScannedBarcode, SegmentResult, SpeechMode, SpeechResult, SpeechVoice, SpokenWord, SummaryInput, SummaryLength,
        TextEntity, TextResult, TranslationResult, VoicesResult,
    };
    #[cfg(feature = "providers")]
    pub use aylis_providers::ml::{
        BarcodeScanner, CodeScanner, DecisionModel, DocumentScanner, EntityExtractor, FaceDetector, FaceMeshDetector, ImageDescriber, ImageLabeler, InkRecognizer,
        LanguageAgent, LanguageIdentifier, LanguageModel, MlKitModels, MlKitOcr, MlKitProvider, ObjectDetector, OcrScript, PoseDetector, RxingProvider, SelfieSegmenter, SmartReply,
        SpeechRecognizer, SpeechSynthesizer, SpeechTranslator, SubjectSegmenter, TextEmbedder, TextProofreader, TextRewriter, TextSummarizer, Translator,
    };
    #[cfg(feature = "http")]
    pub use aylis_providers::net::events::{EventStreamClient, EventStreamClose, ServerEvent};
    #[cfg(feature = "http")]
    pub use aylis_providers::net::api_client::{ApiCall, ApiFault};
    #[cfg(feature = "websocket")]
    pub use aylis_providers::net::{WebSocketClient, WebSocketClose};
    #[cfg(feature = "update")]
    pub use aylis_providers::update::{UpdateInfo, Updater};
    #[cfg(feature = "docview")]
    pub use aylis_docview::DocErrorKind;
    #[cfg(feature = "providers")]
    pub use aylis_providers::OfficeConverter;
    #[cfg(feature = "providers")]
    pub use aylis_providers::{SystemSpellChecker, WordListSpellChecker};
    #[cfg(feature = "hunspell")]
    pub use aylis_providers::HunspellSpellChecker;

    pub use crate::Application;
    // As constantes dos ícones no lugar do `aylis_core::icons` do `*` (o leitor dos pacotes
    // segue em `aylis::core::icons`): `icons::material::ADD` com o prelude.
    pub use aylis_icons::IconRef;
    pub use aylis_icons as icons;
}

/// Uma função por classe que pode aparecer num form, que registra só ela
/// (`aylis::classes::Button(&mut ui)`). O registro gerado pelo `build.rs` do projeto
/// ([`aylis_build::CLASSES`]) chama só as das classes usadas: como as outras nunca são
/// citadas, o linker deixa o código delas de fora.
#[allow(non_snake_case)]
pub mod classes {
    use aylis_core::Ui;

    macro_rules! classes {
        ($( $(#[$m:meta])* $name:ident: $ty:ty => $category:literal ),* $(,)?) => {
            $(
                $(#[$m])*
                #[doc = concat!("Registra a classe `", stringify!($name), "`.")]
                pub fn $name(ui: &mut Ui) {
                    ui.register_class::<$ty>($category);
                }
            )*
        };
    }

    classes! {
        #[cfg(feature = "ui")] Form: aylis_controls::Form => "Standard",
        #[cfg(feature = "ui")] Label: aylis_controls::Label => "Standard",
        #[cfg(feature = "ui")] Button: aylis_controls::Button => "Standard",
        #[cfg(feature = "ui")] Edit: aylis_controls::Edit => "Standard",
        #[cfg(feature = "ui")] CheckBox: aylis_controls::CheckBox => "Standard",
        #[cfg(feature = "ui")] RadioButton: aylis_controls::RadioButton => "Standard",
        #[cfg(feature = "ui")] Switch: aylis_controls::Switch => "Standard",
        #[cfg(feature = "ui")] ProgressBar: aylis_controls::ProgressBar => "Standard",
        #[cfg(feature = "ui")] Panel: aylis_controls::Panel => "Standard",
        #[cfg(feature = "ui")] Layout: aylis_controls::Layout => "Layouts",
        #[cfg(feature = "ui")] Frame: aylis_controls::Frame => "Layouts",
        #[cfg(feature = "ui")] Rectangle: aylis_controls::Rectangle => "Shapes",
        #[cfg(feature = "ui")] Ellipse: aylis_controls::shapes::Ellipse => "Shapes",
        #[cfg(feature = "ui")] Circle: aylis_controls::shapes::Circle => "Shapes",
        #[cfg(feature = "ui")] Line: aylis_controls::shapes::Line => "Shapes",
        #[cfg(feature = "ui")] Polygon: aylis_controls::shapes::Polygon => "Shapes",
        #[cfg(feature = "ui")] Star: aylis_controls::shapes::Star => "Shapes",
        #[cfg(feature = "ui")] Pie: aylis_controls::shapes::Pie => "Shapes",
        #[cfg(feature = "ui")] Arc: aylis_controls::shapes::Arc => "Shapes",
        #[cfg(feature = "ui")] Path: aylis_controls::shapes::PathShape => "Shapes",
        DataModule: aylis_controls_system::DataModule => "Standard",
        #[cfg(feature = "ui")] VirtualList: aylis_controls::VirtualList => "Additional",
        #[cfg(feature = "ui")] ListHeader: aylis_controls::ListHeader => "Additional",
        #[cfg(feature = "ui")] ImageList: aylis_controls::ImageList => "Additional",
        #[cfg(feature = "ui")] KpiCard: aylis_controls::bi::KpiCard => "BI",
        #[cfg(feature = "ui")] PivotTable: aylis_controls::bi::PivotTable => "BI",
        #[cfg(feature = "ui")] Slicer: aylis_controls::bi::Slicer => "BI",
        #[cfg(feature = "ui")] ChoroplethMap: aylis_controls::bi::ChoroplethMap => "BI",
        #[cfg(feature = "ui")] CandleChart: aylis_controls::trader::CandleChart => "Trader",
        #[cfg(feature = "ui")] OrderBook: aylis_controls::trader::OrderBook => "Trader",
        #[cfg(feature = "ui")] DepthChart: aylis_controls::trader::DepthChart => "Trader",
        #[cfg(feature = "ui")] TickerTape: aylis_controls::trader::TickerTape => "Trader",
        #[cfg(feature = "ui")] Watchlist: aylis_controls::trader::Watchlist => "Trader",
        #[cfg(feature = "ui")] TimeAndSales: aylis_controls::trader::TimeAndSales => "Trader",
        #[cfg(feature = "ui")] ComboBox: aylis_controls::ComboBox => "Standard",
        #[cfg(feature = "ui")] ScrollBox: aylis_controls::ScrollBox => "Layouts",
        #[cfg(feature = "ui")] Splitter: aylis_controls::Splitter => "Layouts",
        #[cfg(feature = "ui")] Image: aylis_controls::ImageView => "Standard",
        #[cfg(feature = "ui")] MainMenu: aylis_controls::MainMenu => "Menus",
        #[cfg(feature = "ui")] PopupMenu: aylis_controls::PopupMenu => "Menus",
        #[cfg(feature = "ui")] MenuItem: aylis_controls::MenuItem => "Menus",
        #[cfg(feature = "ui")] Memo: aylis_controls::Memo => "Standard",
        #[cfg(feature = "ui")] BlockEditor: aylis_controls::BlockEditor => "Standard",
        #[cfg(feature = "ui")] CodeEditor: aylis_controls::CodeEditor => "Standard",
        #[cfg(feature = "ui")] TabStrip: aylis_controls::TabStrip => "Layouts",
        #[cfg(feature = "ui")] NumberBox: aylis_controls::NumberBox => "Standard",
        #[cfg(feature = "ui")] TrackBar: aylis_controls::TrackBar => "Standard",
        #[cfg(feature = "ui")] ListBox: aylis_controls::ListBox => "Standard",
        #[cfg(feature = "ui")] RadioGroup: aylis_controls::RadioGroup => "Standard",
        #[cfg(feature = "ui")] GroupBox: aylis_controls::GroupBox => "Standard",
        #[cfg(feature = "ui")] DateEdit: aylis_controls::DateEdit => "Additional",
        #[cfg(feature = "ui")] TimeEdit: aylis_controls::TimeEdit => "Additional",
        #[cfg(feature = "ui")] DateTimeEdit: aylis_controls::DateTimeEdit => "Additional",
        #[cfg(feature = "ui")] Popover: aylis_controls::Popover => "Menus",
        #[cfg(feature = "ui")] Calendar: aylis_controls::Calendar => "Additional",
        #[cfg(feature = "ui")] ListView: aylis_controls::ListView => "Additional",
        #[cfg(feature = "ui")] TreeView: aylis_controls::TreeView => "Additional",
        #[cfg(feature = "ui")] Chart: aylis_controls::Chart => "Additional",
        #[cfg(feature = "ui")] ChartSync: aylis_controls::ChartSync => "Additional",
        #[cfg(feature = "ui")] TabControl: aylis_controls::TabControl => "Layouts",
        #[cfg(feature = "ui")] TabItem: aylis_controls::TabItem => "Layouts",
        #[cfg(feature = "ui")] Expander: aylis_controls::Expander => "Layouts",
        #[cfg(feature = "ui")] StatusBar: aylis_controls::StatusBar => "Layouts",
        #[cfg(feature = "ui")] ToolBar: aylis_controls::ToolBar => "Layouts",
        Timer: aylis_controls_system::Timer => "System",
        FrameTimer: aylis_controls_system::FrameTimer => "System",
        #[cfg(feature = "ui")] DragImage: aylis_controls::DragImage => "System",
        ApplicationEvents: aylis_controls_system::ApplicationEvents => "System",
        ServiceEvents: aylis_controls_system::ServiceEvents => "System",
        EventInterceptor: aylis_controls_system::EventInterceptor => "System",
        #[cfg(feature = "ui")] RenderSettings: aylis_controls::RenderSettings => "System",
        #[cfg(feature = "ui")] WindowSettings: aylis_controls::WindowSettings => "System",
        FolderWatcher: aylis_controls_system::FolderWatcher => "System",
        ProcessWatcher: aylis_controls_system::ProcessWatcher => "System",
        HelperProcess: aylis_controls_system::HelperProcess => "System",
        #[cfg(feature = "ui")] OpenDialog: aylis_controls::OpenDialog => "System",
        #[cfg(feature = "ui")] SaveDialog: aylis_controls::SaveDialog => "System",
        #[cfg(feature = "ui")] Clipboard: aylis_controls::Clipboard => "System",
        #[cfg(feature = "ui")] Permissions: aylis_controls::Permissions => "System",
        #[cfg(feature = "ui")] Biometrics: aylis_controls::Biometrics => "System",
        #[cfg(feature = "ui")] LocalStorage: aylis_controls::LocalStorage => "System",
        #[cfg(feature = "ui")] AppLink: aylis_controls::AppLink => "System",
        #[cfg(feature = "ui")] UrlScheme: aylis_controls::UrlScheme => "System",
        #[cfg(feature = "ui")] KeyboardCapture: aylis_controls::KeyboardCapture => "System",
        #[cfg(feature = "ui")] InputSimulator: aylis_controls::InputSimulator => "System",
        #[cfg(feature = "ui")] VirtualFiles: aylis_controls::VirtualFiles => "System",
        #[cfg(feature = "ui")] SystemBars: aylis_controls::SystemBars => "Device",
        #[cfg(feature = "ui")] Location: aylis_controls::Location => "Device",
        #[cfg(feature = "ui")] Battery: aylis_controls::Battery => "Device",
        #[cfg(feature = "ui")] Network: aylis_controls::Network => "Device",
        #[cfg(feature = "ui")] MotionSensor: aylis_controls::MotionSensor => "Device",
        #[cfg(feature = "ui")] Compass: aylis_controls::Compass => "Device",
        #[cfg(feature = "ui")] ProximitySensor: aylis_controls::ProximitySensor => "Device",
        #[cfg(feature = "ui")] LightSensor: aylis_controls::LightSensor => "Device",
        #[cfg(feature = "ui")] Vibration: aylis_controls::Vibration => "Device",
        #[cfg(feature = "ui")] Gamepad: aylis_controls::Gamepad => "Device",
        #[cfg(feature = "ui")] Screen: aylis_controls::Screen => "Device",
        #[cfg(feature = "ui")] BackgroundService: aylis_controls::BackgroundService => "Device",
        #[cfg(feature = "ui")] Phone: aylis_controls::Phone => "Device",
        #[cfg(feature = "ui")] LockScreen: aylis_controls::LockScreen => "Device",
        #[cfg(feature = "ui")] Nfc: aylis_controls::Nfc => "Device",
        #[cfg(feature = "ui")] Bluetooth: aylis_controls::Bluetooth => "Device",
        #[cfg(feature = "ui")] PushNotifications: aylis_controls::PushNotifications => "Device",
        #[cfg(feature = "ui")] PushTrigger: aylis_controls::PushTrigger => "Device",
        #[cfg(feature = "ui")] NotifyAction: aylis_controls::NotifyAction => "Device",
        #[cfg(feature = "ui")] PictureInPicture: aylis_controls::PictureInPicture => "Device",
        #[cfg(feature = "ui")] SystemCall: aylis_controls::SystemCall => "Device",
        #[cfg(feature = "ui")] AnimatedText: aylis_controls::AnimatedText => "Standard",
        FloatAnimation: aylis_core::FloatAnimation => "Animations",
        ColorAnimation: aylis_core::ColorAnimation => "Animations",
        #[cfg(feature = "ui")] Icon: aylis_controls::IconView => "Standard",
        #[cfg(feature = "ui")] Badge: aylis_controls::Badge => "Additional",
        #[cfg(feature = "ui")] Banner: aylis_controls::Banner => "Additional",
        #[cfg(feature = "ui")] Avatar: aylis_controls::Avatar => "Additional",
        #[cfg(feature = "ui")] SegmentedControl: aylis_controls::SegmentedControl => "Standard",
        #[cfg(feature = "ui")] ActivityIndicator: aylis_controls::ActivityIndicator => "Additional",
        #[cfg(feature = "ui")] Breadcrumb: aylis_controls::Breadcrumb => "Additional",
        #[cfg(feature = "ui")] PropertyInspector: aylis_controls::PropertyInspector => "Additional",
        #[cfg(feature = "ui")] HotkeyEdit: aylis_controls::HotkeyEdit => "Additional",
        #[cfg(feature = "ui")] DirectionPad: aylis_controls::DirectionPad => "Additional",
        #[cfg(feature = "ui")] Joystick: aylis_controls::Joystick => "Additional",
        #[cfg(feature = "ui")] LevelMeter: aylis_controls::LevelMeter => "Media",
        #[cfg(feature = "ui")] RecordButton: aylis_controls::RecordButton => "Media",
        #[cfg(feature = "ui")] ScreenLayout: aylis_controls::ScreenLayout => "Media",
        #[cfg(feature = "ui")] MediaCard: aylis_controls::MediaCard => "Media",
        #[cfg(feature = "ui")] FrameView: aylis_controls::FrameView => "Media",
        #[cfg(feature = "ui")] CropBox: aylis_controls::CropBox => "Media",
        #[cfg(feature = "ui")] SeekBar: aylis_controls::SeekBar => "Media",
        #[cfg(feature = "ui")] PaintCanvas: aylis_controls::PaintCanvas => "Additional",
        #[cfg(feature = "ui")] NodeGraph: aylis_controls::NodeGraph => "Additional",
        #[cfg(feature = "ui")] ChatView: aylis_controls::ChatView => "Additional",
        #[cfg(feature = "ui")] Waveform: aylis_controls::Waveform => "Media",
        #[cfg(feature = "ui")] Card: aylis_controls::Card => "Quasar",
        #[cfg(feature = "ui")] Knob: aylis_controls::Knob => "Quasar",
        #[cfg(feature = "ui")] InnerLoading: aylis_controls::InnerLoading => "Quasar",
        #[cfg(feature = "ui")] MarkupTable: aylis_controls::MarkupTable => "Quasar",
        #[cfg(feature = "ui")] SlideItem: aylis_controls::SlideItem => "Quasar",
        #[cfg(feature = "ui")] Parallax: aylis_controls::Parallax => "Quasar",
        #[cfg(feature = "ui")] Uploader: aylis_controls::Uploader => "Quasar",
        #[cfg(feature = "ui")] PopupEdit: aylis_controls::PopupEdit => "Quasar",
        #[cfg(feature = "ui")] OptionGroup: aylis_controls::OptionGroup => "Quasar",
        #[cfg(feature = "ui")] AjaxBar: aylis_controls::AjaxBar => "Quasar",
        #[cfg(feature = "ui")] ChatBubble: aylis_controls::ChatBubble => "Quasar",
        #[cfg(feature = "ui")] RichEditor: aylis_controls::RichEditor => "Quasar",
        #[cfg(feature = "ui")] GridLayout: aylis_controls::GridLayout => "Layouts",
        #[cfg(feature = "ui")] FlowLayout: aylis_controls::FlowLayout => "Layouts",
        #[cfg(feature = "ui")] Divider: aylis_controls::Divider => "Layouts",
        #[cfg(feature = "ui")] NavigationDrawer: aylis_controls::NavigationDrawer => "Layouts",
        #[cfg(feature = "ui")] BottomNavigation: aylis_controls::BottomNavigation => "Layouts",
        #[cfg(feature = "ui")] FormStack: aylis_controls::FormStack => "Layouts",
        #[cfg(feature = "ui")] BottomSheet: aylis_controls::BottomSheet => "Layouts",
        #[cfg(feature = "ui")] Carousel: aylis_controls::Carousel => "Layouts",
        #[cfg(feature = "ui")] Chip: aylis_controls::Chip => "Standard",
        #[cfg(feature = "ui")] ChipGroup: aylis_controls::ChipGroup => "Standard",
        #[cfg(feature = "ui")] Rating: aylis_controls::Rating => "Standard",
        #[cfg(feature = "ui")] RangeSlider: aylis_controls::RangeSlider => "Standard",
        #[cfg(feature = "ui")] OtpInput: aylis_controls::OtpInput => "Additional",
        #[cfg(feature = "ui")] SplitButton: aylis_controls::SplitButton => "Standard",
        #[cfg(feature = "ui")] ColorPicker: aylis_controls::ColorPicker => "Additional",
        #[cfg(feature = "ui")] ColorEdit: aylis_controls::ColorEdit => "Additional",
        #[cfg(feature = "ui")] FileInput: aylis_controls::FileInput => "Additional",
        #[cfg(feature = "ui")] FileDropZone: aylis_controls::FileDropZone => "Additional",
        #[cfg(feature = "ui")] Snackbar: aylis_controls::Snackbar => "Additional",
        #[cfg(feature = "ui")] SkeletonLoader: aylis_controls::SkeletonLoader => "Additional",
        #[cfg(feature = "ui")] ProgressCircle: aylis_controls::ProgressCircle => "Standard",
        #[cfg(feature = "ui")] EmptyState: aylis_controls::EmptyState => "Additional",
        #[cfg(feature = "ui")] ToastStack: aylis_controls::ToastStack => "Additional",
        #[cfg(feature = "ui")] Pagination: aylis_controls::Pagination => "Additional",
        #[cfg(feature = "ui")] Stepper: aylis_controls::Stepper => "Additional",
        #[cfg(feature = "ui")] Timeline: aylis_controls::Timeline => "Additional",
        #[cfg(feature = "ui")] SpeedDial: aylis_controls::SpeedDial => "Additional",
        #[cfg(feature = "ui")] AvatarGroup: aylis_controls::AvatarGroup => "Additional",
        #[cfg(feature = "ui")] EventCalendar: aylis_controls::EventCalendar => "Additional",
        #[cfg(feature = "ui")] CommandPalette: aylis_controls::CommandPalette => "Additional",
        #[cfg(feature = "ui")] TimePicker: aylis_controls::TimePicker => "Additional",
        #[cfg(feature = "ui")] AppBar: aylis_controls::AppBar => "Layouts",
        #[cfg(feature = "ui")] NavigationRail: aylis_controls::NavigationRail => "Layouts",
        #[cfg(feature = "ui")] SideSheet: aylis_controls::SideSheet => "Layouts",
        #[cfg(feature = "ui")] PageControl: aylis_controls::PageControl => "Additional",
        #[cfg(feature = "ui")] EmojiPicker: aylis_controls::EmojiPicker => "Additional",
        #[cfg(feature = "ui")] MapView: aylis_controls::MapView => "Additional",
        #[cfg(feature = "ui")] FpsMeter: aylis_controls::FpsMeter => "Additional",
        #[cfg(feature = "ui")] TitleBar: aylis_controls::TitleBar => "Additional",
        #[cfg(feature = "ui")] TrayIcon: aylis_controls::TrayIcon => "System",
        #[cfg(feature = "ui")] GlobalHotkey: aylis_controls::GlobalHotkey => "System",
        #[cfg(feature = "ui")] Notification: aylis_controls::Notification => "System",
        #[cfg(feature = "ui")] MessageDialog: aylis_controls::MessageDialog => "System",
        #[cfg(feature = "ui")] EventRecorder: aylis_controls::EventRecorder => "System",
        #[cfg(feature = "ui")] Analytics: aylis_controls::Analytics => "System",
        #[cfg(feature = "ui")] Taskbar: aylis_controls::Taskbar => "System",
        #[cfg(feature = "ui")] UpDown: aylis_controls::UpDown => "Standard",
        #[cfg(feature = "ui")] WheelPicker: aylis_controls::WheelPicker => "Additional",
        #[cfg(feature = "ui")] ButtonGroup: aylis_controls::ButtonGroup => "Standard",
        #[cfg(feature = "ui")] Gauge: aylis_controls::Gauge => "Additional",
        #[cfg(feature = "ui")] ActivityRings: aylis_controls::ActivityRings => "Additional",
        #[cfg(feature = "ui")] LoadingIndicator: aylis_controls::LoadingIndicator => "Additional",
        #[cfg(feature = "ui")] AngleDial: aylis_controls::AngleDial => "Additional",
        #[cfg(feature = "ui")] ShadowEditor: aylis_controls::ShadowEditor => "Additional",
        #[cfg(feature = "ui")] EasingEditor: aylis_controls::EasingEditor => "Additional",
        #[cfg(feature = "ui")] TimingEditor: aylis_controls::TimingEditor => "Additional",
        #[cfg(feature = "data")] ClientDataSet: aylis_data::ClientDataSet => "Data",
        #[cfg(feature = "data")] Field: aylis_data::Field => "Data",
        #[cfg(feature = "data")] DataSource: aylis_data::DataSource => "Data",
        #[cfg(feature = "dbcontrols")] DataNavigator: aylis_dbcontrols::DataNavigator => "Data Controls",
        #[cfg(feature = "dbcontrols")] DataGrid: aylis_dbcontrols::DataGrid => "Data Controls",
        #[cfg(feature = "dbcontrols")] Column: aylis_dbcontrols::Column => "Data Controls",
        #[cfg(feature = "dbcontrols")] DBImage: aylis_dbcontrols::DBImage => "Data Controls",
        #[cfg(feature = "dbcontrols")] DataRepeater: aylis_dbcontrols::DataRepeater => "Data Controls",
        #[cfg(feature = "dbcontrols")] DBChart: aylis_dbcontrols::DBChart => "Data Controls",
        #[cfg(feature = "dbcontrols")] Report: aylis_dbcontrols::Report => "Reports",
        #[cfg(feature = "dbcontrols")] ReportBand: aylis_dbcontrols::ReportBand => "Reports",
        #[cfg(feature = "dbcontrols")] ReportPreview: aylis_dbcontrols::ReportPreview => "Reports",
        #[cfg(feature = "providers")] Barcode: aylis_providers::Barcode => "Reports",
        #[cfg(feature = "providers")] Export: aylis_providers::Export => "Data",
        #[cfg(feature = "providers")] AylisBarcodeProvider: aylis_providers::AylisBarcodeProvider => "Providers",
        #[cfg(feature = "providers")] CsvProvider: aylis_providers::CsvProvider => "Providers",
        #[cfg(feature = "providers")] XlsxProvider: aylis_providers::XlsxProvider => "Providers",
        #[cfg(feature = "pdf")] KrillaPdfProvider: aylis_providers::KrillaPdfProvider => "Providers",
        #[cfg(feature = "providers")] TileServerProvider: aylis_providers::TileServerProvider => "Providers",
        #[cfg(feature = "providers")] OleObject: aylis_providers::OleObject => "System",
        #[cfg(feature = "providers")] WmiQuery: aylis_providers::WmiQuery => "System",
        #[cfg(feature = "providers")] TextRecognizer: aylis_providers::TextRecognizer => "System",
        #[cfg(feature = "providers")] WindowsOcr: aylis_providers::WindowsOcr => "Providers",
        #[cfg(feature = "providers")] TesseractOcr: aylis_providers::TesseractOcr => "Providers",
        #[cfg(feature = "providers")] MlKitOcr: aylis_providers::ml::MlKitOcr => "Providers",
        #[cfg(feature = "providers")] MlKitProvider: aylis_providers::ml::MlKitProvider => "Providers",
        #[cfg(feature = "providers")] RxingProvider: aylis_providers::ml::RxingProvider => "Providers",
        #[cfg(feature = "providers")] BarcodeScanner: aylis_providers::ml::BarcodeScanner => "Machine Learning",
        #[cfg(feature = "providers")] FaceDetector: aylis_providers::ml::FaceDetector => "Machine Learning",
        #[cfg(feature = "providers")] FaceMeshDetector: aylis_providers::ml::FaceMeshDetector => "Machine Learning",
        #[cfg(feature = "providers")] ImageLabeler: aylis_providers::ml::ImageLabeler => "Machine Learning",
        #[cfg(feature = "providers")] ObjectDetector: aylis_providers::ml::ObjectDetector => "Machine Learning",
        #[cfg(feature = "providers")] PoseDetector: aylis_providers::ml::PoseDetector => "Machine Learning",
        #[cfg(feature = "providers")] SelfieSegmenter: aylis_providers::ml::SelfieSegmenter => "Machine Learning",
        #[cfg(feature = "providers")] SubjectSegmenter: aylis_providers::ml::SubjectSegmenter => "Machine Learning",
        #[cfg(feature = "providers")] InkRecognizer: aylis_providers::ml::InkRecognizer => "Machine Learning",
        #[cfg(feature = "providers")] LanguageIdentifier: aylis_providers::ml::LanguageIdentifier => "Machine Learning",
        #[cfg(feature = "providers")] Translator: aylis_providers::ml::Translator => "Machine Learning",
        #[cfg(feature = "providers")] SmartReply: aylis_providers::ml::SmartReply => "Machine Learning",
        #[cfg(feature = "providers")] EntityExtractor: aylis_providers::ml::EntityExtractor => "Machine Learning",
        #[cfg(feature = "providers")] DocumentScanner: aylis_providers::ml::DocumentScanner => "Machine Learning",
        #[cfg(feature = "providers")] CodeScanner: aylis_providers::ml::CodeScanner => "Machine Learning",
        #[cfg(feature = "providers")] LanguageModel: aylis_providers::ml::LanguageModel => "Machine Learning",
        #[cfg(feature = "providers")] LanguageAgent: aylis_providers::ml::LanguageAgent => "Machine Learning",
        #[cfg(feature = "providers")] DecisionModel: aylis_providers::ml::DecisionModel => "Machine Learning",
        #[cfg(feature = "providers")] ImageDescriber: aylis_providers::ml::ImageDescriber => "Machine Learning",
        #[cfg(feature = "providers")] TextSummarizer: aylis_providers::ml::TextSummarizer => "Machine Learning",
        #[cfg(feature = "providers")] TextProofreader: aylis_providers::ml::TextProofreader => "Machine Learning",
        #[cfg(feature = "providers")] TextRewriter: aylis_providers::ml::TextRewriter => "Machine Learning",
        #[cfg(feature = "providers")] SpeechRecognizer: aylis_providers::ml::SpeechRecognizer => "Machine Learning",
        #[cfg(feature = "providers")] SpeechTranslator: aylis_providers::ml::SpeechTranslator => "Machine Learning",
        #[cfg(feature = "providers")] SpeechSynthesizer: aylis_providers::ml::SpeechSynthesizer => "Machine Learning",
        #[cfg(feature = "providers")] TextEmbedder: aylis_providers::ml::TextEmbedder => "Machine Learning",
        #[cfg(feature = "providers")] OfficeConverter: aylis_providers::OfficeConverter => "Providers",
        #[cfg(feature = "providers")] SystemSpellChecker: aylis_providers::SystemSpellChecker => "Providers",
        #[cfg(feature = "providers")] WordListSpellChecker: aylis_providers::WordListSpellChecker => "Providers",
        #[cfg(feature = "hunspell")] HunspellSpellChecker: aylis_providers::HunspellSpellChecker => "Providers",
        #[cfg(feature = "update")] Updater: aylis_providers::Updater => "System",
        #[cfg(feature = "media")] MediaPlayer: aylis_media::MediaPlayer => "Media",
        #[cfg(feature = "media")] VideoPlayer: aylis_media::VideoPlayer => "Media",
        #[cfg(feature = "media")] Microphone: aylis_media::Microphone => "Media",
        #[cfg(feature = "media")] ScreenCapture: aylis_media::ScreenCapture => "Media",
        #[cfg(feature = "media")] AudioLevels: aylis_media::AudioLevels => "Media",
        #[cfg(feature = "media")] AudioOutput: aylis_media::AudioOutput => "Media",
        #[cfg(feature = "media")] Sound: aylis_media::Sound => "Media",
        #[cfg(feature = "media")] AudioMixer: aylis_media::AudioMixer => "Media",
        #[cfg(feature = "media")] CameraView: aylis_media::CameraView => "Media",
        #[cfg(feature = "media")] MediaInfo: aylis_media::MediaInfo => "Media",
        #[cfg(feature = "media")] SymphoniaTagsProvider: aylis_media::SymphoniaTagsProvider => "Providers",
        #[cfg(feature = "media")] Playlist: aylis_media::Playlist => "Media",
        #[cfg(feature = "media")] AudioSpectrum: aylis_media::AudioSpectrum => "Media",
        #[cfg(feature = "media")] VideoScope: aylis_media::VideoScope => "Media",
        #[cfg(feature = "media")] MediaSession: aylis_media::MediaSession => "Media",
        #[cfg(feature = "media")] PacketRecorder: aylis_media::PacketRecorder => "Media",
        #[cfg(feature = "media")] VideoPacketDecoder: aylis_media::VideoPacketDecoder => "Media",
        #[cfg(feature = "media-ffmpeg")] FfmpegPacketDecoder: aylis_media::FfmpegPacketDecoder => "Media",
        #[cfg(feature = "media-tags")] LoftyTagsProvider: aylis_providers::LoftyTagsProvider => "Providers",
        #[cfg(feature = "vector")] Lottie: aylis_vector::Lottie => "Media",
        #[cfg(feature = "vector")] Svg: aylis_vector::Svg => "Additional",
        #[cfg(feature = "markdown")] Markdown: aylis_markdown::Markdown => "Additional",
        #[cfg(feature = "docview")] DocViewer: aylis_docview::DocViewer => "Additional",
        #[cfg(feature = "docview")] HayroPdf: aylis_providers::HayroPdf => "Providers",
        #[cfg(feature = "docview")] CalamineSheets: aylis_providers::CalamineSheets => "Providers",
        #[cfg(feature = "docview")] OfficeText: aylis_providers::OfficeText => "Providers",
        #[cfg(feature = "webview")] WebView: aylis_webview::WebView => "Additional",
        #[cfg(feature = "ui")] Manometer: aylis_controls::Manometer => "Industrial",
        #[cfg(feature = "ui")] Thermometer: aylis_controls::Thermometer => "Industrial",
        #[cfg(feature = "ui")] TankLevel: aylis_controls::TankLevel => "Industrial",
        #[cfg(feature = "ui")] FlowMeter: aylis_controls::FlowMeter => "Industrial",
        #[cfg(feature = "ui")] SevenSegment: aylis_controls::SevenSegment => "Industrial",
        #[cfg(feature = "ui")] SignalLight: aylis_controls::SignalLight => "Industrial",
        #[cfg(feature = "ui")] Valve: aylis_controls::Valve => "Industrial",
        #[cfg(feature = "ui")] Motor: aylis_controls::Motor => "Industrial",
        #[cfg(feature = "ui")] Pump: aylis_controls::Pump => "Industrial",
        #[cfg(feature = "ui")] Conveyor: aylis_controls::Conveyor => "Industrial",
        #[cfg(feature = "ui")] Fan: aylis_controls::Fan => "Industrial",
        #[cfg(feature = "ui")] Silo: aylis_controls::Silo => "Industrial",
        #[cfg(feature = "ui")] EmergencyStop: aylis_controls::EmergencyStop => "Industrial",
        #[cfg(feature = "ui")] SelectorSwitch: aylis_controls::SelectorSwitch => "Industrial",
        #[cfg(feature = "ui")] PushButtons: aylis_controls::PushButtons => "Industrial",
        #[cfg(feature = "ui")] Pipe: aylis_controls::Pipe => "Industrial",
        #[cfg(feature = "ui")] Wire: aylis_controls::Wire => "Electrical",
        #[cfg(feature = "3d")] Model3D: aylis_3d::Model3D => "3D",
        #[cfg(feature = "mcp")] McpServer: aylis_automation::mcp::McpServer => "System",
        #[cfg(feature = "mcp")] McpTool: aylis_automation::mcp::McpTool => "System",
        #[cfg(feature = "mcp")] McpResource: aylis_automation::mcp::McpResource => "System",
        #[cfg(feature = "mcp")] McpPrompt: aylis_automation::mcp::McpPrompt => "System",
        #[cfg(feature = "api")] ApiServer: aylis_api::ApiServer => "System",
        #[cfg(feature = "api")] ApiModule: aylis_api::ApiModule => "System",
        #[cfg(feature = "api")] ApiRoute: aylis_api::ApiRoute => "System",
        #[cfg(feature = "api")] ApiOpenId: aylis_api::ApiOpenId => "System",
        #[cfg(feature = "api")] ApiFiles: aylis_api::ApiFiles => "System",
        #[cfg(feature = "api")] ApiTable: aylis_api::ApiTable => "System",
        #[cfg(feature = "api")] ApiTask: aylis_api::ApiTask => "System",
        #[cfg(feature = "db")] Database: aylis_db::Database => "System",
        #[cfg(feature = "db")] PostgresDriver: aylis_db::PostgresDriver => "Providers",
        #[cfg(feature = "db")] MySqlDriver: aylis_db::MySqlDriver => "Providers",
        #[cfg(feature = "db")] SqlServerDriver: aylis_db::SqlServerDriver => "Providers",
        #[cfg(feature = "db")] FirebirdDriver: aylis_db::FirebirdDriver => "Providers",
        #[cfg(feature = "db")] OracleDriver: aylis_db::OracleDriver => "Providers",
        #[cfg(feature = "db")] SqliteDriver: aylis_db::SqliteDriver => "Providers",
        #[cfg(feature = "http")] HttpClient: aylis_providers::net::HttpClient => "System",
        #[cfg(feature = "http")] EventStreamClient: aylis_providers::net::events::EventStreamClient => "System",
        #[cfg(feature = "http")] AylisHttpProvider: aylis_providers::net::AylisHttpProvider => "Providers",
        #[cfg(feature = "websocket")] WebSocketClient: aylis_providers::net::WebSocketClient => "System",
        #[cfg(feature = "websocket")] AylisWebSocketProvider: aylis_providers::net::AylisWebSocketProvider => "Providers",
    }

    /// Registra a classe `WakeAppAction` e, no desktop, o toque que ela pede (o `ringtone`),
    /// que vem do `aylis-media`.
    #[cfg(feature = "ui")]
    pub fn WakeAppAction(ui: &mut Ui) {
        ui.register_class::<aylis_controls::WakeAppAction>("Device");
        #[cfg(feature = "media")]
        aylis_media::install_ringtone(ui);
    }

    /// O símbolo elétrico, com os subtipos da paleta.
    #[cfg(feature = "ui")]
    pub fn ElectricalSymbol(ui: &mut Ui) {
        ui.register_class::<aylis_controls::ElectricalSymbol>("Electrical");
        for (name, caption) in aylis_controls::industrial::SYMBOLS {
            ui.register_variant("ElectricalSymbol", name, caption, vec![("symbol", aylis_core::PropValue::Enum(name.into()))]);
        }
    }
}

use aylis_core::{ComponentId, Ui};

/// O componente com conteúdo de exemplo (a galeria, as imagens e as demonstrações da documentação).
#[cfg(feature = "ui")]
pub mod samples;
/// O modo sem plataforma (testes e fotos sem janela).
#[cfg(all(feature = "ui", not(target_arch = "wasm32")))]
pub mod headless;
/// Os projetos de console: o laço sem janela (`Application::run_console`).
#[cfg(not(target_arch = "wasm32"))]
pub mod console;
/// Os projetos de serviço: o ciclo do serviço do sistema (`aylis::service::run`).
#[cfg(not(target_arch = "wasm32"))]
pub mod service;
/// Os projetos de biblioteca (DLL): as funções exportadas sem erro nem pânico atravessando.
pub mod library;

mod time_zone;

#[cfg(feature = "dev")]
mod dev;
#[cfg(all(feature = "dev", not(target_arch = "wasm32")))]
#[doc(hidden)]
pub mod dev_memory;

/// Repinta o painel de memória a cada segundo enquanto ele estiver à vista (os números mudam
/// sem nada na tela mudar).
#[cfg(feature = "dev")]
fn refresh_memory_panel(ui: &mut Ui) {
    // Só a janela do painel (o primeiro form aberto): o `invalidate` refazia o layout e
    // repintava inteiras todas as janelas abertas, a cada segundo.
    if ui.memory_panel_visible()
        && let Some(&form) = ui.open_forms().first()
    {
        ui.repaint_window(form);
    }
    ui.set_timeout(1000, refresh_memory_panel);
}

/// Liga o canal de desenvolvimento num `Ui` montado à mão (testes; o
/// app normal faz isso sozinho em `development`, com o alvo embutido).
#[cfg(feature = "dev")]
#[doc(hidden)]
pub fn dev_connect(ui: &Ui, target: aylis_devlink::Target) {
    dev::connect(ui, target, Default::default());
}

pub type Error = Box<dyn std::error::Error>;

/// Solta a trava do `single_instance` do projeto antes de o app relançar a si mesmo (a
/// atualização que troca o exe e abre o novo): a nova abertura passa a ser a primeira. O
/// mesmo que `ui.release_single_instance()`, sem o `Ui` à mão.
#[cfg(feature = "ui")]
pub fn release_single_instance() {
    aylis_platform_winit::release_single_instance();
}

/// Liga ou desliga a abertura do app quando o usuário entra no sistema (a chave `Run` do
/// usuário no Windows, o autostart no Linux, o agente de login no macOS; no celular e no
/// navegador, o erro). A decisão é do app: o Aylis só grava. O mesmo que
/// `ui.set_start_with_login(on)`.
#[cfg(feature = "ui")]
pub fn start_with_login(on: bool) -> Result<(), String> {
    aylis_platform_winit::set_start_with_login(on)
}

/// O app abre sozinho com o login (o registro aponta para este exe).
#[cfg(feature = "ui")]
pub fn starts_with_login() -> bool {
    aylis_platform_winit::start_with_login()
}

/// A versão do app em execução: a que a publicação gravou (a `publish.version` do projeto ou,
/// com `publish.version_from_git_tag`, a da última tag do git no build), a mesma dos dados do
/// `.exe`, do Android e dos pacotes do Linux. Vale em qualquer handler, sem o [`Application`]
/// (que também tem, em `project.version()`). Vazia antes de o app abrir o projeto.
pub fn app_version() -> String {
    aylis_core::providers::app_version()
}

/// A mensagem de um erro que impede o app de continuar, mostrada quando não há [`Application`]
/// nem `Ui` (o projeto não abriu, a configuração está quebrada, a placa de vídeo recusou): uma
/// janela própria do Aylis só com a caixa de erro (a mesma do `MessageDialog`, com o tema
/// padrão), que espera o OK. Sem a janela (sem tela, o laço de janelas já usado neste processo),
/// a mensagem vai para o stderr. Nunca a caixa do sistema. Chame no lugar do `eprintln!` antes
/// de sair com erro.
#[cfg(feature = "ui")]
pub fn fatal_message(title: &str, text: &str) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    {
        let (title_owned, text_owned) = (title.to_string(), text.to_string());
        let shown = std::panic::catch_unwind(move || -> Result<(), Error> {
            let mut ui = Ui::new();
            aylis_controls::register(&mut ui);
            aylis_platform_winit::install_text_service(&mut ui, aylis_platform_winit::Renderer::Auto);
            let form = aylis_controls::message_dlg_titled(&mut ui, &title_owned, &text_owned, aylis_controls::DlgKind::Error, &[aylis_core::ModalResult::Ok], |ui, _| ui.request_close());
            ui.set_main_form(form);
            aylis_platform_winit::run_with(ui, form, aylis_platform_winit::Options::default())?;
            Ok(())
        });
        if matches!(shown, Ok(Ok(()))) {
            return;
        }
    }
    aylis_core::stderr_line!("{title}: {text}");
}

/// Guarda a versão no núcleo ([`aylis_core::providers::set_app_version`]): o `Updater` e os
/// provedores leem de lá.
fn set_app_version(version: &str) {
    aylis_core::providers::set_app_version(version);
    // A versão que o `McpServer` mostra ao agente quando o `server_version` está vazio.
    #[cfg(feature = "mcp")]
    aylis_automation::mcp::stdio::set_app_version(version);
}

/// Prepara o `Ui` de um projeto, depois de registrar as classes e antes do
/// `aylis_project::install` (o [`Application`] e os testes que montam o `Ui` à mão).
///
/// - o aviso do ícone pedido pelo nome antigo (só no build de depurar);
/// - a versão do app ([`app_version`]: o `Updater`, os provedores, o `McpServer`);
/// - o PDF padrão (com a feature `pdf`) e os leitores do `DocViewer` (com a `docview`), quando
///   o registro não pôs outros;
/// - o fuso do projeto (`time_zone`; com a feature `time-zones`);
/// - os formatos da região do sistema no desktop (com a `ui`): os separadores, a data e a moeda
///   que o usuário escolheu, com os nomes do idioma do app;
/// - quem mede e desenha o texto (o `text` do projeto).
///
/// Fica fora o que depende de quem executa: o registro das classes (o app publicado em Rust
/// registra só as dos forms), a ponte stdio do MCP (o `--mcp-stdio` é do `run` do app em Rust) e o
/// serviço de texto do renderizador (o app usa o do projeto; o host, o da linha de comando).
pub fn prepare_ui(ui: &mut Ui, project: &aylis_project::Project) {
    // O aviso do ícone que o app não leva com o nome atual de um nome antigo (só no app de
    // depurar, onde o aviso existe: a tabela fica fora do publicado).
    #[cfg(debug_assertions)]
    aylis_core::paint::set_icon_renamed(aylis_icons::renamed);
    set_app_version(project.version());
    // O PDF do relatório sem provedor ligado e da impressão fora do Windows (o núcleo não
    // escreve PDF): o registro enxuto pode não ter chamado o `aylis_providers::register`.
    #[cfg(feature = "pdf")]
    if ui.services().pdf.is_none() {
        ui.services_mut().pdf = Some(Box::new(aylis_providers::KrillaPdf));
    }
    // Os leitores padrão do DocViewer sem provedor ligado (PDF, planilhas, textos).
    #[cfg(feature = "docview")]
    aylis_providers::install_documents(ui);
    time_zone::install(&project.time_zone);
    // Os formatos (os separadores, a data, a moeda) da região do sistema no desktop, com os
    // nomes do idioma do app; o app que quer os do idioma em qualquer máquina chama
    // `aylis_core::platform::set_system_formats(None)` no `open_with`.
    #[cfg(feature = "ui")]
    aylis_core::platform::set_system_formats(Some(aylis_platform_winit::system_formats));
    // Quem mede e desenha o texto nesta plataforma (o `text` do projeto, item 10).
    ui.set_text_mode(match project.text().current() {
        aylis_project::TextChoice::Native => aylis_core::TextMode::Native,
        aylis_project::TextChoice::Layout => aylis_core::TextMode::Layout,
        aylis_project::TextChoice::Core => aylis_core::TextMode::Core,
    });
}

/// O projeto embutido pelo `build.rs` (`aylis_build::project()`), mais a pasta dele e o
/// registro só das classes que os forms usam, para [`Application::bundled`]. Use dentro
/// do crate do projeto.
#[macro_export]
macro_rules! include_project {
    () => {
        $crate::EmbeddedProject {
            dir: env!("CARGO_MANIFEST_DIR"),
            bundle: include_bytes!(concat!(env!("OUT_DIR"), "/project.aylispkg")),
            register: include!(concat!(env!("OUT_DIR"), "/aylis_classes.rs")),
            dev: include_str!(concat!(env!("OUT_DIR"), "/aylis_dev.json")),
        }
    };
}

/// Ver [`include_project!`].
#[derive(Clone, Copy)]
pub struct EmbeddedProject {
    /// A pasta do projeto na máquina que compilou.
    pub dir: &'static str,
    /// O pacote com o `.aylisproj`, `forms/`, `themes/` e `assets/`.
    pub bundle: &'static [u8],
    /// Registra as classes que os forms usam (gerado pelo `build.rs`). Para registrar
    /// todas, passe [`register_all`].
    ///
    /// É uma função, e não um `Option` com `register_all` como reserva: só de citar o
    /// `register_all` todos os componentes entrariam no executável.
    pub register: fn(&mut Ui),
    /// O canal de desenvolvimento (o endereço da IDE e as chaves, em JSON), embutido só
    /// quando a IDE compila com a feature `dev`; vazio no app publicado.
    pub dev: &'static str,
}

/// O aplicativo de um projeto: abre o `.aylisproj`,
/// registra todas as classes, aplica tema e idioma, liga os arquivos do projeto (assets) e
/// cria os forms marcados como "criar no início". Os outros forms são criados com
/// `ui.create_form("frmClientes")`. O `on_create` dos DataModules criados no início chega no
/// [`run`](Self::run), depois de o app registrar os handlers (`generated::register`).
pub struct Application {
    pub ui: Ui,
    pub project: aylis_project::Project,
    /// O form principal (fechá-lo encerra).
    pub main_form: ComponentId,
    /// Os arquivos vêm da pasta do projeto (desenvolvimento), não do pacote embutido.
    from_disk: bool,
    /// A pasta do `placements.json` ([`Application::set_placements_dir`]).
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    placements_dir: Option<std::path::PathBuf>,
    /// Os DataModules criados no início, com o `on_create` esperando o [`run`](Self::run).
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    created: Vec<ComponentId>,
}

impl Application {
    /// Abre o projeto de uma pasta (o caminho do `.aylisproj`).
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, Error> {
        Self::open_with(path, |_| {})
    }

    /// Como o [`open`](Self::open), chamando `before_forms` antes de criar os forms marcados
    /// como "criar no início" (veja o [`bundled_with`](Self::bundled_with)).
    pub fn open_with(path: impl AsRef<std::path::Path>, before_forms: impl FnOnce(&mut Ui)) -> Result<Self, Error> {
        let project = aylis_project::Project::open(path)?;
        let files = aylis_project::Files::Dir(project.dir());
        let mut app = Self::start(project, files, before_forms)?;
        app.from_disk = true;
        Ok(app)
    }

    /// Abre o projeto embutido no executável ([`include_project!`]).
    ///
    /// Compilado pela IDE para desenvolver (a feature `dev`), e com a pasta do projeto ainda
    /// no lugar, lê da pasta: um form ou imagem alterados aparecem sem recompilar. Sem `dev`
    /// (o app publicado), sempre o pacote embutido.
    pub fn bundled(embedded: EmbeddedProject) -> Result<Self, Error> {
        Self::bundled_with(embedded, |_| {})
    }

    /// Como o [`bundled`](Self::bundled), chamando `before_forms` depois de registrar as
    /// classes do Aylis e antes de criar os forms marcados como "criar no início": o lugar de
    /// registrar uma classe do app (ou trocar uma do Aylis por outra com o mesmo nome) e de
    /// instalar um serviço que esses forms já usam ao nascer.
    ///
    /// ```ignore
    /// let app = aylis::Application::bundled_with(aylis::include_project!(), |ui| {
    ///     ui.register_class::<MeuMedidor>("Indicadores");
    /// })?;
    /// ```
    pub fn bundled_with(embedded: EmbeddedProject, before_forms: impl FnOnce(&mut Ui)) -> Result<Self, Error> {
        #[cfg(feature = "dev")]
        dev::set_embedded(embedded.dev);
        let bundle = aylis_project::Bundle::parse(embedded.bundle)?;
        let mut project = bundle.project()?;
        // O crate fica na pasta da linguagem (`<projeto>/rust`); o projeto, na de cima.
        let crate_dir = std::path::Path::new(embedded.dir);
        let dir = aylis_build::project_root(crate_dir).unwrap_or_else(|| crate_dir.to_path_buf());
        let from_disk = cfg!(feature = "dev") && aylis_build::find_project(&dir).is_some();
        if from_disk {
            if let Some(path) = aylis_build::find_project(&dir) {
                // A versão gravada no build (a da tag do git, se o projeto pede), não a da pasta.
                let mut app = Self::open_with(path, before_forms)?;
                app.project.publish.version = project.publish.version.clone();
                set_app_version(project.version());
                return Ok(app);
            }
        }
        project.path = dir.join(&project.path);
        Self::start_with(project, aylis_project::Files::Bundle(bundle), embedded.register, before_forms)
    }

    /// Lendo da pasta (desenvolvimento) registra todas as classes: com o hot reload, um
    /// form pode ganhar um componente novo sem recompilar.
    fn start(project: aylis_project::Project, files: aylis_project::Files, before_forms: impl FnOnce(&mut Ui)) -> Result<Self, Error> {
        Self::start_with(project, files, register_all, before_forms)
    }

    fn start_with(project: aylis_project::Project, files: aylis_project::Files, register: fn(&mut Ui), before_forms: impl FnOnce(&mut Ui)) -> Result<Self, Error> {
        let mut ui = Ui::new();
        register(&mut ui);
        prepare_ui(&mut ui, &project);
        // A ponte stdio do MCP (`--mcp-stdio`) só com a opção do projeto.
        #[cfg(feature = "mcp")]
        aylis_automation::mcp::stdio::set_enabled(project.publish.mcp_stdio);
        // O texto medido pelo renderizador do projeto já na montagem dos forms (T01).
        #[cfg(feature = "ui")]
        aylis_platform_winit::install_text_service(&mut ui, project.render().current().map_or(aylis_platform_winit::Renderer::Auto, renderer_for));
        // O gancho do app (`open_with`, `bundled_with`): as classes e os serviços dele antes dos
        // forms do início.
        before_forms(&mut ui);
        let main_form = aylis_project::install_with(&mut ui, &project, files)?;
        let created = aylis_project::data_modules(&ui);
        // O principal é o do projeto, mesmo que outro form (uma abertura) apareça antes dele (o
        // relatório do Tabernáculo, J20).
        ui.set_main_form(main_form);
        #[cfg(feature = "data")]
        aylis_data::open_active(&mut ui);
        #[cfg(feature = "media")]
        aylis_media::autoplay(&mut ui);
        Ok(Self { ui, project, main_form, from_disk: false, placements_dir: None, created })
    }

    /// Recursos de desenvolvimento, só no app compilado pela IDE com a feature `dev` (a
    /// publicação nunca liga; sem variáveis de ambiente nem parâmetros):
    ///
    /// - **hot reload**: lendo da pasta do projeto, um form ou tema salvo aparece no app
    ///   sem reiniciar;
    /// - **canal de desenvolvimento**: o app conecta na IDE no endereço embutido (cifrado,
    ///   veja `dev.rs` e `aylis-devlink`): o Inspetor do app, o hot reload empurrado pela IDE
    ///   (no celular e no navegador) e o rastro de eventos, que a IDE liga pelo canal.
    ///
    /// - **painel de memória**: no canto do form principal, a memória do processo, o heap e
    ///   as imagens no cache (`aylis_core::memory_panel`); começa escondido, e Ctrl+Shift+M mostra e esconde. Fica
    ///   de fora das capturas (`AYLIS_SNAPSHOT`).
    ///
    /// Chamado por [`run`](Self::run).
    #[cfg(feature = "ui")]
    pub fn development(&mut self) {
        #[cfg(feature = "dev")]
        {
            if aylis_platform_winit::setting("AYLIS_SNAPSHOT").is_none() {
                // Disponível e escondido: aparece com o Ctrl+Shift+M (aberto, cobria o canto do app
                // em toda execução pela IDE; pedido do autor em 07/11).
                self.ui.set_memory_panel(Some(false));
                #[cfg(not(target_arch = "wasm32"))]
                aylis_core::memory_panel::set_heap_counter(|| crate::dev_memory::live_bytes().max(0) as usize);
                refresh_memory_panel(&mut self.ui);
            }
            if self.from_disk {
                aylis_project::hot_reload(&mut self.ui, &self.project);
            }
            if let Some(target) = dev::target() {
                dev::connect(&self.ui, target, self.project.theme_mix.clone());
            }
        }
    }

    /// Troca o idioma com o app aberto: formatos, traduções (`locales/<idioma>.json`) e
    /// os textos dos forms.
    pub fn set_language(ui: &mut Ui, language: &str) {
        aylis_project::i18n::set_language(ui, language);
    }

    /// Opções da janela tiradas do projeto: o ícone e o renderizador desta plataforma
    /// (no app com `dev`, o diagnóstico `AYLIS_RENDERER` ainda escolhe outro, para testes).
    #[cfg(feature = "ui")]
    pub fn options(&self) -> aylis_platform_winit::Options {
        // O ícone em SVG vai pelo PNG de 256 px desenhado dele (o sistema só aceita pixels).
        let icon = Some(self.project.publish.icon.as_str())
            .filter(|i| !i.is_empty())
            .and_then(|i| self.ui.services().resources.as_ref().and_then(|r| r.read(aylis_build::window_icon_file(i))));
        let renderer = if cfg!(feature = "dev") && aylis_platform_winit::setting("AYLIS_RENDERER").is_some() {
            aylis_platform_winit::Renderer::Auto
        } else {
            self.project.render().current().map_or(aylis_platform_winit::Renderer::Auto, renderer_for)
        };
        aylis_platform_winit::Options {
            icon,
            renderer,
            gpu: aylis_core::gpu::GpuChoice::parse(&self.project.gpu),
            present: aylis_core::gpu::PresentMode::parse(&self.project.present),
            placements_dir: self.placements_dir.clone(),
            app_id: self.project.linux_package_id(),
            force_x11: self.project.publish.linux.force_x11,
        }
    }

    /// A pasta onde o app guarda o lugar das janelas (`remember_placement`); sem ela, a pasta de
    /// dados do usuário com o nome do executável (o relatório do Tabernáculo, P09).
    pub fn set_placements_dir(&mut self, dir: impl Into<std::path::PathBuf>) {
        self.placements_dir = Some(dir.into());
    }

    /// Abre o form principal e roda até ele fechar (como `Application.Run`).
    #[cfg(feature = "ui")]
    pub fn run(mut self) -> Result<(), Error> {
        // A ponte stdio do MCP (`app --mcp-stdio [servidor]`, com a opção `mcp_stdio` do projeto):
        // o Claude Desktop inicia o executável assim, e ele só repassa as mensagens ao servidor
        // do app que já está aberto, sem janela, sem o `on_create` e sem a instância única. Sem a
        // opção, o argumento é ignorado.
        #[cfg(all(feature = "mcp", not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))))]
        if self.project.publish.mcp_stdio {
            let args: Vec<String> = std::env::args().collect();
            if let Some(i) = args.iter().position(|a| a == "--mcp-stdio") {
                let server = args.get(i + 1).filter(|a| !a.starts_with("--")).cloned();
                return aylis_automation::mcp::stdio::run_bridge(server.as_deref()).map_err(Into::into);
            }
        }
        // Depurar na IDE: o depurador se anexa a este processo antes de tudo (veja
        // `aylis_platform_winit::wait_for_debugger`).
        #[cfg(all(feature = "dev", windows))]
        aylis_platform_winit::wait_for_debugger();
        // O `on_create` dos DataModules do início, que esperou o app registrar os handlers.
        aylis_project::fire_created(&mut self.ui, &std::mem::take(&mut self.created));
        // Roteiro de teste (só no app com `dev`, na linha que o teste escreve no stdin): sem
        // janela (veja `aylis_automation::script`).
        #[cfg(all(feature = "dev", not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))))]
        if let Some((script, output)) = aylis_automation::script::start_line().as_ref().and_then(aylis_automation::script::from_start) {
            return aylis_automation::script::run_in_process(&mut self.ui, self.main_form, &script, output.as_deref()).map_err(Into::into);
        }
        // Linux: `--install-shortcut` e `--remove-shortcut` gravam (ou tiram) o atalho no menu
        // deste usuário apontando para este executável, sem abrir a janela: quem recebe a pasta
        // publicada sem instalador ganha o app no menu (decidido em 21/11).
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        if let Some(flag) = std::env::args().nth(1).filter(|a| a == "--install-shortcut" || a == "--remove-shortcut") {
            return linux_shortcut(&self.project, &self.ui, flag == "--install-shortcut").map_err(Into::into);
        }
        // Quem é o app: o nome do início com o sistema (`start_with_login`).
        aylis_platform_winit::set_app_identity(&self.project.linux_package_id(), self.project.app_name());
        // Uma instância só (`single_instance` do projeto): a segunda abertura entrega os
        // argumentos à primeira, que vem para a frente, e sai sem abrir janela (ou sai calada,
        // com `single_instance_second = quiet`). A trava com o nome do projeto, se ele deu um.
        #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
        if !aylis_platform_winit::claim_single_instance_with(
            aylis_core::SingleInstance::parse(&self.project.single_instance),
            &self.project.linux_package_id(),
            &self.project.single_instance_name,
            aylis_core::SecondInstance::parse(&self.project.single_instance_second),
        ) {
            return Ok(());
        }
        // Windows: aberto pelo ativador das notificações (o toque num toast com o app fechado,
        // ou num botão que não abre o app): espera o toque antes da janela, entrega ao
        // componente e ao `on_notification` do `ApplicationEvents`, que decide se a janela abre.
        #[cfg(windows)]
        if std::env::args().any(|a| a == aylis_core::platform::TOAST_ACTIVATED_ARG) {
            let ids = toast_app_ids(&self.ui);
            if let Some(tap) = aylis_platform_winit::wait_toast_activation(&ids, std::time::Duration::from_secs(10)) {
                if !self.ui.fire_notification(&tap, true) {
                    return Ok(());
                }
            }
        }
        self.development();
        let options = self.options();
        // O ícone do projeto para quem o mostra na tela (a `TitleBar` com `icon = app`, a
        // `TrayIcon` sem `icons`): o mesmo da janela.
        self.ui.set_app_icon(options.icon.clone());
        // O relatório de travamento (`aylis_core::crash`): o pânico que sair do laço fica no
        // disco, e o da última vez vai ao `on_crash_report` logo depois de a janela abrir.
        #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
        if let Some(dir) = aylis_platform_winit::app_state_dir().map(|d| d.join(aylis_core::crash::CRASH_DIR)) {
            aylis_core::crash::install(dir.clone(), &app_version());
            aylis_platform_winit::install_native_crash_report();
            self.ui.set_timeout(0, move |ui| {
                ui.deliver_crash_reports(&dir);
            });
        }
        aylis_core::crash::guard(|| aylis_platform_winit::run_with(self.ui, self.main_form, options))
    }
}

/// Os ids de app das notificações (o AppUserModelID do projeto e o de cada `Notification`): o
/// app aberto pelo ativador registra o de cada um, sem saber qual notificação o abriu.
#[cfg(windows)]
#[cfg(feature = "ui")]
fn toast_app_ids(ui: &Ui) -> Vec<String> {
    let mut ids: Vec<String> = aylis_core::providers::app_user_model_id().into_iter().collect();
    for id in ui.components().filter(|&c| ui.class_name(c) == Some("Notification")) {
        if let Some(app) = aylis_controls::Notification::effective_app_id(ui, id) {
            if !ids.contains(&app) {
                ids.push(app);
            }
        }
    }
    ids
}

/// O atalho do app no menu deste usuário (`~/.local/share/applications/<pacote>.desktop`) e o
/// ícone do projeto (`~/.local/share/icons/hicolor`), apontando para este executável; `false`
/// tira os dois. O mesmo `.desktop` do pacote (o nome, as categorias, o `StartupWMClass`).
#[cfg(all(target_os = "linux", not(target_os = "android")))]
#[cfg(feature = "ui")]
fn linux_shortcut(project: &aylis_project::Project, ui: &Ui, install: bool) -> Result<(), String> {
    use std::path::PathBuf;
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("sem HOME: não sei onde fica o menu deste usuário")?;
    let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let id = project.linux_package_id();
    let desktop = share.join("applications").join(format!("{id}.desktop"));
    let icon_file = project.publish.icon.trim();
    let svg = icon_file.to_ascii_lowercase().ends_with(".svg");
    let icon = share.join("icons/hicolor").join(if svg { "scalable/apps".to_string() } else { "256x256/apps".to_string() }).join(format!("{id}.{}", if svg { "svg" } else { "png" }));
    if !install {
        let _ = std::fs::remove_file(&icon);
        std::fs::remove_file(&desktop).map_err(|e| format!("{}: {e}", desktop.display()))?;
        aylis_core::stderr_line!("atalho tirado: {}", desktop.display());
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let has_icon = !icon_file.is_empty()
        && ui.services().resources.as_ref().and_then(|r| r.read(icon_file)).is_some_and(|bytes| {
            icon.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&icon, bytes).is_ok()
        });
    let linux = &project.publish.linux;
    let categories: String = if linux.categories.is_empty() { "Utility;".into() } else { linux.categories.iter().map(|c| format!("{};", c.trim().trim_end_matches(';'))).collect() };
    let mime: String = linux.mime_types.iter().map(|m| format!("{};", m.trim())).collect();
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\"{}\n{}Terminal=false\nCategories={categories}\nStartupWMClass={id}\n{}",
        project.app_name(),
        exe.display().to_string().replace('"', "\\\""),
        if mime.is_empty() { "" } else { " %F" },
        if has_icon { format!("Icon={id}\n") } else { String::new() },
        if mime.is_empty() { String::new() } else { format!("MimeType={mime}\n") },
    );
    if let Some(dir) = desktop.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&desktop, text).map_err(|e| format!("{}: {e}", desktop.display()))?;
    let _ = std::process::Command::new("update-desktop-database").arg("-q").arg(share.join("applications")).status();
    aylis_core::stderr_line!("atalho no menu: {}", desktop.display());
    Ok(())
}

/// Android: chame em `android_main` (o código gerado faz isso). Erros vão para o logcat
/// (`adb logcat -s RustStdoutStderr`).
#[cfg(target_os = "android")]
#[cfg(feature = "ui")]
pub fn run_android(android: aylis_platform_winit::android::AndroidApp, make: impl FnOnce() -> Result<Application, Error>) {
    // O logcat e a pasta temporária antes do código do app (que pode usar `temp_dir`).
    aylis_platform_winit::android::prepare(&android);
    let result = make().and_then(|mut app| {
        // O `on_create` dos DataModules do início (veja o `run`).
        aylis_project::fire_created(&mut app.ui, &std::mem::take(&mut app.created));
        app.development();
        let options = app.options();
        aylis_platform_winit::android::run_with(android, app.ui, app.main_form, options)
    });
    if let Err(e) = result {
        aylis_core::stderr_line!("aylis: {e}");
    }
}

/// Navegador: chame na função exportada que a página chama (o código gerado faz isso).
/// Erros vão para o console do navegador.
#[cfg(target_arch = "wasm32")]
#[cfg(feature = "ui")]
pub fn run_web(make: impl FnOnce() -> Result<Application, Error>) {
    // No navegador, o wasm não continua depois de um pânico (não há como pegá-lo, como no
    // desktop): a página mostra o erro e o botão de recarregar, em vez de parar calada.
    std::panic::set_hook(Box::new(|info| {
        web_log(&info.to_string());
        web_crash_screen();
    }));
    // Os avisos do Aylis (`stderr_line!`: o ícone que o app não leva...) no console e, rodando
    // pela IDE, na saída dela, como no desktop.
    aylis_core::set_line_sink(web_line);
    if let Err(e) = make().and_then(Application::run) {
        web_log(&format!("aylis: {e}"));
    }
}

/// Uma linha do `stderr_line!` no navegador: o console (como aviso) e a saída da IDE.
#[cfg(target_arch = "wasm32")]
#[cfg(feature = "ui")]
fn web_line(text: &str) {
    web_sys::console::warn_1(&text.into());
    #[cfg(feature = "dev")]
    dev::send_line(text);
}

#[cfg(target_arch = "wasm32")]
#[cfg(feature = "ui")]
fn web_log(text: &str) {
    web_sys::console::error_1(&text.into());
}

/// A tela "o aplicativo encontrou um erro", por cima de tudo, com o botão de recarregar.
#[cfg(target_arch = "wasm32")]
#[cfg(feature = "ui")]
fn web_crash_screen() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
    let (Some(body), Ok(panel)) = (document.body(), document.create_element("div")) else { return };
    let message = aylis_core::messages::t("O aplicativo encontrou um erro e precisa ser recarregado.");
    let reload = aylis_core::messages::t("Recarregar");
    let _ = panel.set_attribute(
        "style",
        "position:fixed;inset:0;z-index:2147483647;display:flex;flex-direction:column;align-items:center;\
         justify-content:center;gap:16px;background:rgba(0,0,0,.72);color:#fff;font:16px system-ui,sans-serif",
    );
    panel.set_inner_html(&format!(
        "<div>{message}</div><button onclick=\"location.reload()\" style=\"font:inherit;padding:8px 20px;\
         border:0;border-radius:6px;background:#2563eb;color:#fff;cursor:pointer\">{reload}</button>"
    ));
    let _ = body.append_child(&panel);
}

/// O renderizador da plataforma para a escolha do projeto. Uma escolha que não foi
/// compilada (feature desligada no `Cargo.toml`) vira o automático.
#[cfg(feature = "ui")]
fn renderer_for(choice: aylis_project::RenderChoice) -> aylis_platform_winit::Renderer {
    use aylis_platform_winit::Renderer;
    use aylis_project::RenderChoice;
    match choice {
        RenderChoice::D2d if cfg!(feature = "d2d") && cfg!(windows) => Renderer::D2d,
        RenderChoice::Gpu if cfg!(any(feature = "skia-gpu", feature = "skia-metal")) => Renderer::Gpu,
        RenderChoice::Cpu if cfg!(feature = "skia-cpu") => Renderer::Cpu,
        _ => Renderer::Auto,
    }
}

/// Registra todas as classes padrão (controles, dados, controles de dados, mídia) e os
/// subtipos, para os layouts, o Inspetor e o MCP criarem componentes pelo nome. O app publicado
/// usa o registro enxuto gerado pelo `build.rs` (veja [`classes`]).
pub fn register_all(ui: &mut Ui) {
    #[cfg(feature = "ui")]
    aylis_controls::register(ui);
    #[cfg(not(feature = "ui"))]
    aylis_controls_system::register(ui);
    #[cfg(feature = "data")]
    aylis_data::register(ui);
    #[cfg(feature = "dbcontrols")]
    aylis_dbcontrols::register(ui);
    #[cfg(feature = "providers")]
    aylis_providers::register(ui);
    #[cfg(feature = "media")]
    aylis_media::register(ui);
    #[cfg(feature = "vector")]
    aylis_vector::register(ui);
    #[cfg(feature = "markdown")]
    aylis_markdown::register(ui);
    #[cfg(feature = "docview")]
    aylis_docview::register(ui);
    #[cfg(feature = "webview")]
    aylis_webview::register(ui);
    #[cfg(feature = "3d")]
    aylis_3d::register(ui);
    #[cfg(feature = "mcp")]
    aylis_automation::mcp::register(ui);
    #[cfg(feature = "api")]
    aylis_api::register(ui);
    #[cfg(feature = "db")]
    aylis_db::register(ui);
}
