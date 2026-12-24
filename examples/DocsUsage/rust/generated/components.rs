//! Os componentes dos forms com as propriedades tipadas e a struct de cada form, com os
//! componentes resolvidos ao abrir (`self.edtNome.set_text(ui, ...)`).
//! Gerado pela IDE do Aylis a cada "Gerar código": não edite.

#![allow(non_snake_case, dead_code, unused_imports, clippy::too_many_arguments)]

use aylis::prelude::handles::{self, Handle};
use aylis::prelude::{ComponentId, PropValue, Ui};

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonStyle {
    #[default]
    Default,
    Accent,
    Danger,
    Elevated,
    Fab,
    FabExtended,
    Flat,
    Ghost,
    Glass,
    GlassProminent,
    Glossy,
    Icon,
    IconFilled,
    IconOutlined,
    IconTonal,
    Info,
    Link,
    Negative,
    Outline,
    Pill,
    Positive,
    Push,
    Reveal,
    Round,
    Rounded,
    Secondary,
    Success,
    Text,
    Tonal,
    Unelevated,
    Warning,
}

impl aylis::prelude::PropEnum for ButtonStyle {
    const NAMES: &'static [&'static str] = &["", "accent", "danger", "elevated", "fab", "fab_extended", "flat", "ghost", "glass", "glass_prominent", "glossy", "icon", "icon_filled", "icon_outlined", "icon_tonal", "info", "link", "negative", "outline", "pill", "positive", "push", "reveal", "round", "rounded", "secondary", "success", "text", "tonal", "unelevated", "warning"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Accent, Self::Danger, Self::Elevated, Self::Fab, Self::FabExtended, Self::Flat, Self::Ghost, Self::Glass, Self::GlassProminent, Self::Glossy, Self::Icon, Self::IconFilled, Self::IconOutlined, Self::IconTonal, Self::Info, Self::Link, Self::Negative, Self::Outline, Self::Pill, Self::Positive, Self::Push, Self::Reveal, Self::Round, Self::Rounded, Self::Secondary, Self::Success, Self::Text, Self::Tonal, Self::Unelevated, Self::Warning].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CalendarStyle {
    #[default]
    Default,
    Flat,
    Month,
    Range,
}

impl aylis::prelude::PropEnum for CalendarStyle {
    const NAMES: &'static [&'static str] = &["", "flat", "month", "range"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Flat, Self::Month, Self::Range].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartSeriesFill {
    #[default]
    None,
    Origin,
    Start,
    End,
    Series,
}

impl aylis::prelude::PropEnum for ChartSeriesFill {
    const NAMES: &'static [&'static str] = &["none", "origin", "start", "end", "series"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Origin, Self::Start, Self::End, Self::Series].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartSeriesKind {
    #[default]
    Line,
    Bar,
    Area,
    Scatter,
}

impl aylis::prelude::PropEnum for ChartSeriesKind {
    const NAMES: &'static [&'static str] = &["line", "bar", "area", "scatter"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Line, Self::Bar, Self::Area, Self::Scatter].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartSeriesPoint {
    #[default]
    Circle,
    Square,
    Triangle,
    Diamond,
    Cross,
    None,
}

impl aylis::prelude::PropEnum for ChartSeriesPoint {
    const NAMES: &'static [&'static str] = &["circle", "square", "triangle", "diamond", "cross", "none"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Circle, Self::Square, Self::Triangle, Self::Diamond, Self::Cross, Self::None].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartStyle {
    #[default]
    Default,
    Heatmap,
    Sankey,
    Sparkline,
    Waffle,
}

impl aylis::prelude::PropEnum for ChartStyle {
    const NAMES: &'static [&'static str] = &["", "heatmap", "sankey", "sparkline", "waffle"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Heatmap, Self::Sankey, Self::Sparkline, Self::Waffle].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckBoxStyle {
    #[default]
    Default,
    Round,
}

impl aylis::prelude::PropEnum for CheckBoxStyle {
    const NAMES: &'static [&'static str] = &["", "round"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Round].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChipGroupStyle {
    #[default]
    Default,
    Slide,
}

impl aylis::prelude::PropEnum for ChipGroupStyle {
    const NAMES: &'static [&'static str] = &["", "slide"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Slide].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorPickerStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for ColorPickerStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColumnSpecKind {
    #[default]
    Text,
    Icon,
    Image,
}

impl aylis::prelude::PropEnum for ColumnSpecKind {
    const NAMES: &'static [&'static str] = &["text", "icon", "image"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Text, Self::Icon, Self::Image].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ComboBoxStyle {
    #[default]
    Default,
    Outlined,
}

impl aylis::prelude::PropEnum for ComboBoxStyle {
    const NAMES: &'static [&'static str] = &["", "outlined"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Outlined].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DBChartStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for DBChartStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataGridStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for DataGridStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataNavigatorStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for DataNavigatorStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DateEditStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for DateEditStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditStyle {
    #[default]
    Default,
    Filled,
    Flat,
    Outlined,
    Search,
}

