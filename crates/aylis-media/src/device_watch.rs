//! Quando conferir uma lista de aparelhos de som: o que o `AudioOutput` (as saídas) e o
//! `Microphone` (as entradas) têm em comum.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aylis_core::{ComponentId, EventCtx, Ui};

/// Quando conferir a lista depois do último aviso de aparelho, em segundos. O aparelho de som
/// aparece depois do aviso: o Windows publica o endpoint depois do `WM_DEVICECHANGE`, o
/// PipeWire depois do uevent, e o Bluetooth passa de 1 s; a conferência única de 0,5 s
/// perdia. A primeira coincide com o aviso juntado do núcleo
/// ([`DEVICES_SETTLE_MS`](aylis_core::system_state::DEVICES_SETTLE_MS)).
const RECHECKS: [f64; 3] = [0.5, 2.0, 5.0];

/// O ritmo das conferências: pelo aviso do sistema, onde há; sem ele, a cada 2 s.
#[derive(Default)]
pub(crate) struct DeviceWatch {
    busy: Arc<AtomicBool>,
    /// O sistema avisa os aparelhos ([`Ui::devices_notified`]): sem conferir de tempos em tempos.
    notified: bool,
    /// A próxima conferência da série depois do aviso (o índice em [`RECHECKS`]); `None`: fora
    /// da série.
    recheck: Option<usize>,
    /// O aviso recomeçou a série: o timer conta de novo a partir de agora.
    restart: bool,
}

impl DeviceWatch {
    /// Num sistema que já avisa os aparelhos.
    #[cfg(test)]
    pub(crate) fn notified() -> Self {
        Self { notified: true, ..Self::default() }
    }

    /// O aviso do sistema chegou (a rajada já juntada): (re)começa a série das conferências; a
    /// primeira é de quem chama, agora.
    pub(crate) fn notice(&mut self, ctx: &mut EventCtx<'_>) {
        // Quem recebe o aviso é porque o sistema avisa: sem a checagem de 2 s.
        self.notified = true;
        self.recheck = Some(1);
        self.restart = true;
        // Aqui o componente está fora do `Ui` (o `sync_timer` não o acharia): agenda depois.
        let id = ctx.id;
        ctx.ui.poster().post_to(id, move |ui| ui.sync_timer(id));
    }

    /// Depois de um aviso, a série de [`RECHECKS`]; fora dela, a cada 2 s só onde o sistema não
    /// avisa os aparelhos (parado não gasta).
    pub(crate) fn interval(&self) -> Option<f64> {
        match self.recheck {
            Some(step) => Some(RECHECKS[step] - RECHECKS[step - 1]),
            None => (!self.notified).then_some(2.0),
        }
    }

    pub(crate) fn take_restart(&mut self) -> bool {
        std::mem::take(&mut self.restart)
    }

    /// Uma volta do timer: passa para a próxima da série (depois da última, o timer para). Fora
    /// dela, vê se o sistema passou a avisar (a plataforma liga ao abrir), e aí o timer para.
    pub(crate) fn tick(&mut self, ctx: &mut EventCtx<'_>) {
        if let Some(step) = self.recheck {
            self.recheck = Some(step + 1).filter(|next| *next < RECHECKS.len());
        } else if ctx.ui.devices_notified() {
            self.notified = true;
            ctx.ui.sync_timer(ctx.id);
        }
    }

    /// Lê a lista numa thread (o sistema pode demorar a responder) e a entrega em `apply`, na
    /// thread da tela. Com uma leitura em andamento, nada.
    pub(crate) fn read<T: Send + 'static>(&self, ctx: &mut EventCtx<'_>, source: fn() -> Vec<T>, apply: fn(&mut Ui, ComponentId, Vec<T>)) {
        if ctx.ui.design_mode() {
            return;
        }
        // O aviso da troca do aparelho padrão, que só vem do sistema de som.
        ctx.ui.watch_sound_devices();
        if self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let (id, busy) = (ctx.id, self.busy.clone());
        let work = move || {
            let fresh = source();
            busy.store(false, Ordering::Release);
            fresh
        };
        // Nos testes, na hora (o relógio falso não espera a thread).
        #[cfg(test)]
        {
            let fresh = work();
            ctx.ui.poster().post_to(id, move |ui| apply(ui, id, fresh));
        }
        #[cfg(not(test))]
        ctx.ui.background(id, work, move |ui, fresh| apply(ui, id, fresh));
    }
}
