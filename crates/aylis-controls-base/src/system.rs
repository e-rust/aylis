//! Componentes de sistema com tela: OpenDialog/SaveDialog, MessageDialog/MessageDlg e Toast (os
//! que não usam tela, como o Timer, estão no `aylis-controls-system`).

use aylis_core::messages::t;
use aylis_core::platform::{FileDialogOptions, NotificationPriority};
use aylis_core::PropEnum;
use aylis_core::{
    Align, Brush, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, Key, KeyEvent, LineCap, ModalResult,
    PaintCtx, PointF, RectF, Stroke, TextAlign, Ui, properties,
};

use aylis_controls_system::NotificationEvent;

use crate::{Button, Edit, Form, Label, Layout, Panel, ScrollBox, leaf_control};

// ---------------------------------------------------------------------------
// OpenDialog / SaveDialog

/// Lê o filtro (pares de descrição e padrões, separados por `|`): `Imagens|*.png;*.jpg|Todos|*.*`. O `*.*` (ou `*`) vira a
/// extensão `"*"`: todos os arquivos. Só os padrões, sem `|` (`*.png;*.jpg`), valem como um
/// filtro com eles mesmos de descrição.
pub fn parse_filter(filter: &str) -> Vec<(String, Vec<String>)> {
    // Os trechos vazios (um `||` a mais, o `|` no fim) ficam de fora: senão os pares de
    // nome e padrão se deslocavam e o filtro seguinte sumia.
    let mut parts: Vec<&str> = filter.split('|').filter(|p| !p.trim().is_empty()).collect();
    // Sem descrição: antes, o trecho sozinho ficava sem par e o filtro aceitava tudo.
    if parts.len() == 1 && !filter.contains('|') {
        parts.push(parts[0]);
    }
    parts
        .chunks(2)
        .filter_map(|pair| {
            let name = pair.first()?.trim();
            let exts: Vec<String> = pair
                .get(1)?
                .split(';')
                .map(|e| {
                    let e = e.trim().trim_start_matches("*.").trim_start_matches('.');
                    // Um padrão com curinga no nome (`rel_*.pdf`): o diálogo do sistema só
                    // filtra pela extensão.
                    match e.rsplit_once('.') {
                        Some((stem, ext)) if stem.contains(['*', '?']) && !ext.is_empty() => ext.to_string(),
                        _ => e.to_string(),
                    }
                })
                .filter(|e| !e.is_empty())
                .collect();
            Some((name.to_string(), exts))
        })
        .filter(|(_, exts)| !exts.is_empty())
        .collect()
}

/// Diálogo de abrir arquivo do sistema. Assíncrono:
/// [`OpenDialog::execute`] abre e, ao escolher, grava `file_name` e dispara `on_select`
/// (com a lista dos caminhos, um só sem `multiple`). Cancelar dispara
/// `on_cancel`. Em toda plataforma: o diálogo do sistema no desktop, o seletor do navegador,
/// o seletor de documentos do Android e do iOS. Leia e grave o caminho escolhido com
/// [`aylis_core::files`] (no navegador o arquivo fica na memória; salvar baixa).
///
/// No Android, um `filter` só de imagens e vídeos (`Fotos|*.jpg;*.png;*.mp4`, sem `*.*` nem
/// outro tipo) abre o seletor de fotos do sistema (a galeria, sem pedir a permissão de ler os
/// arquivos; com `multiple`, vários até o limite do sistema), no Android 13+ e no 11 e 12
/// atualizados; nos outros, o seletor de documentos. Com várias extensões da mesma família, a
/// galeria filtra pela família (`image/*`, `video/*`), não pela extensão.
#[derive(Default)]
pub struct OpenDialog {
    /// O título do diálogo; vazio: o do sistema.
    pub title: String,
    /// `Imagens|*.png;*.jpg|Todos|*.*`
    pub filter: String,
    /// A pasta em que o diálogo abre; vazio: a que o sistema escolher.
    pub initial_dir: String,
    /// O arquivo escolhido (com `multiple`, o primeiro; todos vão no `on_select`); antes de
    /// abrir, o nome sugerido.
    pub file_name: String,
    /// Deixa escolher vários arquivos de uma vez.
    pub multiple: bool,
    /// `file` (o padrão) escolhe arquivos; `folder`, uma pasta (decidido em 21/11). Os filtros
    /// não valem no modo pasta, e no navegador e no celular ele volta como cancelado.
    pub kind: DialogKind,
}

/// O que o [`OpenDialog`] escolhe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    #[default]
    File,
    Folder,
}

impl PropEnum for DialogKind {
    const NAMES: &'static [&'static str] = &["file", "folder"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::File, Self::Folder].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}


/// Diálogo de salvar arquivo do sistema. Igual ao [`OpenDialog`], com a extensão que entra quando
/// quem salva não digita uma (`default_ext`). O sistema confirma antes de sobrescrever; quando a
/// extensão entra depois dele, quem confirma é o Aylis (e o Não volta ao diálogo).
#[derive(Default)]
pub struct SaveDialog {
    pub dialog: OpenDialog,
    /// A extensão do arquivo digitado sem uma, com ou sem o ponto (`pdf`); vazia: o nome fica como
    /// foi digitado.
    pub default_ext: String,
}

/// `path` com a extensão `ext`, se o nome não tem uma (`relatorio` vira `relatorio.pdf`).
fn with_default_ext(path: &str, ext: &str) -> Option<String> {
    let ext = ext.trim().trim_start_matches('*').trim_start_matches('.');
    if ext.is_empty() || path.is_empty() || std::path::Path::new(path).extension().is_some_and(|e| !e.is_empty()) {
        return None;
    }
    Some(format!("{}.{ext}", path.trim_end_matches('.')))
}

/// O caminho escolhido para salvar, com a extensão padrão. No celular e no navegador ele não é um
/// arquivo do disco (um `content://`): lá a extensão vai no nome sugerido.
fn save_chosen(ui: &mut Ui, id: ComponentId, path: String) {
    let ext = ui.get::<SaveDialog>(id).map(|d| d.default_ext.clone()).unwrap_or_default();
    let disk = !cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios"));
    let Some(full) = with_default_ext(&path, &ext).filter(|_| disk) else { return dialog_selected(ui, id, vec![path]) };
    if !std::path::Path::new(&full).exists() {
        return dialog_selected(ui, id, vec![full]);
    }
    // O sistema perguntou pelo nome sem a extensão: este arquivo ele não viu.
    let name = std::path::Path::new(&full).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let text = t("O arquivo {} já existe. Substituir?").replacen("{}", &name, 1);
    message_dlg(ui, &text, DlgKind::Confirmation, &[ModalResult::Yes, ModalResult::No], move |ui, answer| {
        if answer == ModalResult::Yes {
            dialog_selected(ui, id, vec![full]);
        } else {
            let _ = ui.set_prop(id, "file_name", full);
            OpenDialog::execute(ui, id);
        }
    });
}

fn dialog_selected(ui: &mut Ui, id: ComponentId, paths: Vec<String>) {
    // O `file_name` é o primeiro; todos vão no `on_select`, como lista.
    let _ = ui.set_prop(id, "file_name", paths[0].clone());
    ui.fire(id, "on_select", &EventArgs::List(paths));
}

/// O `execute` pelo nome: o componente está fora do `Ui` durante o método, então abre em seguida.
fn invoke_execute(ctx: &mut EventCtx<'_>, class: &str, method: &str, execute: fn(&mut Ui, ComponentId)) -> Result<aylis_core::PropValue, String> {
    if method != "execute" {
        return Err(format!("{class} não tem o método '{method}'"));
    }
    let id = ctx.id;
    ctx.ui.poster().post_to(id, move |ui| execute(ui, id));
    Ok(aylis_core::PropValue::Null)
}

const EXECUTE: &[aylis_core::MethodInfo] = &[aylis_core::MethodInfo::new("execute", &[], None)];

