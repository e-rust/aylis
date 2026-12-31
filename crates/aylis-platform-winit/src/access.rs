//! Acessibilidade (AccessKit): leitores de tela (Narrador, NVDA, VoiceOver, Orca) veem os
//! controles do aylis como controles nativos — papel, nome, valor, estado e posição — e
//! podem focar, clicar e mudar valores.
//!
//! A árvore vem dos componentes: o papel pela classe (e pelas classes de base, então um
//! `CellEditor` da grade é um campo de texto), o nome pelas propriedades de texto. Só é montada quando
//! uma tecnologia assistiva pede (sem leitor de tela, nada é gasto).

use accesskit::{Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Live, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use aylis_core::{ComponentId, Poster, PropValue, Ui};
#[cfg(not(web))]
use winit::event_loop::ActiveEventLoop;
#[cfg(not(web))]
use winit::window::Window;

/// Pede a primeira árvore: avisa a interface (que manda a árvore inteira em seguida).
#[cfg_attr(web, allow(dead_code))]
struct Activation(Poster);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.post(|ui| ui.request_repaint());
        None
    }
}

/// Ações do leitor de tela, entregues na thread da interface.
#[cfg_attr(web, allow(dead_code))]
struct Actions(Poster);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.post(move |ui| perform(ui, request));
    }
}

#[cfg_attr(web, allow(dead_code))]
struct Deactivation;

impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {}
}

/// O adaptador de uma janela. No desktop e no iOS é o do `accesskit_winit` (a janela
/// precisa ser criada invisível e mostrada depois). No Android, a árvore vira nós virtuais
/// da vista raiz da janela (`DecorView`) pelo `accesskit_android`: um por processo, porque
/// a janela do winit é recriada a cada volta do segundo plano e a vista raiz é a mesma.
#[cfg(not(web))]
pub(crate) struct Adapter {
    #[cfg(not(target_os = "android"))]
    inner: accesskit_winit::Adapter,
    /// Quando a última árvore saiu (com o leitor ativo) e se um quadro espera o prazo.
    sent_at: Option<std::time::Instant>,
    pending: bool,
}

/// O intervalo mínimo entre duas árvores com o leitor de tela ativo. A árvore é a janela
/// inteira, e uma animação a 60 quadros por segundo a refazia a cada quadro (o custo segue o
/// número de controles: medido em 26/11, veja o pendente); o leitor fala bem mais devagar
/// que isso.
#[cfg(not(web))]
pub(crate) const ACCESS_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

#[cfg(not(web))]
impl Adapter {
    pub(crate) fn new(event_loop: &ActiveEventLoop, window: &Window, poster: Poster) -> Self {
        #[cfg(not(target_os = "android"))]
        {
            Self {
                inner: accesskit_winit::Adapter::with_direct_handlers(event_loop, window, Activation(poster.clone()), Actions(poster), Deactivation),
                sent_at: None,
                pending: false,
            }
        }
        #[cfg(target_os = "android")]
        {
            let _ = (window, &Deactivation);
            android::init(event_loop, poster);
            Self { sent_at: None, pending: false }
        }
    }

    /// Manda a árvore se o leitor estiver ativo; devolve se mandou.
    fn update_if_active(&mut self, update: impl FnOnce() -> TreeUpdate) -> bool {
        let mut ran = false;
        let update = || {
            ran = true;
            update()
        };
        #[cfg(not(target_os = "android"))]
        self.inner.update_if_active(update);
        #[cfg(target_os = "android")]
        android::update_if_active(update);
        ran
    }

    /// Um quadro novo: a árvore sai já ou, se a última saiu há menos de [`ACCESS_EVERY`], no
    /// prazo ([`Adapter::due`]). Sem leitor ativo, nada é montado nem fica esperando.
    pub(crate) fn frame(&mut self, update: impl FnOnce() -> TreeUpdate) {
        let now = std::time::Instant::now();
        if self.sent_at.is_some_and(|at| now.duration_since(at) < ACCESS_EVERY) {
            self.pending = true;
            return;
        }
        self.pending = false;
        self.sent_at = self.update_if_active(update).then_some(now);
    }

    /// Quando a árvore que espera tem de sair (`None`: nada esperando).
    pub(crate) fn due(&self) -> Option<std::time::Instant> {
        self.sent_at.filter(|_| self.pending).map(|at| at + ACCESS_EVERY)
    }

    pub(crate) fn process_event(&mut self, window: &Window, event: &winit::event::WindowEvent) {
        #[cfg(not(target_os = "android"))]
        self.inner.process_event(window, event);
        #[cfg(target_os = "android")]
        let _ = (window, event);
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::cell::RefCell;

    use accesskit::TreeUpdate;
    use accesskit_android::InjectingAdapter;
    use accesskit_android::jni::{JavaVM, objects::JObject};
    use aylis_core::Poster;
    use winit::event_loop::ActiveEventLoop;
    use winit::platform::android::ActiveEventLoopExtAndroid;

    thread_local! {
        static ADAPTER: RefCell<Option<InjectingAdapter>> = const { RefCell::new(None) };
    }

    pub(super) fn init(event_loop: &ActiveEventLoop, poster: Poster) {
        if ADAPTER.with(|a| a.borrow().is_some()) {
            return;
        }
        let app = event_loop.android_app();
        // SAFETY: a VM e a Activity do android-activity, válidas enquanto o app existir.
        let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let decor = env
            .call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])
            .and_then(|w| w.l())
            .and_then(|w| env.call_method(&w, "getDecorView", "()Landroid/view/View;", &[]))
            .and_then(|d| d.l());
        let Ok(decor) = decor else {
            let _ = env.exception_clear();
            return;
        };
        let adapter = InjectingAdapter::new(&mut env, &decor, super::Activation(poster.clone()), super::Actions(poster));
        ADAPTER.with(|a| *a.borrow_mut() = Some(adapter));
    }

    pub(super) fn update_if_active(update: impl FnOnce() -> TreeUpdate) {
        ADAPTER.with(|a| {
            if let Some(a) = a.borrow_mut().as_mut() {
                a.update_if_active(update);
            }
        });
    }
}

