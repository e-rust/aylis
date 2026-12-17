//! Os forms empilhados dentro de um contêiner (o `FormStack`: uma pilha de telas por aba, com a
//! barra de abas de fora sempre à vista). O form fica com o ciclo dele: abre com o `on_show`,
//! fecha com o [`Ui::close`] (a pergunta do `on_close_query`, a `transition`, o `on_close` e o
//! `close_action`) e volta a ser um form solto. Só a tela de cima da pilha escolhida aparece.

use std::collections::HashMap;

use crate::component::ComponentId;
use crate::error::{Error, Result};
use crate::prop::{PropEnum, PropValue};
use crate::transition::{Transition, TRANSITION_MS};
use crate::ui::Ui;
use crate::{EventArgs, ModalResult};

/// Um form que está num contêiner, na pilha `layer` dele.
struct Hosted {
    form: ComponentId,
    host: ComponentId,
    layer: usize,
    /// Está saindo (a transição): já não conta na pilha.
    leaving: bool,
}

#[derive(Default)]
struct HostedForms {
    forms: Vec<Hosted>,
    /// A pilha à vista de cada contêiner.
    current: HashMap<ComponentId, usize>,
}

impl Ui {
    /// Põe o form solto `form` em cima da pilha `layer` de `host`, ocupando a área dele. Aberto
    /// numa janela, ele a larga. Entra com a `transition` dele, menos a primeira tela da pilha,
    /// que a tecla Voltar também não fecha.
    pub fn host_form(&mut self, form: ComponentId, host: ComponentId, layer: usize) -> Result<()> {
        if !self.contains(form) || !self.contains(host) {
            return Err(Error::InvalidId);
        }
        if self.parent(form).is_some() || self.main_form() == Some(form) || self.is_modal(form) || self.is_ancestor(form, host) {
            return Err(Error::invalid("a tela tem de ser um form solto, que não seja o principal nem um modal"));
        }
        if self.is_open(form) && !self.release_window(form) {
            return Err(Error::invalid("o form não larga a janela"));
        }
        self.rename_to_host(form, host);
        self.set_parent(form, Some(host))?;
        let below = self.hosted_forms(host, layer).last().copied();
        self.extension::<HostedForms>().forms.push(Hosted { form, host, layer, leaving: false });
        if let Some(cb) = self.control_mut(form) {
            cb.set_align(crate::Align::Client);
        }
        let shown = self.hosted_layer(host) == layer;
        let kind = self.hosted_transition(form);
        self.leave_focus_of(below);
        self.show_hosted(host);
        if let Some(below) = below.filter(|_| shown && kind != Transition::None) {
            if let Some(cb) = self.control_mut(below) {
                cb.set_visible(true);
            }
            self.start_transition(Some(below), Some(form), kind, TRANSITION_MS, false);
        }
        self.report(&crate::activity::Activity::FormShown { form, modal: false });
        if let Ok(PropValue::Component(Some(first))) = self.get_prop(form, "active_control") {
            self.set_focus(first);
        }
        self.fire(form, "on_show", &EventArgs::None);
        self.invalidate_form(form);
        Ok(())
    }

    /// A pilha `layer` de `host`, de baixo para cima (a última é a tela à vista).
    pub fn hosted_forms(&self, host: ComponentId, layer: usize) -> Vec<ComponentId> {
        let Some(hosted) = self.extension_ref::<HostedForms>() else { return Vec::new() };
        hosted.forms.iter().filter(|h| h.host == host && h.layer == layer && !h.leaving && self.parent(h.form) == Some(host)).map(|h| h.form).collect()
    }

    /// A pilha de `host` que está à vista.
    pub fn hosted_layer(&self, host: ComponentId) -> usize {
        self.extension_ref::<HostedForms>().and_then(|h| h.current.get(&host).copied()).unwrap_or(0)
    }

    /// Troca a pilha à vista: as outras ficam como estão, escondidas.
    pub fn set_hosted_layer(&mut self, host: ComponentId, layer: usize) {
        let before = self.hosted_layer(host);
        if before == layer {
            return;
        }
        let top = self.hosted_forms(host, before).last().copied();
        self.leave_focus_of(top);
        self.extension::<HostedForms>().current.insert(host, layer);
        self.show_hosted(host);
        self.invalidate_form(host);
    }

    /// O form está numa pilha ([`Ui::host_form`]).
    pub fn is_hosted_form(&self, form: ComponentId) -> bool {
        self.hosted(form).is_some()
    }

    fn hosted(&self, form: ComponentId) -> Option<&Hosted> {
        self.extension_ref::<HostedForms>()?.forms.iter().find(|h| h.form == form && self.parent(form) == Some(h.host))
    }

    /// Só a tela de cima da pilha escolhida aparece (e as que estão saindo dela).
    fn show_hosted(&mut self, host: ComponentId) {
        let layer = self.hosted_layer(host);
        let top = self.hosted_forms(host, layer).last().copied();
        let all: Vec<(ComponentId, bool)> =
            self.extension::<HostedForms>().forms.iter().filter(|h| h.host == host).map(|h| (h.form, Some(h.form) == top || (h.leaving && h.layer == layer))).collect();
        for (form, visible) in all {
            if self.control(form).is_some_and(|cb| cb.visible() != visible) {
                if let Some(cb) = self.control_mut(form) {
                    cb.set_visible(visible);
                }
            }
        }
    }