fn run_file_dialog(ui: &mut Ui, id: ComponentId, options: FileDialogOptions) {
    let poster = ui.poster();
    let done = Box::new(move |paths: Vec<String>| {
        poster.post(move |ui| {
            if paths.is_empty() {
                ui.fire(id, "on_cancel", &EventArgs::None);
            } else if ui.get::<SaveDialog>(id).is_some() {
                save_chosen(ui, id, paths.into_iter().next().unwrap_or_default());
            } else {
                dialog_selected(ui, id, paths);
            }
        });
    });
    match ui.services_mut().file_dialogs.as_mut() {
        Some(service) => service.show(options, done),
        None => done(Vec::new()),
    }
}

impl OpenDialog {
    fn options(&self, save: bool) -> FileDialogOptions {
        FileDialogOptions {
            title: self.title.clone(),
            filters: parse_filter(&self.filter),
            directory: self.initial_dir.clone(),
            file_name: self.file_name.clone(),
            save,
            multiple: self.multiple && !save,
            owner: None,
            folder: self.kind == DialogKind::Folder && !save,
        }
    }

    /// Abre o diálogo (o `OpenDialog` ou o `SaveDialog` de `id`).
    pub fn execute(ui: &mut Ui, id: ComponentId) {
        // O SaveDialog primeiro: o `get::<OpenDialog>` também acha o de dentro dele.
        let options = if let Some(d) = ui.get::<SaveDialog>(id) {
            let mut options = d.dialog.options(true);
            if let Some(name) = with_default_ext(&options.file_name, &d.default_ext) {
                options.file_name = name;
            }
            options
        } else if let Some(d) = ui.get::<OpenDialog>(id) {
            d.options(false)
        } else {
            return;
        };
        // A janela do form do diálogo é a dona (o relatório do Tabernáculo, J02).
        let options = FileDialogOptions { owner: Some(ui.root_of(id)), ..options };
        run_file_dialog(ui, id, options);
    }
}

impl Component for OpenDialog {
    fn class_name(&self) -> &'static str {
        "OpenDialog"
    }

    properties! {
        title: String => "Appearance",
        filter: String => "Behavior",
        initial_dir: String => "Behavior",
        file_name: String => "Data",
        multiple: bool => "Behavior",
        kind: DialogKind => "Behavior";
        events: on_select: Vec<String>, on_cancel: ()
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        EXECUTE
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        invoke_execute(ctx, "OpenDialog", method, OpenDialog::execute)
    }
}

impl SaveDialog {
    pub fn execute(ui: &mut Ui, id: ComponentId) {
        OpenDialog::execute(ui, id);
    }
}

impl Component for SaveDialog {
    fn class_name(&self) -> &'static str {
        "SaveDialog"
    }

    properties! {
        default_ext: String => "Behavior"
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        EXECUTE
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.dialog)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.dialog)
    }
}

// ---------------------------------------------------------------------------
// MessageDlg

/// Tipo da mensagem (o ícone).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DlgKind {
    #[default]
    Information,
    Warning,
    Error,
    Confirmation,
}

impl PropEnum for DlgKind {
    const NAMES: &'static [&'static str] = &["information", "warning", "error", "confirmation"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Information, Self::Warning, Self::Error, Self::Confirmation].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Caixa de mensagem como componente: fica no form com o texto, o
/// tipo e os botões definidos no Object Inspector, e abre com [`MessageDialog::execute`].
/// Feita com o próprio aylis (igual no desktop, no celular e no navegador). Ao fechar,
/// dispara `on_close` com o botão escolhido (`"yes"`, `"no"`, `"ok"`, `"cancel"`...).
///
/// Com `input`, é a pergunta com um campo de texto (o [`prompt`]): `text` é o rótulo, `value`
/// o texto inicial e, depois do OK, o digitado; `required` não deixa confirmar vazio. `icon` e
/// `icon_color` trocam o ícone e a cor do círculo (vazios: os do tipo).
///
/// O teclado: o Tab anda pelos botões da esquerda para a direita, o Enter aperta o que tem o
/// foco e o Esc fecha com o Cancelar; sem ele, com o Não; sem os dois, com o primeiro botão
/// (em Abortar/Repetir/Ignorar, o Esc é o Abortar, como no Windows).
pub struct MessageDialog {
    /// Título da janela; vazio: o do tipo ("Confirmação", "Aviso"...).
    pub title: String,
    /// A mensagem (com `input`, o rótulo do campo).
    pub text: String,
    /// O tipo, que dá o ícone e o título padrão: `information`, `warning`, `error` ou
    /// `confirmation`.
    pub kind: DlgKind,
    /// Os botões, na ordem em que aparecem, separados por `,` ou `;`: `"yes,no"`,
    /// `"ok,cancel"`, `"yes,no,cancel"`... (um nome repetido conta uma vez).
    pub buttons: String,
    /// O ícone no círculo (um nome de ícone, `"pacote:nome"`); vazio: o do tipo.
    pub icon: String,
    /// A cor do círculo do ícone (um token do tema ou uma cor); vazio: a do tipo.
    pub icon_color: Option<Color>,
    /// Um campo de texto embaixo da mensagem (a pergunta do [`prompt`]).
    pub input: bool,
    /// O texto do campo: o inicial e, depois do OK, o digitado (o Cancelar não muda).
    pub value: String,
    /// Com `input`, o OK fica desligado enquanto o campo está vazio (só espaços contam como
    /// vazio).
    pub required: bool,
    /// Os textos dos botões, na ordem de `buttons` (`["Salvar", "Descartar"]`); o
    /// que faltar ou ficar vazio: o texto padrão do botão.
    pub captions: Vec<String>,
    /// Mostra o ícone redondo do tipo à esquerda (o padrão); desligado, só o texto.
    pub show_icon: bool,
    /// A confirmação de perigo (excluir, apagar): o primeiro botão em vermelho (o estilo
    /// `danger`), e o Esc e o Enter ficam no outro (não confirma sem querer).
    pub danger: bool,
}

impl Default for MessageDialog {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            kind: DlgKind::Information,
            buttons: "ok".into(),
            icon: String::new(),
            icon_color: None,
            input: false,
            value: String::new(),
            required: false,
            captions: Vec::new(),
            show_icon: true,
            danger: false,
        }
    }
}

impl MessageDialog {
    pub fn new(text: impl Into<String>, kind: DlgKind, buttons: &[ModalResult]) -> Self {
        let buttons = buttons.iter().map(|b| b.name()).collect::<Vec<_>>().join(",");
        Self { text: text.into(), kind, buttons, ..Default::default() }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Os botões de `buttons`, separados por `,` ou `;` (como o `captions`), cada um uma vez
    /// (nomes desconhecidos ficam de fora; nenhum: OK).
    pub fn button_list(&self) -> Vec<ModalResult> {
        let mut list = Vec::new();
        for b in self.buttons.split([',', ';']) {
            let found = ModalResult::NAMES.iter().position(|n| n.eq_ignore_ascii_case(b.trim())).and_then(ModalResult::from_index);
            if let Some(r) = found.filter(|r| *r != ModalResult::None && !list.contains(r)) {
                list.push(r);
            }
        }
        list
    }

    /// Abre a caixa do componente `id`; a resposta chega em `on_close`.
    pub fn execute(ui: &mut Ui, id: ComponentId) -> Option<ComponentId> {
        Self::execute_then(ui, id, |_, _| {})
    }

    /// Como [`execute`](Self::execute), e também chama `then` com o botão escolhido (para
    /// quem prefere tratar a resposta no lugar em que abriu).
    pub fn execute_then(ui: &mut Ui, id: ComponentId, then: impl FnOnce(&mut Ui, ModalResult) + 'static) -> Option<ComponentId> {
        let d = ui.get::<MessageDialog>(id)?;
        let (title, text, kind) = (d.title.clone(), d.text.clone(), d.kind);
        let mut buttons = d.button_list();
        // A pergunta com campo sem botões escolhidos: OK e Cancelar.
        if d.input && d.buttons.trim() == "ok" {
            buttons = vec![ModalResult::Ok, ModalResult::Cancel];
        }
        let extras = BoxExtras {
            icon: d.icon.clone(),
            icon_color: d.icon_color.map(aylis_core::ColorRef::Value),
            input: d.input.then(|| (d.value.clone(), d.required)),
            hide_icon: !d.show_icon,
        };
        let captions: Vec<String> = d.captions.iter().map(|c| c.trim().to_string()).collect();
        let captions: Vec<&str> = captions.iter().map(String::as_str).collect();
        let danger = d.danger;
        Some(message_box(ui, &title, &text, kind, &buttons, &captions, danger, extras, move |ui, result, value| {
            if let (Some(value), true) = (value, matches!(result, ModalResult::Ok | ModalResult::Yes)) {
                if let Some(d) = ui.get_mut::<MessageDialog>(id) {
                    d.value = value;
                }
            }
            ui.fire(id, "on_close", &EventArgs::Text(result.name().to_string()));
            then(ui, result);
        }))
    }
}

impl Component for MessageDialog {
    fn class_name(&self) -> &'static str {
        "MessageDialog"
    }