impl aylis::prelude::PropEnum for EditStyle {
    const NAMES: &'static [&'static str] = &["", "filled", "flat", "outlined", "search"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Filled, Self::Flat, Self::Outlined, Self::Search].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExpanderStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for ExpanderStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Folder {
    #[default]
    Home,
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    Videos,
}

impl aylis::prelude::PropEnum for Folder {
    const NAMES: &'static [&'static str] = &["home", "desktop", "documents", "downloads", "music", "pictures", "videos"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Home, Self::Desktop, Self::Documents, Self::Downloads, Self::Music, Self::Pictures, Self::Videos].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormName {
    #[default]
    Default,
    FrmPrincipal,
    FrmButtonConfirm,
    FrmCalendarDelivery,
    FrmChartCode,
    FrmCheckBoxTerms,
    FrmChipGroupFilter,
    FrmClientDataSetBeforePost,
    FrmClipboardCopy,
    FrmColorPickerTag,
    FrmComboBoxDataset,
    FrmComboBoxFreeText,
    FrmDataGridOpen,
    DmDados,
    FrmDataModuleSummary,
    FrmDataNavigatorGuard,
    FrmDataSourceStatus,
    FrmDateEditRange,
    FrmDBChartSales,
    FrmEditEmail,
    FrmEditSearch,
    FrmExpanderFilters,
    FrmFieldValidate,
    FrmFormCloseQuery,
    FrmListBoxTasks,
    FrmListViewContacts,
    FrmLocalStorageRemember,
    FrmMainMenuEditor,
    FrmMarkdownPreview,
    FrmMemoCounter,
    FrmMessageDialogDelete,
    FrmNumberBoxTotal,
    FrmOpenDialogImage,
    FrmOtpInputVerify,
    FrmPageControlWizard,
    FrmPaginationPages,
    FrmPopupMenuList,
    FrmRadioButtonPayment,
    FrmRadioGroupShipping,
    FrmRangeSliderPrice,
    FrmRatingFeedback,
    FrmSaveDialogExport,
    FrmSegmentedControlPeriod,
    FrmSnackbarUndo,
    FrmStepperOrder,
    FrmSwitchNotifications,
    FrmTabControlLazy,
    FrmTabStripDocuments,
    FrmTimeEditHours,
    FrmTimerAutosave,
    FrmTimerProgress,
    FrmToastStackSaved,
    FrmToolBarStatus,
    FrmTrackBarVolume,
    FrmTreeViewCategories,
    FrmVirtualListLog,
}

impl aylis::prelude::PropEnum for FormName {
    const NAMES: &'static [&'static str] = &["", "frmPrincipal", "frmButtonConfirm", "frmCalendarDelivery", "frmChartCode", "frmCheckBoxTerms", "frmChipGroupFilter", "frmClientDataSetBeforePost", "frmClipboardCopy", "frmColorPickerTag", "frmComboBoxDataset", "frmComboBoxFreeText", "frmDataGridOpen", "dmDados", "frmDataModuleSummary", "frmDataNavigatorGuard", "frmDataSourceStatus", "frmDateEditRange", "frmDBChartSales", "frmEditEmail", "frmEditSearch", "frmExpanderFilters", "frmFieldValidate", "frmFormCloseQuery", "frmListBoxTasks", "frmListViewContacts", "frmLocalStorageRemember", "frmMainMenuEditor", "frmMarkdownPreview", "frmMemoCounter", "frmMessageDialogDelete", "frmNumberBoxTotal", "frmOpenDialogImage", "frmOtpInputVerify", "frmPageControlWizard", "frmPaginationPages", "frmPopupMenuList", "frmRadioButtonPayment", "frmRadioGroupShipping", "frmRangeSliderPrice", "frmRatingFeedback", "frmSaveDialogExport", "frmSegmentedControlPeriod", "frmSnackbarUndo", "frmStepperOrder", "frmSwitchNotifications", "frmTabControlLazy", "frmTabStripDocuments", "frmTimeEditHours", "frmTimerAutosave", "frmTimerProgress", "frmToastStackSaved", "frmToolBarStatus", "frmTrackBarVolume", "frmTreeViewCategories", "frmVirtualListLog"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::FrmPrincipal, Self::FrmButtonConfirm, Self::FrmCalendarDelivery, Self::FrmChartCode, Self::FrmCheckBoxTerms, Self::FrmChipGroupFilter, Self::FrmClientDataSetBeforePost, Self::FrmClipboardCopy, Self::FrmColorPickerTag, Self::FrmComboBoxDataset, Self::FrmComboBoxFreeText, Self::FrmDataGridOpen, Self::DmDados, Self::FrmDataModuleSummary, Self::FrmDataNavigatorGuard, Self::FrmDataSourceStatus, Self::FrmDateEditRange, Self::FrmDBChartSales, Self::FrmEditEmail, Self::FrmEditSearch, Self::FrmExpanderFilters, Self::FrmFieldValidate, Self::FrmFormCloseQuery, Self::FrmListBoxTasks, Self::FrmListViewContacts, Self::FrmLocalStorageRemember, Self::FrmMainMenuEditor, Self::FrmMarkdownPreview, Self::FrmMemoCounter, Self::FrmMessageDialogDelete, Self::FrmNumberBoxTotal, Self::FrmOpenDialogImage, Self::FrmOtpInputVerify, Self::FrmPageControlWizard, Self::FrmPaginationPages, Self::FrmPopupMenuList, Self::FrmRadioButtonPayment, Self::FrmRadioGroupShipping, Self::FrmRangeSliderPrice, Self::FrmRatingFeedback, Self::FrmSaveDialogExport, Self::FrmSegmentedControlPeriod, Self::FrmSnackbarUndo, Self::FrmStepperOrder, Self::FrmSwitchNotifications, Self::FrmTabControlLazy, Self::FrmTabStripDocuments, Self::FrmTimeEditHours, Self::FrmTimerAutosave, Self::FrmTimerProgress, Self::FrmToastStackSaved, Self::FrmToolBarStatus, Self::FrmTrackBarVolume, Self::FrmTreeViewCategories, Self::FrmVirtualListLog].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for FormStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridTotalFunction {
    #[default]
    Sum,
    Avg,
    Min,
    Max,
    Count,
}