fn node_id(id: ComponentId) -> NodeId {
    NodeId(id.to_u64())
}

/// Os nós dos itens desenhados pelos controles (abas, linhas, itens de menu, células) têm
/// este bit; o resto é o índice do componente e o do item. O mapa leva de volta ao
/// componente (refeito a cada árvore).
const ITEM_BIT: u64 = 1 << 63;

thread_local! {
    static ITEMS: std::cell::RefCell<std::collections::HashMap<u64, (ComponentId, usize)>> = Default::default();
}

fn item_node_id(owner: ComponentId, index: usize) -> NodeId {
    NodeId(ITEM_BIT | (owner.to_u64() & 0xFFFF_FFFF) << 24 | index as u64 & 0xFF_FFFF)
}

#[cfg_attr(web, allow(dead_code))]
fn perform(ui: &mut Ui, request: ActionRequest) {
    // Um item de um controle: clicar (ou selecionar) pelo próprio controle.
    if request.target_node.0 & ITEM_BIT != 0 {
        // `try_with`: um pedido do leitor de tela pode chegar com o app já fechando.
        let Some((owner, index)) = ITEMS.try_with(|m| m.borrow().get(&request.target_node.0).copied()).ok().flatten() else { return };
        use aylis_core::automation::ItemAction;
        let action = match request.action {
            Action::Click | Action::Focus => Some(ItemAction::Click),
            Action::Expand => Some(ItemAction::Expand),
            Action::Collapse => Some(ItemAction::Collapse),
            _ => None,
        };
        if let Some(action) = action.filter(|_| ui.contains(owner)) {
            ui.access_action(owner, index, action);
            ui.repaint_window(owner);
        }
        return;
    }
    let id = ComponentId::from_u64(request.target_node.0);
    if !ui.contains(id) {
        return;
    }
    match request.action {
        Action::Focus => {
            ui.set_focus(id);
        }
        Action::Click => {
            ui.set_focus(id);
            ui.click(id);
        }
        Action::SetValue => match request.data {
            Some(ActionData::Value(text)) => {
                let _ = ui.set_prop(id, "text", PropValue::String(text.to_string()));
            }
            Some(ActionData::NumericValue(v)) => {
                let _ = ui.set_prop(id, "value", PropValue::Float(v));
            }
            _ => {}
        },
        _ => {}
    }
    // Só a janela do controle (antes, todas as abertas).
    if ui.contains(id) {
        ui.repaint_window(id);
    }
}

