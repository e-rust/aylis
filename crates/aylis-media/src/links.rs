//! Quem acompanha os players (as `Playlist`, `MediaSession`, `AudioSpectrum` e `MediaInfo`): a
//! lista guardada no `Ui`, para que cada `play`, `pause` e `seek` não percorra a árvore inteira
//! (com 20 mil componentes, o `seek` levava 1,3 ms; o arraste do `SeekBar` busca a cada passo).
//!
//! A lista nasce na primeira consulta (uma passada só pela árvore) e cresce quando a ligação
//! muda (o `player` ou o `source` pelo nome, o form carregado, o protocolo). Os liberados saem
//! na consulta seguinte.

use aylis_core::{ComponentId, Ui};

use crate::{AudioSpectrum, MediaInfo, MediaSession, Playlist};

#[derive(Default)]
struct MediaLinks(Option<Vec<ComponentId>>);

fn follows_players(ui: &Ui, id: ComponentId) -> bool {
    ui.get::<Playlist>(id).is_some() || ui.get::<MediaSession>(id).is_some() || ui.get::<AudioSpectrum>(id).is_some() || ui.get::<MediaInfo>(id).is_some()
}

/// `id` passou a acompanhar um player (a ligação mudou pelo nome).
pub(crate) fn link(ui: &mut Ui, id: ComponentId) {
    if let Some(list) = &mut ui.extension::<MediaLinks>().0 {
        if !list.contains(&id) {
            list.push(id);
        }
    }
}

/// Os componentes do tipo `T` que acompanham algum player, vivos, para a busca de quem segue
/// um player em particular.
pub(crate) fn followers<T: aylis_core::Component + 'static>(ui: &mut Ui) -> Vec<ComponentId> {
    if ui.extension_ref::<MediaLinks>().is_none_or(|l| l.0.is_none()) {
        let all: Vec<ComponentId> = ui.components().filter(|&c| follows_players(ui, c)).collect();
        ui.extension::<MediaLinks>().0 = Some(all);
    }
    let list = ui.extension_ref::<MediaLinks>().and_then(|l| l.0.clone()).unwrap_or_default();
    let alive: Vec<ComponentId> = list.iter().copied().filter(|&c| ui.contains(c)).collect();
    if alive.len() != list.len() {
        ui.extension::<MediaLinks>().0 = Some(alive.clone());
    }
    alive.into_iter().filter(|&c| ui.get::<T>(c).is_some()).collect()
}