    properties! {
        title: String => "Appearance",
        text: String => "Appearance",
        kind: DlgKind => "Appearance",
        buttons: String => "Behavior",
        icon: String => "Appearance",
        icon_color: Option<Color> => "Appearance",
        input: bool => "Behavior",
        value: String => "Data",
        required: bool => "Behavior",
        captions: Vec<String> => "Appearance",
        show_icon: bool => "Appearance",
        danger: bool => "Appearance";
        events: on_close: aylis_core::ModalResult
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        EXECUTE
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        invoke_execute(ctx, "MessageDialog", method, |ui, id| {
            MessageDialog::execute(ui, id);
        })
    }
}

/// Uma caixa de mensagem feita com o próprio aylis: funciona igual
/// no desktop, no celular e no navegador. Não bloqueia: `on_close` recebe o botão
/// escolhido (Esc = `Cancel`, ou `No` se não houver Cancelar).
///
/// ```ignore
/// message_dlg(ui, "Excluir o cliente?", DlgKind::Confirmation, &[ModalResult::Yes, ModalResult::No], |ui, r| {
///     if r == ModalResult::Yes { /* ... */ }
/// });
/// ```
pub fn message_dlg(
    ui: &mut Ui,
    text: &str,
    kind: DlgKind,
    buttons: &[ModalResult],
    on_close: impl FnOnce(&mut Ui, ModalResult) + 'static,
) -> ComponentId {
    message_box(ui, "", text, kind, buttons, &[], false, BoxExtras::default(), move |ui, r, _| on_close(ui, r))
}

/// O [`message_dlg`] com o título (`title` vazio: o do tipo, como no `message_dlg`).
pub fn message_dlg_titled(
    ui: &mut Ui,
    title: &str,
    text: &str,
    kind: DlgKind,
    buttons: &[ModalResult],
    on_close: impl FnOnce(&mut Ui, ModalResult) + 'static,
) -> ComponentId {
    message_box(ui, title, text, kind, buttons, &[], false, BoxExtras::default(), move |ui, r, _| on_close(ui, r))
}

/// A pergunta com um campo de texto (o `InputQuery`): `title`, o rótulo `label` e o texto
/// inicial `value`, com OK e Cancelar. `on_close` recebe o texto no OK e `None` no Cancelar (ou
/// no Esc). Feita sobre a mesma caixa do [`message_dlg`]; para não aceitar vazio, veja
/// [`set_prompt_required`]; para o ícone, [`set_dialog_icon`]. Um campo só: mais que isso é
/// um form do app.
///
/// ```ignore
/// prompt(ui, "Novo perfil", "Nome do perfil:", "", |ui, nome| {
///     if let Some(nome) = nome { criar_perfil(ui, &nome); }
/// });
/// ```
pub fn prompt(ui: &mut Ui, title: &str, label: &str, value: &str, on_close: impl FnOnce(&mut Ui, Option<String>) + 'static) -> ComponentId {
    let extras = BoxExtras { input: Some((value.to_string(), false)), ..Default::default() };
    message_box(ui, title, label, DlgKind::Confirmation, &[ModalResult::Ok, ModalResult::Cancel], &[], false, extras, move |ui, r, value| {
        on_close(ui, if r == ModalResult::Ok { value } else { None })
    })
}

/// Liga ou desliga o "não aceita vazio" no campo de um [`prompt`] aberto: o OK só fica ligado
/// com algum texto (só espaços contam como vazio). `dialog` é o que o `prompt` devolveu.
pub fn set_prompt_required(ui: &mut Ui, dialog: ComponentId, required: bool) {
    let Some(input) = dialog_part::<DlgInput>(ui, dialog) else { return };
    if let Some(i) = ui.get_mut::<DlgInput>(input) {
        i.required = required;
    }
    update_ok(ui, dialog);
}

/// Troca o ícone e a cor do círculo de uma caixa aberta (o [`message_dlg`], o [`confirm`], o
/// [`show_message`], o [`prompt`]; `dialog` é o que eles devolvem): `icon` é um nome de ícone
/// (vazio: o do tipo) e `color` um token do tema ou uma cor (`None`: a do tipo).
///
/// ```ignore
/// let caixa = confirm(ui, "Excluir", "Excluir o perfil?", "Excluir", true, |_, _| {});
/// set_dialog_icon(ui, caixa, "delete", Some(ColorRef::Token("danger".into())));
/// ```
pub fn set_dialog_icon(ui: &mut Ui, dialog: ComponentId, icon: &str, color: Option<aylis_core::ColorRef>) {
    let Some(id) = dialog_part::<DlgIcon>(ui, dialog) else { return };
    if let Some(i) = ui.get_mut::<DlgIcon>(id) {
        i.icon = icon.to_string();
        i.color = color;
    }
}

/// O pedaço da caixa (o ícone, o campo) do tipo `T`.
fn dialog_part<T: Component + 'static>(ui: &Ui, dialog: ComponentId) -> Option<ComponentId> {
    let mut stack = ui.children(dialog).to_vec();
    while let Some(id) = stack.pop() {
        if ui.get::<T>(id).is_some() {
            return Some(id);
        }
        stack.extend(ui.children(id).iter().copied());
    }
    None
}

