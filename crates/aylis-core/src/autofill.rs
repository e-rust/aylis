//! O gerenciador de senhas do sistema nos campos de texto (o iCloud, o Google, o Samsung Pass).
//!
//! O campo diz o que ele é no `content_type` ([`ContentType`]), e a plataforma entrega ao sistema os
//! campos do form ([`AutofillService`]). O sistema oferece preencher ao focar um deles, e guardar
//! quando o app diz que o login valeu ([`Ui::finish_autofill`]).

use crate::platform::Services;
use crate::{ComponentId, PropEnum, PropValue, RectF, Ui};

/// O que um campo guarda, para o gerenciador de senhas do sistema.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentType {
    /// Nada é oferecido, também num campo de senha.
    #[default]
    None,
    /// O usuário (ou o e-mail) do login.
    Username,
    /// A senha atual.
    Password,
    /// A senha nova, no cadastro e na troca: o sistema oferece criar uma.
    NewPassword,
    /// O código que chega por mensagem.
    OneTimeCode,
}

impl PropEnum for ContentType {
    const NAMES: &'static [&'static str] = &["none", "username", "password", "new_password", "one_time_code"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Username, Self::Password, Self::NewPassword, Self::OneTimeCode].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Um campo oferecido ao sistema.
#[derive(Clone, Debug, PartialEq)]
pub struct AutofillField {
    /// O mesmo número enquanto o componente existir (o Android identifica os campos por um `int`).
    pub number: i32,
    pub content: ContentType,
    /// Nas coordenadas do form.
    pub rect: RectF,
    pub text: String,
    /// O trecho selecionado, em caracteres (vazio: o cursor).
    pub selection: (usize, usize),
    /// Um campo de senha: o valor nunca vai a um log.
    pub secret: bool,
}

/// Os campos do form e o que está com o foco.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutofillState {
    pub fields: Vec<AutofillField>,
    pub focused: Option<i32>,
}

/// O gerenciador de senhas da plataforma.
pub trait AutofillService {
    /// Os campos mudaram: apareceram, saíram, mudaram de valor, de lugar ou de foco.
    fn update(&mut self, state: &AutofillState);
    /// O login terminou. `save`: o sistema pode oferecer guardar o que está nos campos.
    fn finish(&mut self, save: bool);
}

/// O que o sistema já sabe dos campos.
#[derive(Default)]
pub struct AutofillTracker {
    form: Option<ComponentId>,
    fields: Vec<(i32, ComponentId)>,
    last_number: i32,
    focus: Option<ComponentId>,
    state: AutofillState,
    /// Terminado: nada volta a ser oferecido até o foco mudar (o campo da senha continua com ele).
    finished: bool,
}

fn content_of(ui: &Ui, id: ComponentId) -> ContentType {
    match ui.get_prop(id, "content_type") {
        Ok(PropValue::Enum(name)) => ContentType::NAMES.iter().position(|n| *n == name).and_then(ContentType::from_index).unwrap_or_default(),
        _ => ContentType::None,
    }
}

/// Os campos visíveis de `id` para baixo, na ordem da tela.
fn collect(ui: &Ui, id: ComponentId, out: &mut Vec<ComponentId>) {
    if ui.control(id).is_none_or(|c| !c.visible()) {
        return;
    }
    if content_of(ui, id) != ContentType::None {
        out.push(id);
    }
    for &child in ui.children(id) {
        collect(ui, child, out);
    }
}

/// O form que chama o `finish_autofill` pelo nome está em uso nessa hora (sem o `control`): conta como
/// visível.
fn shown(ui: &Ui, id: ComponentId) -> bool {
    let mut current = Some(id);
    while let Some(c) = current {
        if ui.control(c).is_some_and(|c| !c.visible()) {
            return false;
        }
        current = ui.parent(c);
    }
    true
}