    /// A tela vai ficar escondida: o foco não fica num campo dela.
    fn leave_focus_of(&mut self, form: Option<ComponentId>) {
        let Some(form) = form.filter(|&f| self.contains(f)) else { return };
        let root = self.root_of(form);
        if self.focused(root).is_some_and(|f| f == form || self.is_ancestor(form, f)) {
            self.clear_focus(root);
        }
    }

    /// O mesmo form em duas pilhas (o detalhe aberto em duas abas): o segundo ganha um nome livre
    /// (`nome2`), como as instâncias soltas, e volta ao dele ao sair.
    fn rename_to_host(&mut self, form: ComponentId, host: ComponentId) {
        let Some(name) = self.name(form).map(str::to_string).filter(|n| !n.is_empty()) else { return };
        let free = self.free_name_in(host, &name);
        if free != name {
            self.remember_form_class(form, &name);
            let _ = self.set_name(form, &free);
        }
    }

    /// A `transition` do form (a entrada dele na pilha).
    fn hosted_transition(&self, form: ComponentId) -> Transition {
        match self.get_prop(form, "transition") {
            Ok(PropValue::Enum(name)) => <Transition as PropEnum>::from_name(&name).unwrap_or_default(),
            _ => Transition::None,
        }
    }

    /// O [`Ui::close`] de um form numa pilha.
    pub(crate) fn close_hosted_form(&mut self, form: ComponentId) -> bool {
        if self.hosted(form).is_some_and(|h| h.leaving) {
            // O fim da transição de saída (a pergunta já foi feita); antes dele, já está saindo.
            if self.closing_now == Some(form) {
                self.finish_hosted_form(form);
            }
            return true;
        }
        match self.ask(form, "on_close_query", &EventArgs::None) {
            crate::question::Asked::Answered(answer) => {
                if !self.close_answer(form, &answer) {
                    return false;
                }
            }
            crate::question::Asked::Deferred(token) => {
                self.on_answer(token, move |ui, answer| {
                    if ui.close_answer(form, &answer) && ui.is_hosted_form(form) {
                        ui.leave_host(form);
                    }
                });
                return false;
            }
        }
        // O handler pode ter fechado o form enquanto respondia.
        if self.is_hosted_form(form) {
            self.leave_host(form);
        }
        true
    }

    /// Sai da pilha: a de baixo aparece, e o form desliza para fora ou some na hora.
    fn leave_host(&mut self, form: ComponentId) {
        let Some((host, layer)) = self.hosted(form).map(|h| (h.host, h.layer)) else { return };
        let shown = self.hosted_layer(host) == layer && self.hosted_forms(host, layer).last() == Some(&form);
        self.leave_focus_of(Some(form));
        if let Some(h) = self.extension::<HostedForms>().forms.iter_mut().find(|h| h.form == form) {
            h.leaving = true;
        }
        self.show_hosted(host);
        let (kind, below) = (self.hosted_transition(form), self.hosted_forms(host, layer).last().copied());
        if shown && below.is_some() && kind != Transition::None {
            self.start_transition(Some(form), below, kind.reversed(), TRANSITION_MS, true);
        } else {
            self.finish_hosted_form(form);
        }
        self.fire(host, "on_navigate", &EventArgs::Value(PropValue::Int(self.hosted_forms(host, layer).len() as i64)));
    }

    fn finish_hosted_form(&mut self, form: ComponentId) {
        let Some(host) = self.hosted(form).map(|h| h.host) else { return };
        self.extension::<HostedForms>().forms.retain(|h| h.form != form);
        self.report(&crate::activity::Activity::FormClosed { form });
        self.tell_form_closed(form);
        if let Some(cb) = self.control_mut(form) {
            cb.set_visible(false);
            cb.set_align(crate::Align::None);
        }
        let _ = self.set_parent(form, None);
        if let Some(class) = self.form_class(form).map(str::to_string) {
            if !self.roots().iter().any(|&r| self.name(r).is_some_and(|n| n.eq_ignore_ascii_case(&class))) {
                let _ = self.set_name(form, &class);
            }
        }
        self.fire(form, "on_close", &EventArgs::Value(PropValue::Enum(ModalResult::None.name().to_string())));
        if self.contains(form) && matches!(self.get_prop(form, "close_action"), Ok(PropValue::Enum(ref a)) if a == "free") {
            self.free_later(form);
        }
        if self.contains(host) {
            self.invalidate_form(host);
        }
    }

    /// A tela à vista numa pilha de `form` (e se é a primeira da pilha): a tecla Voltar é dela
    /// antes de ser do form.
    pub(crate) fn top_hosted_form(&self, form: ComponentId) -> Option<(ComponentId, bool)> {
        let hosted = self.extension_ref::<HostedForms>()?;
        let visible = |id: ComponentId| {
            let mut node = Some(id);
            while let Some(n) = node.filter(|&n| n != form) {
                if !self.control(n).is_some_and(|cb| cb.visible()) {
                    return false;
                }
                node = self.parent(n);
            }
            true
        };
        let top = hosted.forms.iter().rev().find(|h| !h.leaving && self.contains(h.form) && self.root_of(h.form) == form && visible(h.form))?;
        Some((top.form, self.hosted_forms(top.host, top.layer).first() == Some(&top.form)))
    }

    /// O componente saiu: as pilhas dele e os lugares do form somem.
    pub(crate) fn forget_hosted(&mut self, freed: &[ComponentId]) {
        if self.extension_ref::<HostedForms>().is_some() {
            let hosted = self.extension::<HostedForms>();
            hosted.forms.retain(|h| !freed.contains(&h.form) && !freed.contains(&h.host));
            hosted.current.retain(|h, _| !freed.contains(h));
        }
    }
}