/// Liga o OK da pergunta só quando o campo pode ser aceito (o `required`).
fn update_ok(ui: &mut Ui, dialog: ComponentId) {
    let Some(input) = dialog_part::<DlgInput>(ui, dialog) else { return };
    let Some(i) = ui.get::<DlgInput>(input) else { return };
    let (edit, Some(ok), required) = (i.edit, i.ok, i.required) else { return };
    let text = ui.get_prop(edit, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default();
    let _ = ui.set_prop(ok, "enabled", !required || !text.trim().is_empty());
}

/// Pergunta de sim ou não com os textos do app: `title`, `text`, o botão `ok` (ao lado do
/// "Cancelar"); `danger` pinta o botão de vermelho (excluir, apagar). `on_close` recebe
/// `true` no OK.
pub fn confirm(ui: &mut Ui, title: &str, text: &str, ok: &str, danger: bool, on_close: impl FnOnce(&mut Ui, bool) + 'static) -> ComponentId {
    confirm_with(ui, title, text, &[ok], danger, on_close)
}

/// O [`confirm`] com os textos dos dois botões na ordem (`["Excluir", "Manter"]`): o que
/// faltar ou vier vazio fica com o padrão (OK e Cancelar). `on_close` recebe `true` no primeiro.
pub fn confirm_with(ui: &mut Ui, title: &str, text: &str, captions: &[&str], danger: bool, on_close: impl FnOnce(&mut Ui, bool) + 'static) -> ComponentId {
    confirm_with_icon(ui, title, text, captions, danger, true, on_close)
}

/// O [`confirm_with`] escolhendo se o ícone redondo aparece (`show_icon` desligado: só o
/// texto e os botões, como numa folha de confirmação do celular).
pub fn confirm_with_icon(
    ui: &mut Ui,
    title: &str,
    text: &str,
    captions: &[&str],
    danger: bool,
    show_icon: bool,
    on_close: impl FnOnce(&mut Ui, bool) + 'static,
) -> ComponentId {
    let kind = if danger { DlgKind::Warning } else { DlgKind::Confirmation };
    let extras = BoxExtras { hide_icon: !show_icon, ..Default::default() };
    message_box(ui, title, text, kind, &[ModalResult::Ok, ModalResult::Cancel], captions, danger, extras, move |ui, r, _| {
        on_close(ui, r == ModalResult::Ok)
    })
}

/// O que a caixa tem além do texto e dos botões: o ícone e a cor escolhidos pelo app, o
/// campo da pergunta (o texto inicial e se é obrigatório) e a caixa sem o ícone.
#[derive(Default)]
struct BoxExtras {
    icon: String,
    icon_color: Option<aylis_core::ColorRef>,
    input: Option<(String, bool)>,
    hide_icon: bool,
}

/// O campo da pergunta: o `Edit` e o OK que ele liga e desliga (o `required`). Não pinta nada.
struct DlgInput {
    base: ControlBase,
    edit: ComponentId,
    ok: Option<ComponentId>,
    required: bool,
}

impl Component for DlgInput {
    leaf_control!("DlgInput");
}

/// A caixa de mensagem (do [`message_dlg`] e do [`MessageDialog`]); `title` vazio: o do tipo.
fn message_box(
    ui: &mut Ui,
    title: &str,
    text: &str,
    kind: DlgKind,
    buttons: &[ModalResult],
    captions: &[&str],
    danger: bool,
    extras: BoxExtras,
    on_close: impl FnOnce(&mut Ui, ModalResult, Option<String>) + 'static,
) -> ComponentId {
    let title = if title.is_empty() {
        aylis_core::messages::t(match kind {
            DlgKind::Information => "Informação",
            DlgKind::Warning => "Aviso",
            DlgKind::Error => "Erro",
            DlgKind::Confirmation => "Confirmação",
        })
        .to_string()
    } else {
        title.to_string()
    };
    let form = ui.add_root(Form::new(title.clone(), 440.0, 200.0));
    let _ = ui.set_prop(form, "border_style", "single");
    // Onde cada form ocupa a tela toda (o celular, o navegador numa tela estreita), a caixa é um
    // alerta no meio: o form cobre a tela com um véu, e o conteúdo vai num cartão.
    let compact = ui.forms_fill_the_screen();
    let screen = ui.open_forms().last().and_then(|&f| ui.control(f)).map_or(360.0, |cb| cb.width());
    // No desktop, com o `dialogs_in_window`: o mesmo cartão, por cima da janela ativa.
    let window = if compact { None } else { window_for_dialog(ui) };
    let (compact, screen) = match window {
        // Numa janela estreita, as medidas do celular.
        Some((_, size)) if size.width < TEXT_MAX_WIDTH + ICON_SIZE + ICON_GAP + 2.0 * (BOX_PADDING + ALERT_MARGIN) => (true, size.width),
        _ => (compact, screen),
    };
    let card_in_form = compact || window.is_some();
    let host = if card_in_form { alert_card(ui, form, &title, window.is_some()) } else { form };
    if let Some(cb) = ui.control_mut(host) {
        cb.set_padding(BOX_PADDING);
    }
    // O rodapé pelo estilo `MessageDialog.footer` do tema, quando houver: `gap` é o espaço
    // entre o texto e os botões (14 sem o tema) e `padding`, o de dentro do rodapé (a altura é
    // a dos botões, 36, mais o de cima e o de baixo). O relatório do Tabernáculo, L15: o rodapé
    // tinha 50 px fixos (36 + 14), e o HTML do console, 44,7.
    let (footer_gap, footer_padding) = footer_metrics(ui.theme());
    let footer_height = FOOTER_HEIGHT + footer_padding.top + footer_padding.bottom;
    let footer = ui.add(Layout::default(), host);
    if let Some(cb) = ui.control_mut(footer) {
        cb.set_align(Align::Bottom).set_height(footer_height).set_margins([0.0, footer_gap, 0.0, 0.0]).set_padding(footer_padding);
    }
    let buttons: Vec<ModalResult> = if buttons.is_empty() { vec![ModalResult::Ok] } else { buttons.to_vec() };
    // O Esc: o Cancelar, o Não ou, sem eles, o único botão (o mesmo que fechar pelo X).
    let escape = if buttons.contains(&ModalResult::Cancel) {
        ModalResult::Cancel
    } else if buttons.contains(&ModalResult::No) {
        ModalResult::No
    } else {
        buttons[0]
    };
    // Os botões numa fileira à direita, na ordem da lista da esquerda para a direita: a ordem
    // dos filhos é a do Tab (com `align: right` direto no rodapé, a ordem dos filhos ficava ao
    // contrário da que se vê, e o Tab andava de trás para a frente).
    let row = ui.add(Layout::default(), footer);
    // No alerta, um do lado do outro com a largura do cartão; se algum texto não cabe, um embaixo
    // do outro.
    let card = (screen - 2.0 * ALERT_MARGIN).clamp(200.0, ALERT_WIDTH);
    let caption_of = |index: usize, result: ModalResult| {
        captions.get(index).filter(|c| !c.trim().is_empty()).map_or_else(|| aylis_core::messages::t(button_text(result)).to_string(), |c| c.to_string())
    };
    let share = (card - 2.0 * BOX_PADDING - (buttons.len() - 1) as f32 * BUTTON_GAP) / buttons.len() as f32;
    let column = compact && {
        let style = aylis_core::TextStyle { font: ui.font_of(footer), ..Default::default() };
        buttons.len() > 1 && buttons.iter().enumerate().any(|(i, b)| ui.measure_text_wrapped(&caption_of(i, *b), &style, f32::MAX).width + ALERT_BUTTON_PADDING > share)
    };
    let buttons_height = if column { buttons.len() as f32 * (FOOTER_HEIGHT + BUTTON_GAP) - BUTTON_GAP } else { FOOTER_HEIGHT };
    let footer_height = footer_height - FOOTER_HEIGHT + buttons_height;
    if let Some(cb) = ui.control_mut(footer) {
        cb.set_height(footer_height);
    }
    if let Some(cb) = ui.control_mut(row) {
        if compact {
            cb.set_align(Align::Client);
        } else {
            cb.set_align(Align::Right).set_width(buttons.len() as f32 * (BUTTON_WIDTH + BUTTON_GAP));
        }
    }
    let mut button_captions = Vec::with_capacity(buttons.len());
    let mut ok_button = None;
    let mut focus_escape = None;
    for (index, result) in buttons.iter().enumerate() {
        // `i` conta do último para o primeiro: o primeiro da lista é o principal.
        let i = buttons.len() - 1 - index;
        let caption = caption_of(index, *result);
        button_captions.push(caption.clone());
        let b = ui.add(Button::new(caption), row);
        if let Some(cb) = ui.control_mut(b) {
            let gap = if index > 0 { BUTTON_GAP } else { 0.0 };
            if column {
                cb.set_align(Align::Top).set_height(FOOTER_HEIGHT).set_margins([0.0, gap, 0.0, 0.0]);
            } else if compact {
                cb.set_align(Align::Left).set_width(share).set_margins([gap, 0.0, 0.0, 0.0]);
            } else {
                cb.set_align(Align::Left).set_width(BUTTON_WIDTH).set_margins([BUTTON_GAP, 0.0, 0.0, 0.0]);
            }
        }
        let _ = ui.set_prop(b, "modal_result", result.name());
        // O botão do Esc é o `cancel_button` do diálogo: sem ele, o Esc não fechava o `confirm`.
        if *result == escape {
            let _ = ui.set_prop(b, "cancel_button", true);
        }
        // Com o campo, o Enter nele confirma (o OK, ou o Sim, é o botão padrão).
        if extras.input.is_some() && matches!(result, ModalResult::Ok | ModalResult::Yes) && ok_button.is_none() {
            let _ = ui.set_prop(b, "default_button", true);
            ok_button = Some(b);
        }
        if i + 1 < buttons.len() {
            let _ = ui.set_prop(b, "style", "flat");
        } else {
            if danger {
                let _ = ui.set_prop(b, "style", "danger");
            }
            ui.set_focus(b);
        }
        // Na caixa perigosa (excluir, apagar), o foco começa no botão do Esc: o Enter sem
        // pensar não confirma.
        if danger && *result == escape && buttons.len() > 1 {
            focus_escape = Some(b);
        }
    }
    if let Some(b) = focus_escape {
        ui.set_focus(b);
    }
    // O Ctrl+C copia a caixa inteira, no formato do Windows (o ícone atende o atalho).
    let rule = "---------------------------";
    let copy = format!("{rule}\n{title}\n{rule}\n{text}\n{rule}\n{}\n{rule}\n", button_captions.join("   "));
    let icon = ui.add(DlgIcon { base: ControlBase::new(ICON_SIZE, ICON_SIZE), kind, copy, icon: extras.icon, color: extras.icon_color }, host);
    // Sem o ícone, a peça continua (ela atende o Ctrl+C), sem largura e sem pintar.
    let icon_width = if extras.hide_icon { 0.0 } else { ICON_SIZE + ICON_GAP };
    if let Some(cb) = ui.control_mut(icon) {
        cb.set_align(Align::Left);
        if extras.hide_icon {
            cb.set_width(0.0);
        } else {
            cb.set_margins([0.0, 0.0, ICON_GAP, 0.0]);
        }
    }
    // A pergunta: o campo embaixo do rótulo, ao lado do ícone, com o foco.
    let input = extras.input.map(|(value, required)| {
        let edit = ui.add(Edit::new(value), host);
        if let Some(cb) = ui.control_mut(edit) {
            cb.set_align(Align::Bottom).set_height(INPUT_HEIGHT).set_margins([0.0, INPUT_GAP, 0.0, 0.0]);
        }
        let marker = ui.add(DlgInput { base: ControlBase::new(0.0, 0.0), edit, ok: ok_button, required }, host);
        if let Some(cb) = ui.control_mut(marker) {
            cb.set_visible(false);
        }
        ui.on(edit, "on_change", move |ui, _, _| update_ok(ui, form));
        update_ok(ui, form);
        ui.set_focus(edit);
        edit
    });
    // A janela no tamanho do texto: a largura da linha mais comprida (até um máximo, depois
    // quebra) e a altura das linhas; passou da altura máxima, o texto rola.
    let label = ui.add(Label::new(text), host);
    let _ = ui.set_prop(label, "wrap", true);
    let _ = ui.set_prop(label, "v_align", "leading");
    let style = aylis_core::TextStyle { font: ui.font_of(label), wrap: true, ..Default::default() };
    let text_width = if compact {
        (card - 2.0 * BOX_PADDING - icon_width).max(80.0)
    } else {
        (ui.measure_text_wrapped(text, &style, TEXT_MAX_WIDTH).width.ceil() + 2.0).clamp(TEXT_MIN_WIDTH, TEXT_MAX_WIDTH)
    };
    let text_height = ui.measure_text_wrapped(text, &style, text_width).height.ceil() + 2.0;
    let mut client_width = text_width;
    let input_height = if input.is_some() { INPUT_HEIGHT + INPUT_GAP } else { 0.0 };
    // Dentro da janela, o cartão cabe nela, e o resto do texto rola.
    let max_text = window.map_or(TEXT_MAX_HEIGHT, |(_, size)| {
        let around = 2.0 * (BOX_PADDING + ALERT_MARGIN) + ALERT_TITLE + input_height + footer_gap + footer_height;
        (size.height - around).clamp(ICON_SIZE, TEXT_MAX_HEIGHT)
    });
    if text_height > max_text {
        let scroller = ui.add(ScrollBox::default(), host);
        let bar = ui.control(scroller).map_or(0.0, |cb| cb.padding().right);
        if let Some(cb) = ui.control_mut(scroller) {
            cb.set_align(Align::Client);
        }
        let _ = ui.set_parent(label, Some(scroller));
        if let Some(cb) = ui.control_mut(label) {
            cb.set_align(Align::Top).set_height(text_height);
        }
        client_width += bar;
    } else if let Some(cb) = ui.control_mut(label) {
        cb.set_align(Align::Client);
    }
    let buttons_width = buttons.len() as f32 * (BUTTON_WIDTH + BUTTON_GAP);
    let width = (BOX_PADDING * 2.0 + icon_width + client_width).max(BOX_PADDING * 2.0 + buttons_width);
    let icon_height = if extras.hide_icon { 0.0 } else { ICON_SIZE };
    let text_area = (text_height.min(max_text) + input_height).max(icon_height);
    let height = BOX_PADDING * 2.0 + text_area + footer_gap + footer_height;
    if let Some(cb) = ui.control_mut(host) {
        if compact {
            cb.set_width(card).set_height((height + ALERT_TITLE).ceil());
        } else {
            cb.set_width(width.ceil()).set_height((height + if card_in_form { ALERT_TITLE } else { 0.0 }).ceil());
        }
    }
    let closed = move |ui: &mut Ui, result| {
        let result = if result == ModalResult::None { escape } else { result };
        let value = input.and_then(|edit| ui.get_prop(edit, "text").ok()).and_then(|v| v.to_str().ok().map(str::to_string));
        ui.free(form);
        on_close(ui, result, value);
    };
    if let Some((container, _)) = window {
        // O foco escolhido acima (o botão do Esc na caixa perigosa, o campo da pergunta): o
        // `show_modal_in` o põe no primeiro da ordem do Tab.
        let focus = ui.focused(form);
        let _ = ui.show_modal_in(form, container, closed);
        // O form cobre a janela (o véu já a escurece) e o cartão fica no meio: no tamanho do
        // cartão, o form cortaria a sombra dele.
        if let Some(cb) = ui.control_mut(form) {
            cb.set_align(Align::Client);
        }
        if let Some(focus) = focus {
            ui.set_focus(focus);
        }
    } else {
        let _ = ui.show_modal(form, closed);
    }
    form
}

/// A janela que recebe a caixa de mensagem dentro dela (o `dialogs_in_window`) e o tamanho: a
/// ativa ou a aberta por último. Escondida, minimizada ou pequena demais para o cartão, nenhuma: a
/// pergunta ficaria fora da vista.
fn window_for_dialog(ui: &Ui) -> Option<(ComponentId, aylis_core::SizeF)> {
    if !ui.dialogs_in_window() {
        return None;
    }
    let form = ui.active_form().or_else(|| ui.open_forms().last().copied())?;
    let size = ui.control(form).map(|cb| aylis_core::SizeF::new(cb.width(), cb.height()))?;
    (!ui.is_hidden(form) && !ui.is_minimized(form) && size.width >= 280.0 && size.height >= 220.0).then_some((form, size))
}

/// O form da caixa no celular: um véu na tela toda, com o form de baixo à vista, e o cartão no
/// meio com o título (não há barra de janela que o mostre). Devolve o cartão. Dentro de uma
/// janela (`in_window`), o véu é o do `show_modal_in`.
fn alert_card(ui: &mut Ui, form: ComponentId, title: &str, in_window: bool) -> ComponentId {
    // O tamanho da tela, para o primeiro quadro (a plataforma põe o dela depois).
    if let Some((w, h)) = ui.open_forms().last().and_then(|&f| ui.control(f)).map(|cb| (cb.width(), cb.height())) {
        if let Some(cb) = ui.control_mut(form) {
            cb.set_size(w, h);
        }
    }
    if in_window {
        let _ = ui.set_prop(form, "fill", "#00000000");
    } else {
        ui.set_overlay_form(form, true);
        let _ = ui.set_prop(form, "fill", "#00000066");
    }
    let card = ui.add(Panel::default(), form);
    let _ = ui.set_prop(card, "style", "overlay");
    if let Some(cb) = ui.control_mut(card) {
        cb.set_align(Align::Center);
    }
    let heading = ui.add(Label::new(title), card);
    let _ = ui.set_prop(heading, "bold", true);
    let _ = ui.set_prop(heading, "v_align", "leading");
    if let Some(cb) = ui.control_mut(heading) {
        cb.set_align(Align::Top).set_height(ALERT_TITLE);
    }
    card
}

/// O espaço acima do rodapé da caixa de mensagem e o de dentro dele: o `gap` e o `padding`
/// do estilo `MessageDialog.footer` do tema, ou 14 e nada.
fn footer_metrics(theme: &aylis_core::Theme) -> (f32, aylis_core::Bounds) {
    if !theme.styles.contains_key("MessageDialog.footer") {
        return (FOOTER_GAP, aylis_core::Bounds::ZERO);
    }
    let look = theme.resolve(&["MessageDialog.footer"], "", aylis_core::ControlState::default());
    (look.gap.unwrap_or(FOOTER_GAP).max(0.0), look.padding)
}

/// Mensagem simples com OK.
pub fn show_message(ui: &mut Ui, text: &str) -> ComponentId {
    message_dlg(ui, text, DlgKind::Information, &[ModalResult::Ok], |_, _| {})
}

fn button_text(result: ModalResult) -> &'static str {
    match result {
        ModalResult::Ok => "OK",
        ModalResult::Cancel => "Cancelar",
        ModalResult::Yes => "Sim",
        ModalResult::No => "Não",
        ModalResult::Abort => "Abortar",
        ModalResult::Retry => "Repetir",
        ModalResult::Ignore => "Ignorar",
        ModalResult::Close => "Fechar",
        ModalResult::None => "",
    }
}