/// Papel pela classe (a primeira da cadeia que for conhecida).
fn role(ui: &Ui, id: ComponentId) -> Role {
    // Campo de senha (de qualquer classe): o papel diz ao sistema que o valor é segredo.
    if aylis_core::secret::is_secret(ui, id) {
        return Role::PasswordInput;
    }
    let mut chain = Vec::new();
    if let Some(c) = ui.component(id) {
        c.class_chain(&mut chain);
    }
    // O painel `interactive` é o "botão feito de painel": clica pelo teclado e pelo leitor.
    if chain.first() == Some(&"Panel") && matches!(ui.get_prop(id, "interactive"), Ok(PropValue::Bool(true))) {
        return Role::Button;
    }
    for class in chain {
        let role = match class {
            "Form" => Role::Window,
            "Button" | "SplitButton" | "Chip" => Role::Button,
            "Edit" | "NumberBox" | "DateEdit" | "TimeEdit" => Role::TextInput,
            "Memo" => Role::MultilineTextInput,
            "Label" => Role::Label,
            "CheckBox" => Role::CheckBox,
            "Switch" => Role::Switch,
            "RadioButton" => Role::RadioButton,
            "RadioGroup" => Role::RadioGroup,
            "ComboBox" => Role::ComboBox,
            "ListBox" => Role::ListBox,
            "ListView" => Role::List,
            "MenuOverlay" | "TrayMenuList" => Role::Menu,
            "TreeView" => Role::Tree,
            "TrackBar" | "Knob" | "Rating" | "RangeSlider" => Role::Slider,
            "ProgressBar" | "ProgressCircle" => Role::ProgressIndicator,
            "SegmentedControl" => Role::RadioGroup,
            "ButtonGroup" | "ChipGroup" => Role::Group,
            "Icon" => Role::Image,
            // O grupo de opções: no modo rádio, uma escolha; nos outros, as caixas.
            "OptionGroup" if matches!(ui.get_prop(id, "kind"), Ok(PropValue::Enum(k)) if k != "radio") => Role::Group,
            "OptionGroup" => Role::RadioGroup,
            // A linha que desliza: as ações escondidas são os botões dela.
            "SlideItem" => Role::ListItem,
            "SevenSegment" => Role::Label,
            // Os industriais: os mostradores dizem o valor; os comandos são botões.
            "Manometer" | "Thermometer" | "TankLevel" | "FlowMeter" | "Silo" => Role::Meter,
            "EmergencyStop" | "Valve" | "Motor" | "Pump" | "Fan" | "PushButtons" | "SelectorSwitch" | "Uploader" => Role::Button,
            // Os de texto e de entrada: o UpDown diz o valor e os limites; os campos de código,
            // de atalho e de edição no lugar são campos de texto; a conversa é um registro que
            // cresce; o Markdown é um documento.
            "UpDown" => Role::SpinButton,
            "OtpInput" | "HotkeyEdit" | "PopupEdit" => Role::TextInput,
            "RichEditor" => Role::MultilineTextInput,
            "ChatView" => Role::Log,
            "Markdown" => Role::Document,
            "TabControl" => Role::TabList,
            "TabItem" => Role::TabPanel,
            "Image" => Role::Image,
            "DataGrid" => Role::Grid,
            "ToolBar" => Role::Toolbar,
            "StatusBar" => Role::Status,
            "GroupBox" | "Expander" | "Panel" | "Calendar" | "Chart" => Role::Group,
            "ScrollBox" => Role::ScrollView,
            "MainMenu" => Role::MenuBar,
            "DateTimeEdit" => Role::TextInput,
            "VirtualList" => Role::List,
            "WheelPicker" | "CommandPalette" => Role::ListBox,
            "ListHeader" => Role::Row,
            "Pagination" => Role::Navigation,
            "FileInput" => Role::Button,
            // Os que se escolhem pelas partes desenhadas (os itens de `access_items`).
            "TimePicker" | "EventCalendar" | "EmojiPicker" | "FileDropZone" => Role::Group,
            // Os avisos e os visuais (auditoria visuais O11): os avisos são regiões ao vivo (o
            // leitor anuncia o que aparece; veja `build`), os indicadores dizem o valor.
            "Snackbar" | "ToastStack" => Role::Status,
            "Banner" => Role::Alert,
            "Badge" => Role::Label,
            "Avatar" | "AvatarGroup" | "Svg" => Role::Image,
            "ActivityIndicator" | "LoadingIndicator" | "SkeletonLoader" => Role::ProgressIndicator,
            "Breadcrumb" | "Stepper" => Role::Navigation,
            "Timeline" => Role::List,
            "SpeedDial" => Role::Button,
            "PageControl" | "AngleDial" => Role::Slider,
            "TitleBar" => Role::TitleBar,
            "Gauge" | "FpsMeter" | "ActivityRings" => Role::Meter,
            "EmptyState" | "DirectionPad" | "Joystick" | "ShadowEditor" | "EasingEditor" | "TimingEditor" => Role::Group,
            // A mídia (auditoria midia F3): as barras de tempo dizem a posição e a duração, o
            // medidor o nível; o player e a câmera são vídeo; os desenhos, imagens.
            "SeekBar" | "Waveform" => Role::Slider,
            "LevelMeter" => Role::Meter,
            "RecordButton" | "MediaCard" => Role::Button,
            "ScreenLayout" | "CropBox" => Role::Group,
            "VideoPlayer" | "CameraView" => Role::Video,
            "FrameView" | "Lottie" | "AudioSpectrum" | "VideoScope" => Role::Image,
            _ => continue,
        };
        return role;
    }
    Role::GenericContainer
}