impl AutofillTracker {
    /// `true`: o estado mudou. Sem campo com `content_type` no foco, custa uma leitura.
    fn update(&mut self, ui: &Ui, form: ComponentId) -> bool {
        let focus = ui.focused(form);
        let moved = self.focus != focus || self.form != Some(form);
        if self.finished && !moved {
            return false;
        }
        self.finished = false;
        let wanted = focus.is_some_and(|f| content_of(ui, f) != ContentType::None);
        if self.form != Some(form) {
            self.fields.clear();
        }
        (self.form, self.focus) = (Some(form), focus);
        // Os campos são procurados só quando o foco entra num deles.
        if moved && wanted {
            let mut ids = Vec::new();
            collect(ui, form, &mut ids);
            let old = std::mem::take(&mut self.fields);
            for id in ids {
                let number = old.iter().find(|(_, o)| *o == id).map_or_else(
                    || {
                        self.last_number += 1;
                        self.last_number
                    },
                    |(n, _)| *n,
                );
                self.fields.push((number, id));
            }
        }
        let mut state = AutofillState::default();
        for &(number, id) in &self.fields {
            // O campo em uso (dentro de um evento dele, como o Enter da senha) não se lê agora: vale o que
            // foi lido na última entrada.
            if ui.control(id).is_none() && ui.parent(id).is_some() {
                state.fields.extend(self.state.fields.iter().find(|f| f.number == number).cloned());
                if focus == Some(id) {
                    state.focused = Some(number);
                }
                continue;
            }
            let content = content_of(ui, id);
            let (Some(rect), true) = (ui.absolute_rect(id), content != ContentType::None && shown(ui, id)) else { continue };
            let count = |name: &str| ui.get_prop(id, name).ok().and_then(|v| v.to_i64().ok()).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
            let start = count("sel_start");
            state.fields.push(AutofillField {
                number,
                content,
                rect,
                text: ui.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default(),
                selection: (start, start + count("sel_length")),
                secret: crate::secret::is_secret(ui, id),
            });
            if focus == Some(id) {
                state.focused = Some(number);
            }
        }
        let changed = state != self.state;
        self.state = state;
        changed
    }
}

impl Ui {
    /// Entrega ao gerenciador de senhas o que mudou nos campos de `form`. A plataforma chama depois
    /// de cada entrada.
    pub fn sync_autofill(&mut self, form: ComponentId) {
        if self.services().autofill.is_none() {
            return;
        }
        let mut tracker = std::mem::take(&mut self.services_mut().autofill_tracker);
        let changed = tracker.update(self, form);
        let Services { autofill, autofill_tracker, .. } = self.services_mut();
        if let (true, Some(service)) = (changed, autofill) {
            service.update(&tracker.state);
        }
        *autofill_tracker = tracker;
    }

    /// O login de `form` terminou. `save`: o servidor aceitou, e o sistema pode perguntar se guarda a
    /// senha; senão, nada se oferece. Chame antes de limpar o campo da senha. Sem um campo com
    /// `content_type`, ou numa plataforma sem gerenciador, não faz nada.
    pub fn finish_autofill(&mut self, form: ComponentId, save: bool) {
        let form = self.form_of(form);
        self.sync_autofill(form);
        let Services { autofill, autofill_tracker: t, .. } = self.services_mut();
        let Some(service) = autofill else { return };
        if t.state.fields.is_empty() {
            return;
        }
        service.finish(save);
        t.finished = true;
        t.fields.clear();
        t.state = AutofillState::default();
    }

    /// Os campos que o sistema conhece agora.
    pub fn autofill_state(&self) -> &AutofillState {
        &self.services().autofill_tracker.state
    }

    /// O sistema preencheu o campo `number`: o texto inteiro muda, como se digitado (com o
    /// `on_change`, sem o Enter). `false`: o campo não existe mais ou não aceita texto.
    pub fn autofill(&mut self, number: i32, text: &str) -> bool {
        let Some(id) = self.autofill_component(number) else { return false };
        let blocked = matches!(self.get_prop(id, "read_only"), Ok(PropValue::Bool(true))) || !self.is_effectively_enabled(id);
        if blocked {
            return false;
        }
        let text = self.filter_text(id, None, text);
        let len = self.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(|t| t.chars().count())).unwrap_or(0);
        self.set_prop(id, "sel_start", 0i64).is_ok() && self.set_prop(id, "sel_length", len as i64).is_ok() && self.invoke(id, "insert_text", &[PropValue::String(text)]).is_ok()
    }

    /// O componente do campo `number`.
    pub fn autofill_component(&self, number: i32) -> Option<ComponentId> {
        let id = self.services().autofill_tracker.fields.iter().find(|(n, _)| *n == number)?.1;
        self.component(id).map(|_| id)
    }
}