// As medidas da caixa de mensagem.
const BOX_PADDING: f32 = 18.0;
const ICON_SIZE: f32 = 36.0;
const ICON_GAP: f32 = 14.0;
const FOOTER_HEIGHT: f32 = 36.0;
const FOOTER_GAP: f32 = 14.0;
const BUTTON_WIDTH: f32 = 100.0;
const BUTTON_GAP: f32 = 8.0;
/// O campo da pergunta ([`prompt`]) e o espaço entre ele e o rótulo.
const INPUT_HEIGHT: f32 = 32.0;
const INPUT_GAP: f32 = 10.0;
const TEXT_MIN_WIDTH: f32 = 240.0;
const TEXT_MAX_WIDTH: f32 = 520.0;
/// Acima disto o texto rola (a caixa de pânico mostra a mensagem inteira).
const TEXT_MAX_HEIGHT: f32 = 360.0;

// As do alerta do celular: a maior largura do cartão, a folga até a borda da tela, a linha do
// título e a sobra dos lados do texto de um botão.
const ALERT_WIDTH: f32 = 400.0;
const ALERT_MARGIN: f32 = 24.0;
const ALERT_TITLE: f32 = 32.0;
const ALERT_BUTTON_PADDING: f32 = 24.0;

/// O ícone redondo da caixa de mensagem. Atende também o Ctrl+C da caixa (`copy`). `icon` e
/// `color` são os escolhidos pelo app ([`set_dialog_icon`]); vazios, os do tipo.
struct DlgIcon {
    base: ControlBase,
    kind: DlgKind,
    copy: String,
    icon: String,
    color: Option<aylis_core::ColorRef>,
}