impl aylis::prelude::PropEnum for GridTotalFunction {
    const NAMES: &'static [&'static str] = &["sum", "avg", "min", "max", "count"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Sum, Self::Avg, Self::Min, Self::Max, Self::Count].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupBoxStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for GroupBoxStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for ImageStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LabelStyle {
    #[default]
    Default,
    Caption,
    Error,
    Heading,
    Kbd,
    Link,
    Mono,
    Muted,
    Title,
}

impl aylis::prelude::PropEnum for LabelStyle {
    const NAMES: &'static [&'static str] = &["", "caption", "error", "heading", "kbd", "link", "mono", "muted", "title"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Caption, Self::Error, Self::Heading, Self::Kbd, Self::Link, Self::Mono, Self::Muted, Self::Title].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for LayoutStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListBoxStyle {
    #[default]
    Default,
    Flat,
}

impl aylis::prelude::PropEnum for ListBoxStyle {
    const NAMES: &'static [&'static str] = &["", "flat"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Flat].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListViewStyle {
    #[default]
    Default,
    Flat,
}

impl aylis::prelude::PropEnum for ListViewStyle {
    const NAMES: &'static [&'static str] = &["", "flat"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Flat].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MainMenuStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for MainMenuStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for MarkdownStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MemoStyle {
    #[default]
    Default,
    Flat,
}

impl aylis::prelude::PropEnum for MemoStyle {
    const NAMES: &'static [&'static str] = &["", "flat"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Flat].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NumberBoxStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for NumberBoxStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OtpInputStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for OtpInputStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PageControlStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for PageControlStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaginationStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for PaginationStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PanelStyle {
    #[default]
    Default,
    Appbar,
    Card,
    Filled,
    Flat,
    Glass,
    Outlined,
    Overlay,
    Reveal,
    Sidebar,
}

impl aylis::prelude::PropEnum for PanelStyle {
    const NAMES: &'static [&'static str] = &["", "appbar", "card", "filled", "flat", "glass", "outlined", "overlay", "reveal", "sidebar"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Appbar, Self::Card, Self::Filled, Self::Flat, Self::Glass, Self::Outlined, Self::Overlay, Self::Reveal, Self::Sidebar].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressBarStyle {
    #[default]
    Default,
    Danger,
    Success,
    Thin,
}

impl aylis::prelude::PropEnum for ProgressBarStyle {
    const NAMES: &'static [&'static str] = &["", "danger", "success", "thin"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Danger, Self::Success, Self::Thin].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadioButtonStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for RadioButtonStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadioGroupStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for RadioGroupStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RangeSliderStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for RangeSliderStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RatingStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for RatingStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentedControlStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for SegmentedControlStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SnackbarStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for SnackbarStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StatusBarStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for StatusBarStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepperStyle {
    #[default]
    Default,
    Vertical,
}

impl aylis::prelude::PropEnum for StepperStyle {
    const NAMES: &'static [&'static str] = &["", "vertical"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Vertical].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchStyle {
    #[default]
    Default,
    Success,
}