/// O texto como pode sair da tela: o de um campo de senha vira `•` (veja `aylis_core::secret`).
fn text_prop(ui: &Ui, id: ComponentId, name: &str) -> Option<String> {
    match aylis_core::secret::get_outside(ui, id, name) {
        Ok(PropValue::String(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// A árvore inteira da janela do form `form` (`scale`: pixels físicos por unidade).
pub(crate) fn tree(ui: &Ui, form: ComponentId, scale: f64) -> TreeUpdate {
    let mut nodes = Vec::new();
    let _ = ITEMS.try_with(|m| m.borrow_mut().clear());
    build(ui, form, scale, &mut nodes);
    let root = ui.root_of(form);
    // O foco só aponta para um nó da árvore (um controle escondido não está nela): o
    // AccessKit derruba o app com um foco fora da lista.
    let focus = ui.focused(root).filter(|&f| ui.contains(f)).map(node_id).filter(|f| nodes.iter().any(|(n, _)| n == f)).unwrap_or(node_id(form));
    let mut info = TreeInfo::new(node_id(form));
    info.toolkit_name = Some("aylis".into());
    TreeUpdate { nodes, tree: Some(info), tree_id: TreeId::ROOT, focus }
}

fn build(ui: &Ui, id: ComponentId, scale: f64, out: &mut Vec<(NodeId, Node)>) {
    let role = role(ui, id);
    let mut node = Node::new(role);
    if let Some(r) = ui.absolute_rect(id) {
        let (x, y) = (r.x as f64 * scale, r.y as f64 * scale);
        node.set_bounds(Rect { x0: x, y0: y, x1: x + r.width as f64 * scale, y1: y + r.height as f64 * scale });
    }
    // Nome: o texto que a pessoa vê (ou a dica do campo).
    // O de um campo de senha não: só os `•` no valor.
    let secret = role == Role::PasswordInput;
    let label = ["caption", "text", "title", "placeholder", "display_name"].iter().filter(|p| !secret || **p != "text").find_map(|p| text_prop(ui, id, p));
    match role {
        Role::TextInput | Role::MultilineTextInput | Role::PasswordInput => {
            // Vazio também: sem valor, a UI Automation não dá o `ValuePattern`, e o leitor de
            // tela não consegue escrever no campo.
            node.set_value(text_prop(ui, id, "text").or_else(|| text_prop(ui, id, "date")).or_else(|| text_prop(ui, id, "time")).or_else(|| text_prop(ui, id, "hotkey")).unwrap_or_default());
            if let Some(p) = text_prop(ui, id, "placeholder") {
                node.set_label(p);
            }
            node.add_action(Action::SetValue);
        }
        Role::Slider | Role::ProgressIndicator | Role::Meter | Role::SpinButton => {
            // Os números podem ser inteiros (o `max` do Rating).
            let number = |name: &str| match ui.get_prop(id, name) {
                Ok(PropValue::Float(v)) => Some(v),
                Ok(PropValue::Int(v)) => Some(v as f64),
                _ => None,
            };
            // As barras de tempo (SeekBar, Waveform): a posição no lugar do valor, e a escala vai
            // até a duração.
            // A barra que anda sem fim (`indeterminate`) não tem valor a dizer.
            let endless = matches!(ui.get_prop(id, "indeterminate"), Ok(PropValue::Bool(true)));
            if let Some(v) = number("value").or_else(|| number("position")).filter(|_| !endless) {
                node.set_numeric_value(v);
                // O instrumento diz a unidade junto ("36.5 °C"); o ajuste de `f32` não passa da
                // quarta casa.
                if let Some(unit) = text_prop(ui, id, "unit").or_else(|| text_prop(ui, id, "suffix")).filter(|_| v.is_finite()) {
                    node.set_value(format!("{} {}", (v * 1e4).round() / 1e4, unit.trim()));
                }
            }
            if let (None, Some(duration)) = (number("max"), number("duration")) {
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(duration);
            }
            // O intervalo (RangeSlider): as duas pontas no valor, em texto.
            if let (Some(low), Some(high)) = (number("low"), number("high")) {
                node.set_value(format!("{low} – {high}"));
            }
            // Sem `min` (o Rating), a escala começa no 0.
            if let Some(max) = number("max") {
                node.set_min_numeric_value(number("min").unwrap_or(0.0));
                node.set_max_numeric_value(max);
            }
            if let Some(l) = label {
                node.set_label(l);
            }
        }
        // Texto estático: o AccessKit lê o conteúdo do valor.
        Role::Label => {
            if let Some(l) = label {
                node.set_value(l);
            }
        }
        _ => {
            if let Some(l) = label {
                node.set_label(l);
            }
        }
    }
    // Os avisos (Snackbar, ToastStack, Banner) são regiões ao vivo: o leitor anuncia quando
    // aparecem, sem tirar o foco do que a pessoa fazia.
    match role {
        Role::Status => node.set_live(Live::Polite),
        Role::Alert => node.set_live(Live::Assertive),
        _ => {}
    }
    // O nome dado para o leitor de tela vence o texto à vista (C29 do Tabernáculo).
    if let Some(name) = ui.control(id).map(|cb| cb.accessible_name()).filter(|n| !n.is_empty()) {
        node.set_label(name.to_string());
    }
    // Marcado/desmarcado só onde isso é o controle (um botão comum também tem `checked`,
    // para grupos de botões, mas só vira "alternar" quando está marcado). O botão de alternar
    // (`checkable`) diz a marca pelo `checked_state`, também desmarcado.
    let toggle = if role == Role::Button { ui.component(id).and_then(|c| c.checked_state()) } else { None };
    if let Some(checked) = toggle {
        node.set_toggled(if checked { Toggled::True } else { Toggled::False });
    } else if let Ok(PropValue::Bool(checked)) = ui.get_prop(id, "checked") {
        if role != Role::Button || checked {
            // O terceiro estado do CheckBox: nem marcado, nem desmarcado.
            let mixed = !checked && matches!(ui.get_prop(id, "grayed"), Ok(PropValue::Bool(true)));
            node.set_toggled(if mixed { Toggled::Mixed } else if checked { Toggled::True } else { Toggled::False });
        }
    }
    if matches!(role, Role::Button | Role::CheckBox | Role::Switch | Role::RadioButton | Role::ComboBox | Role::ListItem) {
        node.add_action(Action::Click);
    }
    let control = ui.control(id);
    if control.is_some_and(|c| c.can_focus()) {
        node.add_action(Action::Focus);
    }
    if control.is_some_and(|c| !c.enabled()) {
        node.set_disabled();
    }
    // O nome do componente (`btnSalvar`) é o AutomationId: a automação acha o controle por
    // ele, sem depender do texto (que muda com o idioma).
    if let Some(name) = ui.name(id).filter(|n| !n.is_empty()) {
        node.set_author_id(name.to_string());
    }
    let children: Vec<ComponentId> =
        ui.children(id).iter().copied().filter(|&c| ui.control(c).is_some_and(|cb| cb.visible())).collect();
    let mut child_ids: Vec<NodeId> = children.iter().map(|&c| node_id(c)).collect();
    // Os itens que o controle desenha (abas, linhas, itens de menu, células): filhos dele
    // (as células, filhas da linha).
    // A tabela virtualizada entrega só as linhas visíveis: o total vai no nó dela (o leitor
    // de tela diz "linha 5 de 10 milhões", e as linhas levam o índice no total).
    if let Some((rows, columns)) = ui.access_table_size(id) {
        node.set_row_count(rows);
        node.set_column_count(columns);
    }
    let items = ui.access_items(id);
    if !items.is_empty() {
        let origin = ui.absolute_rect(id).map_or((0.0, 0.0), |r| (r.x as f64, r.y as f64));
        let mut item_children: Vec<Vec<NodeId>> = vec![Vec::new(); items.len()];
        for (i, it) in items.iter().enumerate() {
            match it.parent {
                Some(p) if p < items.len() => item_children[p].push(item_node_id(id, i)),
                _ => child_ids.push(item_node_id(id, i)),
            }
        }
        for (i, it) in items.iter().enumerate() {
            let nid = item_node_id(id, i);
            ITEMS.with(|m| m.borrow_mut().insert(nid.0, (id, i)));
            out.push((nid, item_node(it, origin, scale, std::mem::take(&mut item_children[i]))));
        }
    }
    node.set_children(child_ids);
    out.push((node_id(id), node));
    for c in children {
        build(ui, c, scale, out);
    }
}

/// O nó de um item desenhado (`origin`: o canto do controle no form).
fn item_node(it: &aylis_core::automation::AccessItem, origin: (f64, f64), scale: f64, children: Vec<NodeId>) -> Node {
    use aylis_core::automation::ItemRole;
    let role = match it.role {
        ItemRole::Tab => Role::Tab,
        ItemRole::ListItem => Role::ListBoxOption,
        ItemRole::MenuItem => Role::MenuItem,
        ItemRole::MenuItemCheck => Role::MenuItemCheckBox,
        ItemRole::Row => Role::Row,
        ItemRole::Cell => Role::Cell,
        ItemRole::ColumnHeader => Role::ColumnHeader,
        ItemRole::TreeItem => Role::TreeItem,
        ItemRole::Radio => Role::RadioButton,
        ItemRole::CheckBox => Role::CheckBox,
        ItemRole::Button => Role::Button,
    };
    let mut node = Node::new(role);
    node.set_label(it.name.clone());
    if let Some(r) = it.rect {
        let (x, y) = ((origin.0 + r.x as f64) * scale, (origin.1 + r.y as f64) * scale);
        node.set_bounds(Rect { x0: x, y0: y, x1: x + r.width as f64 * scale, y1: y + r.height as f64 * scale });
    }
    if matches!(it.role, ItemRole::Tab | ItemRole::ListItem | ItemRole::Row | ItemRole::Cell | ItemRole::TreeItem) {
        node.set_selected(it.selected);
    }
    if let Some(level) = it.level {
        node.set_level(level + 1);
    }
    // Nó com filhos: abrir e fechar (o ExpandCollapse do UI Automation).
    if let Some(open) = it.expanded {
        node.set_expanded(open);
        node.add_action(if open { Action::Collapse } else { Action::Expand });
    }
    if let Some(c) = it.checked {
        node.set_toggled(if c { Toggled::True } else { Toggled::False });
    }
    if it.has_popup {
        node.set_has_popup(accesskit::HasPopup::Menu);
    }
    if let (Some(row), Some(col)) = (it.row, it.column) {
        node.set_row_index(row);
        node.set_column_index(col);
    } else if let (Some(row), ItemRole::ListItem) = (it.row, it.role) {
        // A linha de uma lista que só entrega as visíveis: a posição na lista inteira.
        node.set_position_in_set(row);
    }
    if it.disabled {
        node.set_disabled();
    } else {
        node.add_action(Action::Click);
    }
    node.set_children(children);
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_controls::{Button, Form, TabControl};

    /// O instrumento diz o valor com a unidade, as caixas do grupo saem uma a uma, o terceiro
    /// estado não é marcado nem desmarcado e a barra sem fim não diz valor.
    #[test]
    fn gauges_and_choices_reach_the_tree() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Painel", 600.0, 400.0));
        let add = |ui: &mut Ui, class: &str, props: &[(&str, PropValue)]| {
            let id = ui.create(class, Some(form)).unwrap();
            for (name, value) in props {
                ui.set_prop(id, name, value.clone()).unwrap_or_else(|e| panic!("{class}.{name}: {e:?}"));
            }
            id
        };
        let level = add(&mut ui, "TankLevel", &[("value", 36.6.into())]);
        let check = add(&mut ui, "CheckBox", &[("grayed", true.into())]);
        let bar = add(&mut ui, "ProgressBar", &[("value", 40.0.into()), ("indeterminate", true.into())]);
        let group = add(&mut ui, "OptionGroup", &[("kind", "checkbox".into())]);
        let slide = add(&mut ui, "SlideItem", &[("left_text", "Arquivar".into())]);
        ui.layout();
        let update = tree(&ui, form, 1.0);
        let node = |id: NodeId| update.nodes.iter().find(|(n, _)| *n == id).map(|(_, node)| node).unwrap();
        assert_eq!((node(node_id(level)).role(), node(node_id(level)).value()), (Role::Meter, Some("36.6 %")));
        assert_eq!(node(node_id(check)).toggled(), Some(Toggled::Mixed));
        assert_eq!(node(node_id(bar)).numeric_value(), None);
        assert_eq!((node(node_id(group)).role(), node(node_id(slide)).role()), (Role::Group, Role::ListItem));
        let options = node(node_id(group)).children().iter().copied().filter(|c| c.0 & ITEM_BIT != 0).collect::<Vec<_>>();
        assert_eq!(options.len(), 3);
        assert!(options.iter().all(|&o| node(o).role() == Role::CheckBox));
    }

    /// A árvore leva o nome do componente como AutomationId e os itens desenhados como nós;
    /// um clique da automação num item chega ao controle.
    #[test]
    fn automation_ids_and_drawn_items_reach_the_tree() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Pedidos", 600.0, 400.0));
        let button = ui.add(Button::new("Salvar"), form);
        ui.set_name(button, "btnSalvar").unwrap();
        let tabs = ui.add(TabControl::default(), form);
        TabControl::add_tab(&mut ui, tabs, "Dados");
        TabControl::add_tab(&mut ui, tabs, "Clientes");
        ui.layout();

        let update = tree(&ui, form, 1.0);
        let node = |id: NodeId| update.nodes.iter().find(|(n, _)| *n == id).map(|(_, node)| node).unwrap();
        assert_eq!(node(node_id(button)).author_id(), Some("btnSalvar"));
        let tab_nodes: Vec<NodeId> = node(node_id(tabs)).children().iter().copied().filter(|c| c.0 & ITEM_BIT != 0).collect();
        assert_eq!(tab_nodes.len(), 2);
        let second = node(tab_nodes[1]);
        assert_eq!((second.role(), second.label()), (Role::Tab, Some("Clientes")));
        assert_eq!(second.is_selected(), Some(false));

        perform(&mut ui, ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: tab_nodes[1], data: None });
        assert_eq!(ui.get::<TabControl>(tabs).unwrap().tab_index, 1);
    }

    /// O botão de alternar (`checkable`) diz a marca ao leitor de tela também desmarcado; o
    /// botão comum desmarcado não vira "alternar".
    #[test]
    fn the_unchecked_toggle_button_tells_its_state() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Pedidos", 600.0, 400.0));
        let toggle = ui.add(Button::new("Negrito"), form);
        ui.set_prop(toggle, "checkable", true).unwrap();
        let plain = ui.add(Button::new("Salvar"), form);
        ui.layout();
        let toggled = |ui: &Ui, id: ComponentId| {
            let update = tree(ui, form, 1.0);
            update.nodes.iter().find(|(n, _)| *n == node_id(id)).map(|(_, node)| node.toggled()).unwrap()
        };
        assert_eq!(toggled(&ui, toggle), Some(Toggled::False), "desmarcado");
        assert_eq!(toggled(&ui, plain), None, "o botão comum");
        ui.set_prop(toggle, "checked", true).unwrap();
        assert_eq!(toggled(&ui, toggle), Some(Toggled::True), "marcado");
    }

    /// O campo vazio tem valor (vazio): sem ele, a UI Automation não dá o `ValuePattern`, e o
    /// leitor de tela não escreve no campo.
    #[test]
    fn the_empty_field_has_a_value_to_write_into() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Cadastro", 600.0, 400.0));
        let edit = ui.add(aylis_controls::Edit::new(""), form);
        ui.layout();
        let update = tree(&ui, form, 1.0);
        let node = update.nodes.iter().find(|(n, _)| *n == node_id(edit)).map(|(_, n)| n).unwrap();
        assert_eq!(node.value(), Some(""));
        assert!(node.supports_action(Action::SetValue));
    }

    fn text_of(ui: &Ui, id: ComponentId) -> String {
        ui.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default()
    }

    /// Campo de senha, de toda classe que se declara senha (o `Edit`, o `OtpInput`): o papel de
    /// senha e só `•` no valor, nunca o texto (nem no nome, que o `OtpInput` tirava do `text`).
    #[test]
    fn the_password_never_reaches_the_tree() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Login", 600.0, 400.0));
        // Um de cada classe que se declara senha, com um segredo que ela aceite.
        let classes: Vec<&'static str> = ui.registry().iter().map(|c| c.name).collect();
        let mut secrets = Vec::new();
        for class in classes {
            let Ok(id) = ui.create(class, Some(form)) else { continue };
            if ui.prop_info(id, "password").is_none() || ui.prop_info(id, "text").is_none() {
                ui.free(id);
                continue;
            }
            ui.set_prop(id, "password", true).unwrap();
            let secret = ["Xk9segredo", "739146"].into_iter().find(|s| ui.set_prop(id, "text", *s).is_ok() && text_of(&ui, id) == *s).unwrap();
            secrets.push((class, id, secret));
        }
        assert!(secrets.iter().any(|s| s.0 == "Edit") && secrets.iter().any(|s| s.0 == "OtpInput"));
        let plain = ui.add(aylis_controls::Edit::new("visivel"), form);
        ui.layout();
        let update = tree(&ui, form, 1.0);
        let node = |id| update.nodes.iter().find(|(n, _)| *n == node_id(id)).map(|(_, n)| n).unwrap();
        let all = format!("{:?}", update.nodes);
        for (class, id, secret) in secrets {
            let n = node(id);
            assert_eq!(n.role(), Role::PasswordInput, "{class}");
            // O texto de agora (o `DateEdit` limpa a data inválida no layout).
            assert_eq!(n.value(), Some("•".repeat(text_of(&ui, id).chars().count()).as_str()), "{class}");
            assert!(!all.contains(secret), "{class}: a senha na árvore");
        }
        assert_eq!(node(plain).role(), Role::TextInput);
        assert_eq!(node(plain).value(), Some("visivel"));
    }

    /// Uma tela com `labels` rótulos (em painéis de 100) e um grid de `rows` registros.
    fn big_screen(labels: usize, rows: usize) -> (Ui, ComponentId, ComponentId) {
        use aylis_data::{ClientDataSet, DataSource, Field, FieldType, Value, data_set};
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Tela grande", 1920.0, 1080.0));
        for p in 0..labels.div_ceil(100) {
            let panel = ui.add(aylis_controls::Panel::default(), form);
            ui.control_mut(panel).unwrap().set_rect((p % 20) as f32 * 96.0, (p / 20) as f32 * 60.0, 96.0, 60.0);
            for i in 0..100.min(labels - p * 100) {
                let l = ui.add(aylis_controls::Label::new(format!("Valor {p}.{i}")), panel);
                ui.control_mut(l).unwrap().set_rect(0.0, i as f32 * 0.6, 96.0, 0.6);
            }
        }
        let cds = ui.add(ClientDataSet::new(), form);
        ui.add(Field::new("id", FieldType::Integer), cds);
        ui.add(Field::new("nome", FieldType::String), cds);
        let ds = ui.add(DataSource::new(cds), form);
        let grid = ui.add(aylis_dbcontrols::DataGrid::new(ds), form);
        ui.control_mut(grid).unwrap().set_rect(0.0, 600.0, 1920.0, 480.0);
        let mut loaded = 0;
        while loaded < rows {
            let n = 100_000.min(rows - loaded);
            let batch = (loaded..loaded + n).map(|r| vec![Value::Int(r as i64), Value::String(format!("Registro {r}"))]).collect();
            data_set(&mut ui, cds).append_rows(batch, loaded + n < rows).unwrap();
            loaded += n;
        }
        ui.layout();
        // O grid prepara as linhas visíveis na pintura.
        let mut canvas = aylis_core::pages::RecordingCanvas::new(None);
        ui.paint(form, &mut canvas);
        (ui, form, grid)
    }

    /// O grid virtualizado diz o total de linhas e de colunas (não só as visíveis).
    #[test]
    fn the_virtual_grid_tells_the_whole_size() {
        let (ui, form, grid) = big_screen(10, 50_000);
        let update = tree(&ui, form, 1.0);
        let node = update.nodes.iter().find(|(n, _)| *n == node_id(grid)).map(|(_, n)| n).unwrap();
        assert_eq!((node.row_count(), node.column_count()), (Some(50_000), Some(2)));
    }

    /// A árvore do leitor de tela em escala (26/11): quanto custa montar a árvore inteira (o
    /// que a janela faz a cada quadro com o leitor ativo).
    ///
    /// ```text
    /// cargo test -p aylis-platform-winit --release --lib access::tests::accessibility_tree_cost -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "medição: rode em release (veja o comentário)"]
    fn accessibility_tree_cost() {
        let mut rows = Vec::new();
        for (labels, records) in [(1_000, 1_000_000), (18_000, 1_000_000)] {
            let (ui, form, _) = big_screen(labels, records);
            let mut times = Vec::new();
            let mut nodes = 0;
            for _ in 0..7 {
                let started = std::time::Instant::now();
                let update = tree(&ui, form, 1.0);
                times.push(started.elapsed().as_secs_f64() * 1000.0);
                nodes = update.nodes.len();
            }
            times.sort_by(f64::total_cmp);
            let ms = (times[times.len() / 2] * 100.0).round() / 100.0;
            println!("{labels} rótulos + grid de {records}: {nodes} nós, {ms} ms por árvore");
            rows.push(serde_json::json!({ "rotulos": labels, "registros_no_grid": records, "nos": nodes, "arvore_ms": ms }));
        }
        println!("AYLIS_ACCESS {}", serde_json::Value::Array(rows));
    }

    /// Os botões e as escolhas compactas dizem ao leitor de tela o que são e o valor (a auditoria
    /// de 10/12, botões e escolhas): o SplitButton e o Chip são botões, o Rating e o RangeSlider
    /// deslizantes com o valor, o ProgressCircle um progresso, o Icon uma imagem e o painel
    /// `interactive` um botão.
    #[test]
    fn choice_controls_have_roles_and_values() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Escolhas", 600.0, 400.0));
        let make = |ui: &mut Ui, class: &str| ui.create(class, Some(form)).unwrap();
        let split = make(&mut ui, "SplitButton");
        let chip = make(&mut ui, "Chip");
        let rating = make(&mut ui, "Rating");
        let range = make(&mut ui, "RangeSlider");
        let circle = make(&mut ui, "ProgressCircle");
        let segmented = make(&mut ui, "SegmentedControl");
        let group = make(&mut ui, "ButtonGroup");
        let chips = make(&mut ui, "ChipGroup");
        let icon = make(&mut ui, "Icon");
        let panel = make(&mut ui, "Panel");
        ui.set_prop(panel, "interactive", true).unwrap();
        ui.layout();

        let update = tree(&ui, form, 1.0);
        let node = |id: ComponentId| update.nodes.iter().find(|(n, _)| *n == node_id(id)).map(|(_, node)| node).unwrap();
        for (id, role) in [
            (split, Role::Button),
            (chip, Role::Button),
            (rating, Role::Slider),
            (range, Role::Slider),
            (circle, Role::ProgressIndicator),
            (segmented, Role::RadioGroup),
            (group, Role::Group),
            (chips, Role::Group),
            (icon, Role::Image),
            (panel, Role::Button),
        ] {
            assert_eq!(node(id).role(), role, "{:?}", ui.class_name(id));
        }
        assert_eq!((node(rating).numeric_value(), node(rating).max_numeric_value()), (Some(3.0), Some(5.0)));
        assert_eq!(node(range).value(), Some("20 – 80"));
        assert_eq!(node(circle).numeric_value(), Some(65.0));
    }

    /// Os de texto e de entrada têm papel (e não o contêiner genérico): o UpDown com o valor e
    /// os limites, o HotkeyEdit com o atalho no valor, a conversa e o documento.
    #[test]
    fn text_entry_controls_have_roles() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Texto", 600.0, 400.0));
        let make = |ui: &mut Ui, class: &str| ui.create(class, Some(form)).unwrap();
        let updown = make(&mut ui, "UpDown");
        ui.set_prop(updown, "value", 3.0).unwrap();
        let otp = make(&mut ui, "OtpInput");
        let hotkey = make(&mut ui, "HotkeyEdit");
        ui.set_prop(hotkey, "hotkey", "Ctrl+S").unwrap();
        let popup_edit = make(&mut ui, "PopupEdit");
        let rich = make(&mut ui, "RichEditor");
        let chat = make(&mut ui, "ChatView");
        ui.layout();

        let update = tree(&ui, form, 1.0);
        let node = |id: ComponentId| update.nodes.iter().find(|(n, _)| *n == node_id(id)).map(|(_, node)| node).unwrap();
        for (id, role) in [
            (updown, Role::SpinButton),
            (otp, Role::TextInput),
            (hotkey, Role::TextInput),
            (popup_edit, Role::TextInput),
            (rich, Role::MultilineTextInput),
            (chat, Role::Log),
        ] {
            assert_eq!(node(id).role(), role, "{:?}", ui.class_name(id));
        }
        assert_eq!((node(updown).numeric_value(), node(updown).min_numeric_value(), node(updown).max_numeric_value()), (Some(3.0), Some(0.0), Some(10.0)));
        assert_eq!(node(hotkey).value(), Some("Ctrl+S"));
    }

    /// Os avisos e os visuais do lote visuais-feedback têm papel (antes, todos eram o contêiner
    /// genérico), e os avisos são regiões ao vivo: o leitor anuncia o que aparece.
    #[test]
    fn notices_and_visuals_have_roles_and_live_regions() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new("Avisos", 800.0, 600.0));
        let classes = [
            ("Snackbar", Role::Status),
            ("ToastStack", Role::Status),
            ("Banner", Role::Alert),
            ("Badge", Role::Label),
            ("Avatar", Role::Image),
            ("AvatarGroup", Role::Image),
            ("ActivityIndicator", Role::ProgressIndicator),
            ("Breadcrumb", Role::Navigation),
            ("Stepper", Role::Navigation),
            ("Timeline", Role::List),
            ("SpeedDial", Role::Button),
            ("PageControl", Role::Slider),
            ("TitleBar", Role::TitleBar),
            ("Gauge", Role::Meter),
            ("AngleDial", Role::Slider),
            ("EmptyState", Role::Group),
            ("DirectionPad", Role::Group),
            ("Joystick", Role::Group),
            ("TimingEditor", Role::Group),
            ("SeekBar", Role::Slider),
            ("Waveform", Role::Slider),
            ("LevelMeter", Role::Meter),
            ("RecordButton", Role::Button),
            ("MediaCard", Role::Button),
            ("ScreenLayout", Role::Group),
            ("CropBox", Role::Group),
            ("FrameView", Role::Image),
        ];
        let ids: Vec<(ComponentId, Role)> = classes.iter().map(|(class, role)| (ui.create(class, Some(form)).unwrap(), *role)).collect();
        ui.layout();
        let update = tree(&ui, form, 1.0);
        let node = |id: ComponentId| update.nodes.iter().find(|(n, _)| *n == node_id(id)).map(|(_, node)| node).unwrap();
        for (id, role) in &ids {
            assert_eq!(node(*id).role(), *role, "{:?}", ui.class_name(*id));
        }
        assert_eq!(node(ids[0].0).live(), Some(Live::Polite), "o Snackbar é região ao vivo");
        assert_eq!(node(ids[2].0).live(), Some(Live::Assertive), "o Banner é alerta");
        assert_eq!(node(ids[2].0).label(), Some("Aviso"), "o Banner tem o título como nome");
        // A barra de tempo diz a posição e a duração (o leitor fala "75 de 240").
        let seek = ids.iter().find(|(id, _)| ui.class_name(*id) == Some("SeekBar")).unwrap().0;
        ui.set_prop(seek, "duration", 240.0).unwrap();
        ui.set_prop(seek, "position", 75.0).unwrap();
        let update = tree(&ui, form, 1.0);
        let seek_node = update.nodes.iter().find(|(n, _)| *n == node_id(seek)).map(|(_, node)| node).unwrap();
        assert_eq!((seek_node.numeric_value(), seek_node.min_numeric_value(), seek_node.max_numeric_value()), (Some(75.0), Some(0.0), Some(240.0)));
    }
}