impl Component for DlgIcon {
    leaf_control!("DlgIcon");

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let (token, on, glyph) = match self.kind {
            DlgKind::Information => ("primary", "on_primary", "i"),
            DlgKind::Warning => ("warning", "on_warning", "!"),
            DlgKind::Error => ("danger", "on_danger", ""),
            DlgKind::Confirmation => ("primary", "on_primary", "?"),
        };
        // O círculo ocupa o controle inteiro (sem sobra em volta).
        let side = ctx.rect.width.min(ctx.rect.height);
        let r = RectF::new(ctx.rect.x + (ctx.rect.width - side) / 2.0, ctx.rect.y + (ctx.rect.height - side) / 2.0, side, side);
        let fill = self.color.as_ref().map_or_else(|| ctx.theme.color(token), |c| ctx.theme.color_of(c));
        canvas.fill_ellipse(r, &Brush::Solid(fill));
        // A cor sobre o círculo; o tema sem ela usa a do texto sobre o primário. Com a cor do
        // app, o `on_` do token escolhido ou, numa cor solta, o texto claro ou escuro do tema
        // pelo brilho dela.
        let color = match &self.color {
            None => ctx.theme.colors.get(on).copied().unwrap_or_else(|| ctx.theme.color("on_primary")),
            Some(aylis_core::ColorRef::Token(t)) if ctx.theme.colors.contains_key(&format!("on_{t}")) => ctx.theme.color(&format!("on_{t}")),
            Some(_) => readable_on(ctx, fill),
        };
        if !self.icon.is_empty() {
            let inner = side * 0.56;
            ctx.draw_icon(canvas, &self.icon, RectF::new(r.x + (side - inner) / 2.0, r.y + (side - inner) / 2.0, inner, inner), color);
            return;
        }
        if glyph.is_empty() {
            // O X em dois traços, no centro exato do círculo (o "✕" da fonte fica fora do
            // centro, e cada fonte num lugar).
            let (c, arm) = (r.center(), side * 0.2);
            let stroke = Stroke { cap: LineCap::Round, ..Stroke::new(color, (side * 0.09).max(2.0)) };
            canvas.draw_line(PointF::new(c.x - arm, c.y - arm), PointF::new(c.x + arm, c.y + arm), &stroke);
            canvas.draw_line(PointF::new(c.x - arm, c.y + arm), PointF::new(c.x + arm, c.y - arm), &stroke);
            return;
        }
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        text.v_align = TextAlign::Center;
        text.color = color;
        text.font.size = (side * 0.56).round();
        text.font.weight = aylis_core::FontWeight::Bold;
        canvas.draw_text(glyph, r, &text);
    }

    fn shortcut(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ctrl = event.modifiers.ctrl || event.modifiers.meta;
        if ctrl && !event.modifiers.alt && matches!(event.key, Key::Char('c' | 'C')) {
            aylis_core::clipboard::set_text(ctx.ui, &self.copy);
            ctx.set_handled();
        }
    }
}

