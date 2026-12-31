//! O aviso de que há um Rust mais novo (pedido do autor de 31/12): a faixa embaixo da barra de
//! ferramentas, com "Atualizar o Rust…". Só roda depois do sim do usuário, porque vale para todos os
//! projetos da máquina.
//!
//! Ao abrir, a IDE confere sem rede se o Rust serve para o Aylis; se há um mais novo, na consulta do dia
//! das versões do Aylis ([`crate::updates`]), que tem a opção de desligar.

use std::cell::{Cell, RefCell};

use aylis_controls::Panel;
use aylis_core::{Align, ComponentId, Ui};
use aylis_tools::rust_update::{RustUpdate, text};

use crate::app::Ids;
use crate::state::Shared;
use crate::widgets::{label, tool};

#[derive(Clone, Copy)]
struct Banner {
    panel: ComponentId,
    text: ComponentId,
    update: ComponentId,
}

thread_local! {
    static BANNER: Cell<Option<Banner>> = const { Cell::new(None) };
    /// O que a faixa oferece.
    static OFFER: Cell<Option<RustUpdate>> = const { Cell::new(None) };
    /// A versão que o ✕ dispensou (não volta até abrir a IDE de novo).
    static DISMISSED: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Monta a faixa (escondida). O botão é ligado no [`connect`], com a IDE montada.
pub fn build_banner(ui: &mut Ui, form: ComponentId) {
    let panel = ui.add(Panel::new(0.0, 38.0), form);
    ui.control_mut(panel).unwrap().set_align(Align::Top).set_padding([12.0, 4.0, 8.0, 4.0]).set_visible(false);
    let close = tool(ui, panel, "✕", 32.0, "flat");
    ui.control_mut(close).unwrap().set_align(Align::Right).set_margins([4.0, 0.0, 0.0, 0.0]);
    let _ = ui.set_prop(close, "hint", "Dispensar o aviso (volta quando a IDE abrir de novo)");
    let update = tool(ui, panel, "Atualizar o Rust…", 150.0, "");
    ui.control_mut(update).unwrap().set_align(Align::Right).set_margins([8.0, 0.0, 0.0, 0.0]);
    let text = label(ui, panel, "", Align::Client, 0.0);
    let _ = ui.set_prop(text, "style", "warning");
    ui.on_click(close, |ui, _| {
        if let Some(offer) = OFFER.with(Cell::get) {
            DISMISSED.with(|d| *d.borrow_mut() = self::text(offer.latest));
        }
        hide(ui);
    });
    BANNER.with(|b| b.set(Some(Banner { panel, text, update })));
}

/// Liga o botão da faixa.
pub fn connect(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(banner) = BANNER.with(Cell::get) else { return };
    let (state, ids) = (state.clone(), *ids);
    ui.on_click(banner.update, move |ui, _| ask(ui, &state, &ids));
}

/// Pergunta e, com o sim, atualiza (o andamento sai nas mensagens).
fn ask(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(offer) = OFFER.with(Cell::get) else { return };
    if state.borrow().job.is_some() {
        aylis_controls::toast(ui, &ui.tr("Pare o programa ou a compilação em andamento antes de atualizar o Rust (Ctrl+F2)."));
        return;
    }
    let fix = aylis_tools::rust_update::fix();
    if let Some(name) = &fix.fetch
        && !crate::toolpacksview::ensure_source(ui, state, ids, std::slice::from_ref(name))
    {
        return;
    }
    let question = format!(
        "Atualizar o Rust da versão {} para a {}?\n\nVale para todos os projetos deste computador, e a primeira compilação de cada um depois disso demora mais. Não compile nada até terminar.\n\nComando:\n{}",
        text(offer.installed),
        text(offer.latest),
        fix.command_line()
    );
    let state2 = state.clone();
    crate::actions::confirm(ui, state, ids, &question, move |ui| {
        // A verificação de ambiente ainda roda (logo depois de abrir): o aviso continua à vista.
        if state2.borrow().env_job.is_some() {
            aylis_controls::toast(ui, &ui.tr("Já há um trabalho em andamento (Parar: Ctrl+F2)"));
            return;
        }
        hide(ui);
        crate::jobs::apply_fix(&state2, fix);
    });
}

/// A IDE abriu: numa thread e sem rede, confere se o Rust serve para o Aylis.
pub fn start(ui: &mut Ui) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let poster = ui.poster();
        std::thread::spawn(move || {
            if let Some(update) = aylis_tools::rust_update::check(false) {
                poster.post(move |ui| finish(ui, Some(update), false));
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = ui;
}

/// O resultado da conferência, na thread da interface: mostra a faixa se há o que atualizar. A que o ✕
/// dispensou só volta pelo menu (`manual`).
pub fn finish(ui: &mut Ui, update: Option<RustUpdate>, manual: bool) {
    let (Some(update), Some(banner)) = (update, BANNER.with(Cell::get)) else { return };
    let (installed, latest) = (text(update.installed), text(update.latest));
    if !manual && DISMISSED.with(|d| *d.borrow() == latest) {
        return;
    }
    let message = if update.required {
        format!("O Rust instalado ({installed}) é antigo para esta versão do Aylis: atualize para o {latest}.")
    } else {
        format!("Há um Rust mais novo: o {latest} (o instalado é o {installed}).")
    };
    OFFER.with(|o| o.set(Some(update)));
    let _ = ui.set_prop(banner.text, "text", message);
    if let Some(c) = ui.control_mut(banner.panel) {
        c.set_visible(true);
    }
    crate::lang::translate(ui);
}

fn hide(ui: &mut Ui) {
    if let Some(c) = BANNER.with(Cell::get).and_then(|b| ui.control_mut(b.panel)) {
        c.set_visible(false);
    }
}

/// A faixa está à vista (para os testes).
pub fn banner_visible(ui: &Ui) -> bool {
    BANNER.with(Cell::get).and_then(|b| ui.control(b.panel)).is_some_and(|c| c.visible())
}

/// O botão da faixa (para os testes).
pub fn update_button() -> Option<ComponentId> {
    BANNER.with(Cell::get).map(|b| b.update)
}
