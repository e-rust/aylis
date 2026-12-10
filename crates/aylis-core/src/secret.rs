//! Campo de senha: o valor nunca sai da tela.
//!
//! Um controle se declara senha com a propriedade `password` ligada (o `Edit`, o `OtpInput`;
//! uma classe nova só precisa da propriedade). O app lê o valor pelo código, como sempre (o
//! login precisa dele); o que leva a tela para fora (a árvore de acessibilidade, o MCP, o
//! Inspetor da IDE pelo canal de desenvolvimento, a gravação de uso) usa [`outside`], que
//! troca o valor por `•`, um por caractere, como os sistemas fazem (o leitor de tela diz
//! "ponto, ponto...").

use crate::{ComponentId, PropValue, Ui};

/// As propriedades que guardam o valor digitado de um campo de senha.
pub const VALUE_PROPS: &[&str] = &["text", "sel_text", "value"];

/// O caractere que fica no lugar de cada letra da senha.
pub const MASK: char = '•';

/// O controle se declara senha (`password` ligado)?
pub fn is_secret(ui: &Ui, id: ComponentId) -> bool {
    matches!(ui.get_prop(id, "password"), Ok(PropValue::Bool(true)))
}

/// A propriedade `prop` de `id` guarda o valor de uma senha?
pub fn hides(ui: &Ui, id: ComponentId, prop: &str) -> bool {
    VALUE_PROPS.contains(&prop) && is_secret(ui, id)
}

/// `•` por caractere de `text`.
pub fn mask(text: &str) -> String {
    std::iter::repeat_n(MASK, text.chars().count()).collect()
}

/// O valor de `prop` como pode sair da tela: o de um campo de senha mascarado.
pub fn outside(ui: &Ui, id: ComponentId, prop: &str, value: PropValue) -> PropValue {
    if !hides(ui, id, prop) {
        return value;
    }
    match value {
        PropValue::String(s) => PropValue::String(mask(&s)),
        PropValue::Null => PropValue::Null,
        _ => PropValue::String(String::new()),
    }
}

/// [`Ui::get_prop`] para quem leva a tela para fora (veja [`outside`]).
pub fn get_outside(ui: &Ui, id: ComponentId, prop: &str) -> crate::Result<PropValue> {
    ui.get_prop(id, prop).map(|v| outside(ui, id, prop, v))
}