/// A cor do tema que se lê sobre `fill`: o `on_primary` sobre uma cor escura, o `text` (do
/// tema claro) sobre uma clara.
fn readable_on(ctx: &PaintCtx<'_>, fill: Color) -> Color {
    let luminance = (0.299 * fill.r as f32 + 0.587 * fill.g as f32 + 0.114 * fill.b as f32) / 255.0;
    let (light, dark) = (ctx.theme.color("on_primary"), ctx.theme.color("text"));
    let lum = |c: Color| (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0;
    // As duas candidatas, a que mais se afasta do fundo.
    if (lum(light) - luminance).abs() >= (lum(dark) - luminance).abs() { light } else { dark }
}

// ---------------------------------------------------------------------------
// Toast

/// Aviso rápido no rodapé da tela, que some sozinho (como o toast do Android). Funciona
/// em qualquer plataforma; não rouba o foco.
pub fn toast(ui: &mut Ui, text: &str) {
    let Some(form) = ui.open_forms().last().copied().or_else(|| ui.roots().first().copied()) else { return };
    let size = ui.bounds(form).map_or((360.0, 640.0), |b| (b.width, b.height));
    let width = (text.chars().count() as f32 * 8.0 + 48.0).clamp(160.0, (size.0 - 32.0).max(160.0));
    // O texto longo quebra em linhas (até a altura caber no form), em vez de cortar.
    let font = ui.theme().resolve(&["Toast"], "", aylis_core::ControlState::default()).font;
    let mut style = aylis_core::TextStyle { font, wrap: true, ..Default::default() };
    style.h_align = TextAlign::Center;
    let text_height = ui.measure_text_wrapped(text, &style, width - TOAST_PAD * 2.0).height;
    let height = (text_height + TOAST_PAD * 2.0).clamp(TOAST_HEIGHT, (size.1 / 2.0).max(TOAST_HEIGHT));
    // Os avisos que ainda estão na tela ficam embaixo: o novo sobe acima deles.
    let shown: Vec<ComponentId> = ui.children(form).iter().copied().filter(|&c| ui.get::<Toast>(c).is_some()).collect();
    let above: f32 = shown.into_iter().filter_map(|c| ui.bounds(c)).map(|b| b.height + TOAST_GAP).sum();
    let mut base = ControlBase::new(width, height);
    base.set_rect((size.0 - width) / 2.0, (size.1 - height - 32.0 - above).max(0.0), width, height).set_hit_test(false);
    ui.add(Toast { base, text: text.to_string() }, form);
}

/// A altura mínima do aviso, o espaço de dentro e o vão entre dois avisos na tela.
const TOAST_HEIGHT: f32 = 44.0;
const TOAST_PAD: f32 = 12.0;
const TOAST_GAP: f32 = 8.0;

struct Toast {
    base: ControlBase,
    text: String,
}

impl Component for Toast {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    leaf_control!("Toast");

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        let r = ctx.rect;
        // As cores do tema, invertidas (o fundo na cor do texto e o texto na da superfície),
        // como o toast do sistema: lê-se no tema claro e no escuro.
        let radius = (r.height / 2.0).min(TOAST_HEIGHT / 2.0);
        canvas.fill_rect(r.offset(0.0, 2.0), radius, &Brush::Solid(ctx.theme.color("text").with_opacity(0.18)));
        canvas.fill_rect(r, radius, &Brush::Solid(ctx.theme.color("text").with_opacity(0.94)));
        let mut text = ctx.text_style();
        text.h_align = TextAlign::Center;
        text.v_align = TextAlign::Center;
        text.wrap = true;
        text.color = ctx.theme.color("surface");
        canvas.draw_text(&self.text, r.inflate(-TOAST_PAD), &text);
    }
}

impl aylis_core::Timed for Toast {
    fn timer_interval(&self) -> Option<f64> {
        Some(2.5)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        let id = ctx.id;
        ctx.ui.poster().post(move |ui| {
            ui.free(id);
        });
    }
}

// ---------------------------------------------------------------------------
// Notification

/// Notificação do sistema (o toast do Windows, que fica na central de notificações). Não
/// visual: `Notification::show(ui, id)` mostra. Onde o sistema não oferece (navegador),
/// vira um aviso dentro do app ([`toast`]).
///
/// No Android: canal, prioridade, botões (`on_action`), toque (`on_click`), progresso,
/// fixa, imagem grande e até um form inteiro desenhado como imagem (`form`).
///
/// Os métodos: `show()` mostra e devolve o id (o `notification_id`; com ele em 0, um novo a
/// cada vez), `cancel(id)` tira uma da lista e `cancel_all()` tira todas as do app. O
/// `on_click` e o `on_action` recebem o [`NotificationEvent`]: o id, a `tag`, o botão e os
/// campos (`inputs`) preenchidos. No Windows, um botão com `background` não abre o app: o toque
/// chega ao app aberto, ou abre o app sem janela pelo ativador do toast (o `on_notification` do
/// `ApplicationEvents` decide se a janela abre). O resto degrada: no navegador, um aviso dentro
/// do app, sem campos.
pub struct Notification {
    /// O título da notificação.
    pub title: String,
    /// O texto da notificação, embaixo do título.
    pub text: String,
    /// Imagem (PNG) ao lado do texto, opcional: arquivo ou asset do projeto.
    pub image: String,
    /// Um form inteiro desenhado como a imagem grande da notificação (o nome dele; criado
    /// se preciso), no tamanho `form_width` x `form_height`.
    pub form: String,
    /// A largura com que o `form` é desenhado na imagem, em pontos.
    pub form_width: f32,
    /// A altura com que o `form` é desenhado na imagem, em pontos.
    pub form_height: f32,
    /// O nome do app na notificação (vazio: o título do form principal).
    pub app_name: String,
    /// O identificador do app no sistema (`empresa.app`; vazio: derivado do nome).
    pub app_id: String,
    /// Mostrar de novo com o mesmo número atualiza a notificação em vez de criar outra.
    pub notification_id: u32,
    /// Canal do Android (o usuário configura som e destaque por canal).
    pub channel: String,
    /// O nome do canal que o usuário vê nas configurações do Android.
    pub channel_name: String,
    /// `low` (silenciosa, só na lista), `default` ou `high` (aparece por cima do app, com som).
    pub priority: NotificationPriority,
    /// Botões, em JSON (o registro [`NOTIFICATION_ACTION`]):
    /// `[{"id": "responder", "text": "Responder"}]`; o toque chega em `on_action` com o `id`.
    pub actions: String,
    /// Fixa (o usuário não descarta), como um download em andamento.
    pub ongoing: bool,
    /// Barra de progresso de 0 a 1; negativo: sem barra.
    pub progress: f32,
    /// Android: abre o app por cima de tudo, até da tela de bloqueio (ligações, alarmes).
    pub full_screen: bool,
    /// Um texto do app que volta no `on_click` e no `on_action` (qual pedido, qual conversa).
    pub tag: String,
    /// Os campos de texto, em JSON (o registro [`NOTIFICATION_INPUT`]):
    /// `[{"id": "resposta", "hint": "Escreva a resposta"}]`. No Windows, o `<input>` do toast;
    /// o valor volta no `inputs` do evento. Nas outras plataformas, sem campos.
    pub inputs: String,
}

impl Default for Notification {
    fn default() -> Self {
        Self {
            title: String::new(),
            text: String::new(),
            image: String::new(),
            form: String::new(),
            form_width: 360.0,
            form_height: 180.0,
            app_name: String::new(),
            app_id: String::new(),
            notification_id: 1,
            channel: "geral".into(),
            channel_name: "Geral".into(),
            priority: NotificationPriority::Default,
            actions: String::new(),
            ongoing: false,
            progress: -1.0,
            full_screen: false,
            tag: String::new(),
            inputs: String::new(),
        }
    }
}

/// Um botão da `Notification`: o identificador (o que chega no `on_action`), o texto (vazio:
/// o identificador), o campo ao lado dele (`input`, o id de um dos `inputs`) e se não abre o
/// app (`background`, no Windows).
pub const NOTIFICATION_ACTION: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationAction",
    fields: &[("id", aylis_core::PropKind::String), ("text", aylis_core::PropKind::String), ("input", aylis_core::PropKind::String), ("background", aylis_core::PropKind::Bool)],
};

/// Um botão no JSON do `actions` (o [`NOTIFICATION_ACTION`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct NotificationActionRecord {
    id: String,
    text: String,
    input: String,
    background: bool,
}

/// Um campo de texto da `Notification`: o id (o que volta no `inputs` do evento) e a dica.
pub const NOTIFICATION_INPUT: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "NotificationInput",
    fields: &[("id", aylis_core::PropKind::String), ("hint", aylis_core::PropKind::String)],
};

/// Um campo no JSON do `inputs` (o [`NOTIFICATION_INPUT`]).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct NotificationInputRecord {
    id: String,
    hint: String,
}