impl aylis::prelude::PropEnum for SwitchStyle {
    const NAMES: &'static [&'static str] = &["", "success"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Success].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabControlStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for TabControlStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabItemStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for TabItemStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabStripStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for TabStripStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeName {
    #[default]
    Default,
    AylisLight,
    AylisDark,
    Material3Light,
    Material3Dark,
    Material2Light,
    Material2Dark,
    Android7Light,
    Android7Dark,
    IOS26Light,
    IOS26Dark,
    IOS13Light,
    IOS13Dark,
    IOS7Light,
    WinUI3Light,
    WinUI3Dark,
    Windows11Light,
    Windows11Dark,
    Windows10Light,
    Windows10Dark,
    Win32,
    Windows7,
    WindowsPhoneDark,
    WindowsPhoneLight,
    Vuetify3Light,
    Vuetify3Dark,
    Bootstrap5Light,
    Bootstrap5Dark,
    ShadcnUiLight,
    ShadcnUiDark,
    AntDesign5Light,
    AntDesign5Dark,
    ChakraUILight,
    ChakraUIDark,
    Quasar2Light,
    Quasar2Dark,
}

impl aylis::prelude::PropEnum for ThemeName {
    const NAMES: &'static [&'static str] = &["", "Aylis Light", "Aylis Dark", "Material 3 Light", "Material 3 Dark", "Material 2 Light", "Material 2 Dark", "Android 7 Light", "Android 7 Dark", "iOS 26 Light", "iOS 26 Dark", "iOS 13 Light", "iOS 13 Dark", "iOS 7 Light", "WinUI 3 Light", "WinUI 3 Dark", "Windows 11 Light", "Windows 11 Dark", "Windows 10 Light", "Windows 10 Dark", "Win32", "Windows 7", "Windows Phone Dark", "Windows Phone Light", "Vuetify 3 Light", "Vuetify 3 Dark", "Bootstrap 5 Light", "Bootstrap 5 Dark", "shadcn/ui Light", "shadcn/ui Dark", "Ant Design 5 Light", "Ant Design 5 Dark", "Chakra UI Light", "Chakra UI Dark", "Quasar 2 Light", "Quasar 2 Dark"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::AylisLight, Self::AylisDark, Self::Material3Light, Self::Material3Dark, Self::Material2Light, Self::Material2Dark, Self::Android7Light, Self::Android7Dark, Self::IOS26Light, Self::IOS26Dark, Self::IOS13Light, Self::IOS13Dark, Self::IOS7Light, Self::WinUI3Light, Self::WinUI3Dark, Self::Windows11Light, Self::Windows11Dark, Self::Windows10Light, Self::Windows10Dark, Self::Win32, Self::Windows7, Self::WindowsPhoneDark, Self::WindowsPhoneLight, Self::Vuetify3Light, Self::Vuetify3Dark, Self::Bootstrap5Light, Self::Bootstrap5Dark, Self::ShadcnUiLight, Self::ShadcnUiDark, Self::AntDesign5Light, Self::AntDesign5Dark, Self::ChakraUILight, Self::ChakraUIDark, Self::Quasar2Light, Self::Quasar2Dark].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimeEditStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for TimeEditStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToastStackStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for ToastStackStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolBarStyle {
    #[default]
    Default,
    Floating,
}

impl aylis::prelude::PropEnum for ToolBarStyle {
    const NAMES: &'static [&'static str] = &["", "floating"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Floating].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TrackBarStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for TrackBarStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeViewStyle {
    #[default]
    Default,
    Flat,
}

impl aylis::prelude::PropEnum for TreeViewStyle {
    const NAMES: &'static [&'static str] = &["", "flat"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default, Self::Flat].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Os valores de um enum do acesso tipado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VirtualListStyle {
    #[default]
    Default,
}

impl aylis::prelude::PropEnum for VirtualListStyle {
    const NAMES: &'static [&'static str] = &[""];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Default].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
    pub x: Vec<f64>,
    pub radius: Vec<f64>,
    pub kind: ChartSeriesKind,
    pub right_axis: bool,
    pub color: Option<aylis::prelude::Color>,
    pub width: Option<f64>,
    pub dash: Vec<f64>,
    pub point: ChartSeriesPoint,
    pub fill: ChartSeriesFill,
    pub fill_series: i64,
    pub hidden: bool,
}

