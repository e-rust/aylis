//! # ChipGroup: Filtrar uma lista por etiquetas
//!
//! Com `multiple`, várias etiquetas ficam marcadas (`selected`); a lista mostra os pratos que têm
//! todas elas.

use aylis::prelude::*;

use crate::generated::FrmChipGroupFilter;

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {}

/// Os pratos e as etiquetas de cada um.
const PRATOS: [(&str, &[&str]); 4] = [
    ("Salada de grão-de-bico", &["Vegano", "Sem glúten"]),
    ("Lasanha", &[]),
    ("Mousse de cacau", &["Vegano", "Doce"]),
    ("Pudim", &["Doce", "Sem glúten"]),
];

impl FrmChipGroupFilter {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.filtrar(ui);
    }

    pub fn chp_filtros_change(&mut self, ui: &mut Ui, _sender: crate::generated::ChipGroup, _etiqueta: String) {
        self.filtrar(ui);
    }

    /// Os pratos com todas as etiquetas marcadas.
    fn filtrar(&mut self, ui: &mut Ui) {
        let marcadas = self.chpFiltros.selected(ui);
        let pratos: Vec<&str> = PRATOS.iter().filter(|(_, etiquetas)| marcadas.iter().all(|m| etiquetas.contains(&m.as_str()))).map(|(nome, _)| *nome).collect();
        self.lstPratos.set_items(ui, &pratos);
    }
}
