//! O que um renomear troca no resto do projeto: as ocorrências no código do usuário e nos outros
//! forms. A IDE pergunta ao servidor de linguagem ou mostra a prévia; o `aylis-tool mcp` troca nos
//! forms e devolve as do código para o agente.

use std::path::PathBuf;

use aylis_controls::search::SearchOptions;
use aylis_project::Project;

use crate::search::{FormHit, Results, TextHit};

/// O que foi renomeado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renamed {
    Component,
    Form,
    Handler,
}

/// A busca da troca: a palavra inteira; no form, sem diferenciar a maiúscula e preservando
/// a do achado (`frmX` e `FrmX`).
pub fn options(kind: Renamed, old: &str) -> SearchOptions {
    let form = kind == Renamed::Form;
    SearchOptions { query: old.to_string(), case: !form, whole: true, regex: false, preserve_case: form }
}

/// O que trocar no projeto ao renomear `old` (no form `form`, que já está certo na memória):
/// as ocorrências no código do usuário e nos outros forms.
pub fn plan(project: &Project, form: &str, kind: Renamed, old: &str) -> Result<Results, String> {
    let options = options(kind, old);
    let forms: Vec<(String, PathBuf)> = project.forms.iter().map(|f| (f.name.clone(), project.file(&f.file))).collect();
    let form_files: Vec<PathBuf> = forms.iter().map(|(_, f)| f.clone()).collect();
    let code = crate::search::files(&project.dir(), "", "*.json", &form_files);
    let mut results = crate::search::search(&options, &code, &forms)?;
    // O código gerado pela IDE se refaz com o nome novo.
    results.text.retain(|h: &TextHit| !h.file.components().any(|c| c.as_os_str() == "generated"));
    // O form renomeado já está certo na memória (as referências dele são pelo componente);
    // de um handler, valem também os outros eventos dele, só que apenas os eventos.
    results.forms.retain(|h: &FormHit| match kind {
        Renamed::Handler => is_event(&h.property) && h.value == old,
        _ => h.form != form && h.property != "name" && !h.property.starts_with("on_") && !h.property.starts_with("before_") && !h.property.starts_with("after_"),
    });
    Ok(results)
}

fn is_event(property: &str) -> bool {
    property.starts_with("on_") || property.starts_with("before_") || property.starts_with("after_")
}

/// Os símbolos que o renomear troca no código: o nome; no form, também o tipo dele
/// (`frmX` → `FrmX`, o nome da classe gerada).
pub fn symbols(kind: Renamed, old: &str, new: &str) -> Vec<(String, String)> {
    let mut list = vec![(old.to_string(), new.to_string())];
    if kind == Renamed::Form {
        let (a, b) = (aylis_project::bindings::form_struct(old), aylis_project::bindings::form_struct(new));
        if a != old {
            list.insert(0, (a, b));
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_rename_keeps_the_capital_of_the_type_name() {
        let o = options(Renamed::Form, "frmClientes");
        let text = "impl FrmClientes { fn x() { frmClientes::abrir(); frmClientesX(); } }";
        let found = o.find_all(text).unwrap();
        assert_eq!(found.len(), 2, "a palavra inteira, das duas caixas");
        let (out, n) = o.replace_all(text, "frmPessoas").unwrap();
        assert_eq!(n, 2);
        assert_eq!(out, "impl FrmPessoas { fn x() { frmPessoas::abrir(); frmClientesX(); } }");
        assert_eq!(symbols(Renamed::Form, "frmClientes", "frmPessoas"), [("FrmClientes".to_string(), "FrmPessoas".to_string()), ("frmClientes".to_string(), "frmPessoas".to_string())], "o form: o tipo e o nome, pelo servidor");
        assert_eq!(symbols(Renamed::Component, "edtNome", "edtCliente").len(), 1);
        let c = options(Renamed::Component, "edtNome");
        assert_eq!(c.find_all("self.edtNome; self.EdtNome; edtNomeX").unwrap().len(), 1, "componente: a caixa vale");
    }
}
