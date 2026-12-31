//! Quem aponta para quem: as propriedades do tipo componente (o `data_source` de um DBEdit, o
//! `data_set` de um DataSource, o `popup_menu`) formam um índice que o `Ui` monta quando
//! alguém pergunta e corrige quando uma referência pode ter mudado.
//!
//! Serve a duas coisas: o dataset avisa só os controles ligados a ele, sem
//! percorrer o app inteiro a cada registro; e liberar um componente limpa
//! sozinho as referências a ele (sem cada componente fazer à mão).
//!
//! Um componente é relido na próxima pergunta quando entra, quando uma propriedade dele que
//! aponta para outro é gravada (`set_prop`) ou quando alguém o altera direto (`get_mut`,
//! `component_mut`, um método dele). Só ele: remontar o índice percorre todas as propriedades
//! do app, e um app de 40 mil componentes pagava uns 28 ms na primeira liberação depois de
//! qualquer mudança (28/12). Com muita gente mudada, o índice é remontado inteiro.

use std::collections::HashMap;

use crate::component::ComponentId;
use crate::prop::{PropKind, PropValue};
use crate::ui::Ui;

/// Destino → quem aponta para ele, por qual propriedade.
pub(crate) type Index = HashMap<ComponentId, Vec<(ComponentId, &'static str)>>;

impl Ui {
    /// Quem aponta para `target` por uma propriedade do tipo componente, e por qual:
    /// `[(dbEdit, "data_source"), ...]`.
    pub fn referrers(&self, target: ComponentId) -> Vec<(ComponentId, &'static str)> {
        self.refresh_references();
        let found = self.references.borrow().as_ref().and_then(|i| i.get(&target).cloned()).unwrap_or_default();
        // Em desenvolvimento, confere com a busca completa: uma referência trocada por fora
        // (no campo, dentro de um método) apareceria aqui.
        if cfg!(debug_assertions) {
            let fresh = self.build_references().remove(&target).unwrap_or_default();
            if fresh != self.readable(&found) {
                crate::stderr_line!("aylis: índice de referências desatualizado para {}: {found:?} ≠ {fresh:?}", self.path_of(target));
                *self.references.borrow_mut() = None;
                return fresh;
            }
        }
        found
    }

    /// Quem aponta para algum de `targets` (liberar vários de uma vez): uma consulta ao índice
    /// e, em desenvolvimento, uma só conferência completa. Perguntar um por um refazia a
    /// conferência para cada um: liberar a página de Traduções do NoOBS (2557 componentes)
    /// levava 2,7 s em debug (relatado pelo autor em 07/11).
    pub(crate) fn referrers_of_all(&self, targets: &[ComponentId]) -> Vec<(ComponentId, &'static str)> {
        self.refresh_references();
        let of = |index: &Index| -> Vec<(ComponentId, &'static str)> { targets.iter().filter_map(|t| index.get(t)).flatten().copied().collect() };
        let found = self.references.borrow().as_ref().map(of).unwrap_or_default();
        if cfg!(debug_assertions) {
            let fresh = of(&self.build_references());
            if fresh != self.readable(&found) {
                crate::stderr_line!("aylis: índice de referências desatualizado ao liberar: {found:?} ≠ {fresh:?}");
                *self.references.borrow_mut() = None;
                return fresh;
            }
        }
        found
    }

    /// Sem os que estão no meio de um evento: a busca completa não os lê (o índice os guarda, e o
    /// fim do evento os relê), e isso não é um índice desatualizado.
    fn readable(&self, found: &[(ComponentId, &'static str)]) -> Vec<(ComponentId, &'static str)> {
        found.iter().copied().filter(|(source, _)| self.component(*source).is_some()).collect()
    }

    /// Joga o índice fora (as referências de muitos podem ter mudado).
    pub(crate) fn forget_references(&self) {
        *self.references.borrow_mut() = None;
        self.stale_references.borrow_mut().clear();
    }

    /// As referências de `source` podem ter mudado: só ele é relido na próxima pergunta.
    pub(crate) fn forget_references_of(&self, source: ComponentId) {
        if self.references.borrow().is_some() {
            self.stale_references.borrow_mut().insert(source);
        }
    }

    /// Deixa o índice em dia: monta (na primeira pergunta) ou relê só quem mudou.
    fn refresh_references(&self) {
        let stale = std::mem::take(&mut *self.stale_references.borrow_mut());
        if self.references.borrow().is_none() || stale.len() > 64 + self.slot_count() / 4 {
            let index = self.build_references();
            *self.references.borrow_mut() = Some(index);
            return;
        }
        if stale.is_empty() {
            return;
        }
        let mut fresh = Index::new();
        let mut names = Vec::new();
        for &source in &stale {
            self.read_references(source, &mut names, &mut fresh);
        }
        if let Some(index) = self.references.borrow_mut().as_mut() {
            index.retain(|_, sources| {
                sources.retain(|(source, _)| !stale.contains(source));
                !sources.is_empty()
            });
            for (target, sources) in fresh {
                let all = index.entry(target).or_default();
                all.extend(sources);
                // Na ordem de quem monta o índice inteiro (a de criação).
                all.sort_unstable();
            }
        }
    }

    /// Componentes liberados: saem do índice (como destino e como quem aponta), sem
    /// remontá-lo.
    pub(crate) fn prune_references(&self, gone: &std::collections::HashSet<ComponentId>) {
        if let Some(index) = self.references.borrow_mut().as_mut() {
            index.retain(|target, sources| {
                sources.retain(|(source, _)| !gone.contains(source));
                !gone.contains(target) && !sources.is_empty()
            });
        }
    }

    fn build_references(&self) -> Index {
        let mut index = Index::new();
        let mut names: Vec<&'static str> = Vec::new();
        for source in self.components() {
            self.read_references(source, &mut names, &mut index);
        }
        index
    }

    /// As referências de `source`, somadas a `index` (`names` é só o espaço de trabalho).
    fn read_references(&self, source: ComponentId, names: &mut Vec<&'static str>, index: &mut Index) {
        // Só as propriedades do tipo componente (poucas: `popup_menu`, `drag_image`,
        // `data_source`...), sem montar a lista inteira de cada um.
        let Some(component) = self.component(source) else { return };
        names.clear();
        let mut layer = Some(component);
        while let Some(l) = layer {
            names.extend(l.props().iter().filter(|p| p.kind == PropKind::Component).map(|p| p.name));
            layer = l.inner();
        }
        if component.control().is_some() {
            names.extend(crate::ControlBase::PROPS.iter().filter(|p| p.kind == PropKind::Component).map(|p| p.name));
        }
        names.sort_unstable();
        names.dedup();
        for &name in names.iter() {
            if let Ok(PropValue::Component(Some(target))) = self.get_prop(source, name) {
                index.entry(target).or_default().push((source, name));
            }
        }
    }
}