impl ChartSeries {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            values: v.get("values").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default(),
            x: v.get("x").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default(),
            radius: v.get("radius").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default(),
            kind: v.get("kind").and_then(|x| x.as_str()).and_then(<ChartSeriesKind as aylis::prelude::PropEnum>::from_name).or_else(|| <ChartSeriesKind as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
            right_axis: v.get("right_axis").and_then(|x| x.as_bool()).unwrap_or_default(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            width: v.get("width").and_then(|x| x.as_f64()),
            dash: v.get("dash").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default(),
            point: v.get("point").and_then(|x| x.as_str()).and_then(<ChartSeriesPoint as aylis::prelude::PropEnum>::from_name).or_else(|| <ChartSeriesPoint as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
            fill: v.get("fill").and_then(|x| x.as_str()).and_then(<ChartSeriesFill as aylis::prelude::PropEnum>::from_name).or_else(|| <ChartSeriesFill as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
            fill_series: v.get("fill_series").and_then(|x| x.as_i64()).unwrap_or_default(),
            hidden: v.get("hidden").and_then(|x| x.as_bool()).unwrap_or_default(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("values".into(), aylis::json::serde_json::Value::from(self.values.clone()));
        m.insert("x".into(), aylis::json::serde_json::Value::from(self.x.clone()));
        m.insert("radius".into(), aylis::json::serde_json::Value::from(self.radius.clone()));
        m.insert("kind".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.kind)));
        m.insert("right_axis".into(), aylis::json::serde_json::Value::from(self.right_axis));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        m.insert("dash".into(), aylis::json::serde_json::Value::from(self.dash.clone()));
        m.insert("point".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.point)));
        m.insert("fill".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.fill)));
        m.insert("fill_series".into(), aylis::json::serde_json::Value::from(self.fill_series));
        m.insert("hidden".into(), aylis::json::serde_json::Value::from(self.hidden));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ChartSeries {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnSpec {
    pub field: String,
    pub title: String,
    pub hint: String,
    pub width: Option<f64>,
    pub read_only: bool,
    pub color: Option<aylis::prelude::Color>,
    pub text_color: Option<aylis::prelude::Color>,
    pub kind: ColumnSpecKind,
}

impl ColumnSpec {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            title: v.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            hint: v.get("hint").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            width: v.get("width").and_then(|x| x.as_f64()),
            read_only: v.get("read_only").and_then(|x| x.as_bool()).unwrap_or_default(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            text_color: v.get("text_color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            kind: v.get("kind").and_then(|x| x.as_str()).and_then(<ColumnSpecKind as aylis::prelude::PropEnum>::from_name).or_else(|| <ColumnSpecKind as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("title".into(), aylis::json::serde_json::Value::from(self.title.clone()));
        m.insert("hint".into(), aylis::json::serde_json::Value::from(self.hint.clone()));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        m.insert("read_only".into(), aylis::json::serde_json::Value::from(self.read_only));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        if let Some(x) = self.text_color {
            m.insert("text_color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        m.insert("kind".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.kind)));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ColumnSpec {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct FilterParam {
    pub name: String,
    pub value: String,
}

impl FilterParam {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            value: v.get("value").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("value".into(), aylis::json::serde_json::Value::from(self.value.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for FilterParam {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct GridTotal {
    pub field: String,
    pub function: GridTotalFunction,
}

impl GridTotal {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            function: v.get("function").and_then(|x| x.as_str()).and_then(<GridTotalFunction as aylis::prelude::PropEnum>::from_name).or_else(|| <GridTotalFunction as aylis::prelude::PropEnum>::from_index(0)).expect("enum"),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("function".into(), aylis::json::serde_json::Value::from(aylis::prelude::PropEnum::name(self.function)));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for GridTotal {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePoint {
    pub x: f64,
    pub y: f64,
}

impl ImagePoint {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            x: v.get("x").and_then(|x| x.as_f64()).unwrap_or_default(),
            y: v.get("y").and_then(|x| x.as_f64()).unwrap_or_default(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("x".into(), aylis::json::serde_json::Value::from(self.x));
        m.insert("y".into(), aylis::json::serde_json::Value::from(self.y));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ImagePoint {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageRect {
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl ImageRect {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            x: v.get("x").and_then(|x| x.as_f64()).unwrap_or_default(),
            y: v.get("y").and_then(|x| x.as_f64()).unwrap_or_default(),
            width: v.get("width").and_then(|x| x.as_f64()),
            height: v.get("height").and_then(|x| x.as_f64()),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("x".into(), aylis::json::serde_json::Value::from(self.x));
        m.insert("y".into(), aylis::json::serde_json::Value::from(self.y));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        if let Some(x) = self.height {
            m.insert("height".into(), aylis::json::serde_json::Value::from(x));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ImageRect {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct IndexDef {
    pub name: String,
    pub fields: String,
}

impl IndexDef {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            fields: v.get("fields").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("fields".into(), aylis::json::serde_json::Value::from(self.fields.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for IndexDef {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemBinding {
    pub component: String,
    pub property: String,
    pub field: String,
}

impl ItemBinding {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            component: v.get("component").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            property: v.get("property").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("component".into(), aylis::json::serde_json::Value::from(self.component.clone()));
        m.insert("property".into(), aylis::json::serde_json::Value::from(self.property.clone()));
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ItemBinding {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct LineColor {
    pub line: i64,
    pub color: Option<aylis::prelude::Color>,
}

impl LineColor {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            line: v.get("line").and_then(|x| x.as_i64()).unwrap_or_default(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("line".into(), aylis::json::serde_json::Value::from(self.line));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for LineColor {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkAtPoint {
    pub url: String,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl LinkAtPoint {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            url: v.get("url").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            x: v.get("x").and_then(|x| x.as_f64()).unwrap_or_default(),
            y: v.get("y").and_then(|x| x.as_f64()).unwrap_or_default(),
            width: v.get("width").and_then(|x| x.as_f64()),
            height: v.get("height").and_then(|x| x.as_f64()),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("url".into(), aylis::json::serde_json::Value::from(self.url.clone()));
        m.insert("x".into(), aylis::json::serde_json::Value::from(self.x));
        m.insert("y".into(), aylis::json::serde_json::Value::from(self.y));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        if let Some(x) = self.height {
            m.insert("height".into(), aylis::json::serde_json::Value::from(x));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for LinkAtPoint {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct ListViewItem {
    pub title: String,
    pub detail: String,
}

impl ListViewItem {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            title: v.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            detail: v.get("detail").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("title".into(), aylis::json::serde_json::Value::from(self.title.clone()));
        m.insert("detail".into(), aylis::json::serde_json::Value::from(self.detail.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for ListViewItem {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct MasterField {
    pub field: String,
    pub master_field: String,
}

impl MasterField {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            field: v.get("field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            master_field: v.get("master_field").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("field".into(), aylis::json::serde_json::Value::from(self.field.clone()));
        m.insert("master_field".into(), aylis::json::serde_json::Value::from(self.master_field.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for MasterField {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub detail: String,
    pub insert: String,
    pub kind: String,
}

impl Suggestion {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            label: v.get("label").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            detail: v.get("detail").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            insert: v.get("insert").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            kind: v.get("kind").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("label".into(), aylis::json::serde_json::Value::from(self.label.clone()));
        m.insert("detail".into(), aylis::json::serde_json::Value::from(self.detail.clone()));
        m.insert("insert".into(), aylis::json::serde_json::Value::from(self.insert.clone()));
        m.insert("kind".into(), aylis::json::serde_json::Value::from(self.kind.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for Suggestion {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxToken {
    pub name: String,
    pub words: Vec<String>,
    pub prefix: String,
    pub color: Option<aylis::prelude::Color>,
}

impl SyntaxToken {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            words: v.get("words").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            prefix: v.get("prefix").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("name".into(), aylis::json::serde_json::Value::from(self.name.clone()));
        m.insert("words".into(), aylis::json::serde_json::Value::from(self.words.clone()));
        m.insert("prefix".into(), aylis::json::serde_json::Value::from(self.prefix.clone()));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for SyntaxToken {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TabStripItem {
    pub title: String,
    pub icon: String,
    pub hint: String,
    pub modified: bool,
    pub pinned: bool,
}

impl TabStripItem {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            title: v.get("title").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            icon: v.get("icon").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            hint: v.get("hint").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            modified: v.get("modified").and_then(|x| x.as_bool()).unwrap_or_default(),
            pinned: v.get("pinned").and_then(|x| x.as_bool()).unwrap_or_default(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("title".into(), aylis::json::serde_json::Value::from(self.title.clone()));
        m.insert("icon".into(), aylis::json::serde_json::Value::from(self.icon.clone()));
        m.insert("hint".into(), aylis::json::serde_json::Value::from(self.hint.clone()));
        m.insert("modified".into(), aylis::json::serde_json::Value::from(self.modified));
        m.insert("pinned".into(), aylis::json::serde_json::Value::from(self.pinned));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TabStripItem {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TextAtPoint {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl TextAtPoint {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            text: v.get("text").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            x: v.get("x").and_then(|x| x.as_f64()).unwrap_or_default(),
            y: v.get("y").and_then(|x| x.as_f64()).unwrap_or_default(),
            width: v.get("width").and_then(|x| x.as_f64()),
            height: v.get("height").and_then(|x| x.as_f64()),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("text".into(), aylis::json::serde_json::Value::from(self.text.clone()));
        m.insert("x".into(), aylis::json::serde_json::Value::from(self.x));
        m.insert("y".into(), aylis::json::serde_json::Value::from(self.y));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        if let Some(x) = self.height {
            m.insert("height".into(), aylis::json::serde_json::Value::from(x));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TextAtPoint {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TextRange {
    pub start: i64,
    pub end: i64,
}

impl TextRange {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            start: v.get("start").and_then(|x| x.as_i64()).unwrap_or_default(),
            end: v.get("end").and_then(|x| x.as_i64()).unwrap_or_default(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("start".into(), aylis::json::serde_json::Value::from(self.start));
        m.insert("end".into(), aylis::json::serde_json::Value::from(self.end));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TextRange {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TextRect {
    pub start: i64,
    pub end: i64,
    pub left: f64,
    pub top: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl TextRect {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            start: v.get("start").and_then(|x| x.as_i64()).unwrap_or_default(),
            end: v.get("end").and_then(|x| x.as_i64()).unwrap_or_default(),
            left: v.get("left").and_then(|x| x.as_f64()).unwrap_or_default(),
            top: v.get("top").and_then(|x| x.as_f64()).unwrap_or_default(),
            width: v.get("width").and_then(|x| x.as_f64()),
            height: v.get("height").and_then(|x| x.as_f64()),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("start".into(), aylis::json::serde_json::Value::from(self.start));
        m.insert("end".into(), aylis::json::serde_json::Value::from(self.end));
        m.insert("left".into(), aylis::json::serde_json::Value::from(self.left));
        m.insert("top".into(), aylis::json::serde_json::Value::from(self.top));
        if let Some(x) = self.width {
            m.insert("width".into(), aylis::json::serde_json::Value::from(x));
        }
        if let Some(x) = self.height {
            m.insert("height".into(), aylis::json::serde_json::Value::from(x));
        }
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TextRect {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyleRange {
    pub start: i64,
    pub end: i64,
    pub color: Option<aylis::prelude::Color>,
    pub fill: Option<aylis::prelude::Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub style: String,
}

impl TextStyleRange {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            start: v.get("start").and_then(|x| x.as_i64()).unwrap_or_default(),
            end: v.get("end").and_then(|x| x.as_i64()).unwrap_or_default(),
            color: v.get("color").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            fill: v.get("fill").and_then(|x| x.as_str()).and_then(aylis::prelude::Color::from_hex),
            bold: v.get("bold").and_then(|x| x.as_bool()).unwrap_or_default(),
            italic: v.get("italic").and_then(|x| x.as_bool()).unwrap_or_default(),
            underline: v.get("underline").and_then(|x| x.as_bool()).unwrap_or_default(),
            strikeout: v.get("strikeout").and_then(|x| x.as_bool()).unwrap_or_default(),
            style: v.get("style").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("start".into(), aylis::json::serde_json::Value::from(self.start));
        m.insert("end".into(), aylis::json::serde_json::Value::from(self.end));
        if let Some(x) = self.color {
            m.insert("color".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        if let Some(x) = self.fill {
            m.insert("fill".into(), aylis::json::serde_json::Value::from(x.to_hex()));
        }
        m.insert("bold".into(), aylis::json::serde_json::Value::from(self.bold));
        m.insert("italic".into(), aylis::json::serde_json::Value::from(self.italic));
        m.insert("underline".into(), aylis::json::serde_json::Value::from(self.underline));
        m.insert("strikeout".into(), aylis::json::serde_json::Value::from(self.strikeout));
        m.insert("style".into(), aylis::json::serde_json::Value::from(self.style.clone()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TextStyleRange {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}

/// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    pub text: String,
    pub icon: String,
    pub data: String,
    pub expanded: bool,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// O registro lido do JSON.
    pub fn from_json(v: &aylis::json::serde_json::Value) -> Self {
        Self {
            text: v.get("text").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            icon: v.get("icon").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            data: v.get("data").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
            expanded: v.get("expanded").and_then(|x| x.as_bool()).unwrap_or_default(),
            children: v.get("children").and_then(|x| x.as_array()).map(|a| a.iter().map(TreeNode::from_json).collect()).unwrap_or_default(),
        }
    }

    /// O registro em JSON.
    pub fn to_json(&self) -> aylis::json::serde_json::Value {
        let mut m = aylis::json::serde_json::Map::new();
        m.insert("text".into(), aylis::json::serde_json::Value::from(self.text.clone()));
        m.insert("icon".into(), aylis::json::serde_json::Value::from(self.icon.clone()));
        m.insert("data".into(), aylis::json::serde_json::Value::from(self.data.clone()));
        m.insert("expanded".into(), aylis::json::serde_json::Value::from(self.expanded));
        m.insert("children".into(), aylis::json::serde_json::Value::Array(self.children.iter().map(|r| r.to_json()).collect()));
        aylis::json::serde_json::Value::Object(m)
    }

    /// A lista em JSON, como a tela grava.
    pub fn list_text(items: &[Self]) -> String {
        aylis::json::serde_json::Value::Array(items.iter().map(Self::to_json).collect()).to_string()
    }

    /// A lista do texto com o JSON (vazia se não é uma lista).
    pub fn list_from_text(text: &str) -> Vec<Self> {
        aylis::json::serde_json::from_str::<aylis::json::serde_json::Value>(text).ok().and_then(|j| j.as_array().map(|a| a.iter().map(Self::from_json).collect())).unwrap_or_default()
    }
}

impl Default for TreeNode {
    fn default() -> Self {
        Self::from_json(&aylis::json::serde_json::Value::Null)
    }
}
include!("components/classes/Button.rs");
include!("components/classes/Calendar.rs");
include!("components/classes/Chart.rs");
include!("components/classes/CheckBox.rs");
include!("components/classes/ChipGroup.rs");
include!("components/classes/ClientDataSet.rs");
include!("components/classes/Clipboard.rs");
include!("components/classes/ColorPicker.rs");
include!("components/classes/Column.rs");
include!("components/classes/ComboBox.rs");
include!("components/classes/DBChart.rs");
include!("components/classes/DataGrid.rs");
include!("components/classes/DataModule.rs");
include!("components/classes/DataNavigator.rs");
include!("components/classes/DataSource.rs");
include!("components/classes/DateEdit.rs");
include!("components/classes/Edit.rs");
include!("components/classes/Expander.rs");
include!("components/classes/Field.rs");
include!("components/classes/Form.rs");
include!("components/classes/GroupBox.rs");
include!("components/classes/Image.rs");
include!("components/classes/Label.rs");
include!("components/classes/Layout.rs");
include!("components/classes/ListBox.rs");
include!("components/classes/ListView.rs");
include!("components/classes/LocalStorage.rs");
include!("components/classes/MainMenu.rs");
include!("components/classes/Markdown.rs");
include!("components/classes/Memo.rs");
include!("components/classes/MenuItem.rs");
include!("components/classes/MessageDialog.rs");
include!("components/classes/NumberBox.rs");
include!("components/classes/OpenDialog.rs");
include!("components/classes/OtpInput.rs");
include!("components/classes/PageControl.rs");
include!("components/classes/Pagination.rs");
include!("components/classes/Panel.rs");
include!("components/classes/PopupMenu.rs");
include!("components/classes/ProgressBar.rs");
include!("components/classes/RadioButton.rs");
include!("components/classes/RadioGroup.rs");
include!("components/classes/RangeSlider.rs");
include!("components/classes/Rating.rs");
include!("components/classes/SaveDialog.rs");
include!("components/classes/SegmentedControl.rs");
include!("components/classes/Snackbar.rs");
include!("components/classes/StatusBar.rs");
include!("components/classes/Stepper.rs");
include!("components/classes/Switch.rs");
include!("components/classes/TabControl.rs");
include!("components/classes/TabItem.rs");
include!("components/classes/TabStrip.rs");
include!("components/classes/TimeEdit.rs");
include!("components/classes/Timer.rs");
include!("components/classes/ToastStack.rs");
include!("components/classes/ToolBar.rs");
include!("components/classes/TrackBar.rs");
include!("components/classes/TreeView.rs");
include!("components/classes/VirtualList.rs");
include!("components/forms/principal.rs");
include!("components/forms/button_confirm.rs");
include!("components/forms/calendar_delivery.rs");
include!("components/forms/chart_code.rs");
include!("components/forms/check_box_terms.rs");
include!("components/forms/chip_group_filter.rs");
include!("components/forms/client_data_set_before_post.rs");
include!("components/forms/clipboard_copy.rs");
include!("components/forms/color_picker_tag.rs");
include!("components/forms/combo_box_dataset.rs");
include!("components/forms/combo_box_free_text.rs");
include!("components/forms/data_grid_open.rs");
include!("components/forms/data_module_data.rs");
include!("components/forms/data_module_summary.rs");
include!("components/forms/data_navigator_guard.rs");
include!("components/forms/data_source_status.rs");
include!("components/forms/date_edit_range.rs");
include!("components/forms/db_chart_sales.rs");
include!("components/forms/edit_email.rs");
include!("components/forms/edit_search.rs");
include!("components/forms/expander_filters.rs");
include!("components/forms/field_validate.rs");
include!("components/forms/form_close_query.rs");
include!("components/forms/list_box_tasks.rs");
include!("components/forms/list_view_contacts.rs");
include!("components/forms/local_storage_remember.rs");
include!("components/forms/main_menu_editor.rs");
include!("components/forms/markdown_preview.rs");
include!("components/forms/memo_counter.rs");
include!("components/forms/message_dialog_delete.rs");
include!("components/forms/number_box_total.rs");
include!("components/forms/open_dialog_image.rs");
include!("components/forms/otp_input_verify.rs");
include!("components/forms/page_control_wizard.rs");
include!("components/forms/pagination_pages.rs");
include!("components/forms/popup_menu_list.rs");
include!("components/forms/radio_button_payment.rs");
include!("components/forms/radio_group_shipping.rs");
include!("components/forms/range_slider_price.rs");
include!("components/forms/rating_feedback.rs");
include!("components/forms/save_dialog_export.rs");
include!("components/forms/segmented_control_period.rs");
include!("components/forms/snackbar_undo.rs");
include!("components/forms/stepper_order.rs");
include!("components/forms/switch_notifications.rs");
include!("components/forms/tab_control_lazy.rs");
include!("components/forms/tab_strip_documents.rs");
include!("components/forms/time_edit_hours.rs");
include!("components/forms/timer_autosave.rs");
include!("components/forms/timer_progress.rs");
include!("components/forms/toast_stack_saved.rs");
include!("components/forms/tool_bar_status.rs");
include!("components/forms/track_bar_volume.rs");
include!("components/forms/tree_view_categories.rs");
include!("components/forms/virtual_list_log.rs");