/// O próximo id das notificações com `notification_id` 0 (um novo a cada `show`).
static NEXT_NOTIFICATION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4000_0000);

impl Notification {
    /// O nome do app nas notificações: o `app_name`, ou o título do form principal.
    fn app_name(ui: &Ui, explicit: &str) -> String {
        if !explicit.is_empty() {
            return explicit.to_string();
        }
        let main_caption = ui.main_form().and_then(|f| match ui.get_prop(f, "caption") {
            Ok(aylis_core::PropValue::String(c)) => Some(c),
            _ => None,
        });
        main_caption.unwrap_or_else(|| "aylis".into())
    }

    /// O identificador do app desta notificação no sistema (o `app_id`; vazio, o AppUserModelID
    /// do projeto ou o derivado do nome): o que o ativador do toast registra.
    pub fn effective_app_id(ui: &Ui, id: ComponentId) -> Option<String> {
        let n = ui.get::<Notification>(id)?;
        Some(aylis_core::platform::notification_app_id(&n.app_id, &Self::app_name(ui, &n.app_name)))
    }

    /// Mostra a notificação e devolve o id dela (o `notification_id`; com ele em 0, um novo a
    /// cada vez): o mesmo que volta no `on_click`/`on_action` e que o `cancel` tira.
    pub fn show(ui: &mut Ui, id: ComponentId) -> Result<u32, String> {
        let Some(n) = ui.get::<Notification>(id) else { return Err("não é uma Notification".into()) };
        let prepared = n.prepare(ui, id);
        Self::send(ui, prepared)
    }

    /// A mensagem para a plataforma, com o form e a imagem que o `send` ainda lê.
    fn prepare(&self, ui: &Ui, id: ComponentId) -> (aylis_core::platform::SystemNotification, String, (f32, f32), String) {
        let n = self;
        let app_name = Self::app_name(ui, &n.app_name);
        let app_id = aylis_core::platform::notification_app_id(&n.app_id, &app_name);
        let records = crate::records::parse_list::<NotificationActionRecord>(&n.actions);
        let records: Vec<NotificationActionRecord> = records.into_iter().filter(|a| !a.id.trim().is_empty()).collect();
        let actions = records
            .iter()
            .map(|a| {
                let text = if a.text.trim().is_empty() { a.id.trim().to_string() } else { a.text.trim().to_string() };
                (a.id.trim().to_string(), text)
            })
            .collect();
        let action_inputs = records.iter().filter(|a| !a.input.trim().is_empty()).map(|a| (a.id.trim().to_string(), a.input.trim().to_string())).collect();
        let background_actions = records.iter().filter(|a| a.background).map(|a| a.id.trim().to_string()).collect();
        let inputs = crate::records::parse_list::<NotificationInputRecord>(&n.inputs)
            .into_iter()
            .filter(|i| !i.id.trim().is_empty())
            .map(|i| aylis_core::platform::NotificationInput { id: i.id.trim().to_string(), hint: i.hint })
            .collect();
        let shown_id = if n.notification_id == 0 { NEXT_NOTIFICATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) } else { n.notification_id };
        let tag = n.tag.clone();
        let message = aylis_core::platform::SystemNotification {
            app_id,
            app_name,
            title: n.title.clone(),
            body: n.text.clone(),
            image: n.image.clone(),
            id: shown_id,
            channel: n.channel.clone(),
            channel_name: n.channel_name.clone(),
            priority: n.priority,
            actions,
            ongoing: n.ongoing,
            progress: (n.progress >= 0.0).then(|| n.progress.min(1.0)),
            full_screen: n.full_screen,
            component: Some(id),
            component_path: ui.path_of(id),
            tag,
            inputs,
            action_inputs,
            background_actions,
            ..Default::default()
        };
        (message, n.form.clone(), (n.form_width, n.form_height), n.image.clone())
    }

    /// Mostra a mensagem preparada e devolve o id dela.
    fn send(ui: &mut Ui, prepared: (aylis_core::platform::SystemNotification, String, (f32, f32), String)) -> Result<u32, String> {
        let (mut message, form, form_size, image) = prepared;
        let shown_id = message.id;
        // A imagem: um form desenhado, ou o arquivo/asset (no celular, os assets vêm de
        // dentro do app, sem arquivo).
        if !form.is_empty() {
            let f = ui.create_form(&form).map_err(|e| e.to_string())?;
            message.image_png = ui.render_png(f, form_size.0, form_size.1, 2.0).unwrap_or_default();
            message.big_image = true;
        } else if !image.is_empty() && !std::path::Path::new(&image).is_file() {
            message.image_png = ui.services().resources.as_ref().and_then(|r| r.read(&image)).unwrap_or_default();
        }
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.notify(&message)?,
            None => {
                let text = if message.body.is_empty() { message.title.clone() } else { format!("{}: {}", message.title, message.body) };
                toast(ui, &text);
            }
        }
        Ok(shown_id)
    }
}

impl Notification {
    /// Tira a notificação do componente (o `notification_id`) da lista do sistema.
    pub fn cancel(ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        let n = ui.get::<Notification>(id).ok_or("não é uma Notification")?.notification_id;
        Self::cancel_id(ui, n)
    }

    /// Tira a notificação `shown` (o id que o `show` devolveu) da lista do sistema.
    pub fn cancel_id(ui: &mut Ui, shown: u32) -> Result<(), String> {
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.cancel(shown),
            None => Ok(()),
        }
    }

    /// Tira todas as notificações do app da lista do sistema.
    pub fn cancel_all(ui: &mut Ui) -> Result<(), String> {
        match ui.services_mut().notifications.as_mut() {
            Some(service) => service.cancel_all(),
            None => Ok(()),
        }
    }
}

impl Component for Notification {
    fn class_name(&self) -> &'static str {
        "Notification"
    }

    properties! {
        title: String => "Behavior",
        text: String => "Behavior",
        image: String => "Appearance",
        form: String as FormName => "Appearance",
        form_width: f32 => "Appearance",
        form_height: f32 => "Appearance",
        app_name: String => "Behavior",
        app_id: String => "Behavior",
        notification_id: u32 => "Behavior",
        channel: String => "Behavior",
        channel_name: String => "Behavior",
        priority: NotificationPriority => "Behavior",
        actions: String as RecordList(&NOTIFICATION_ACTION) => "Behavior",
        ongoing: bool => "Behavior",
        progress: f32 => "Behavior",
        full_screen: bool => "Behavior",
        tag: String => "Behavior",
        inputs: String as RecordList(&NOTIFICATION_INPUT) => "Behavior";
        events: on_click: NotificationEvent, on_action: NotificationEvent
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("show", &[], Some(PropKind::Int)),
            MethodInfo::new("cancel", &[PropKind::Int], None).params(&["id"]),
            MethodInfo::new("cancel_all", &[], None),
        ];
        METHODS
    }

    /// `show()` devolve o id; `cancel(id)` (0: o `notification_id` deste) e `cancel_all()`.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[aylis_core::PropValue]) -> Result<aylis_core::PropValue, String> {
        use aylis_core::PropValue;
        match method {
            // O componente está fora do `Ui` durante o método: a mensagem sai dele mesmo.
            "show" => {
                let prepared = self.prepare(ctx.ui, ctx.id);
                Ok(PropValue::Int(i64::from(Notification::send(ctx.ui, prepared)?)))
            }
            "cancel" => {
                let shown = args.first().and_then(|v| v.to_i64().ok()).unwrap_or(0);
                let shown = if shown <= 0 { self.notification_id } else { u32::try_from(shown).map_err(|_| "cancel: id fora do intervalo")? };
                Notification::cancel_id(ctx.ui, shown)?;
                Ok(PropValue::Null)
            }
            "cancel_all" => {
                Notification::cancel_all(ctx.ui)?;
                Ok(PropValue::Null)
            }
            _ => Err(format!("Notification não tem o método '{method}'")),
        }
    }
}
