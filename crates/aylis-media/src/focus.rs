//! A vez do som (o "foco de áudio" do Android): o `MediaPlayer` e o `VideoPlayer` pedem a vez ao
//! tocar e devolvem ao parar, pausam quando outro app a toma (uma ligação, outra música) e quando
//! o fone sai, e voltam sozinhos só da pausa que o sistema fez por um tempo.
//!
//! Quem fala com o sistema é o `audio_focus` da plataforma (hoje o Android; no iPhone o próprio
//! sistema interrompe o app, e nos computadores todos tocam juntos). Os players do app dividem uma
//! vez só: ela é pedida pelo primeiro que toca e devolvida pelo último que para. O player sem som
//! (mudo, volume 0, vídeo sem áudio) não pede: uma tela de câmeras não para a música de ninguém.

use std::sync::Arc;

use aylis_core::platform::{AudioContent, AudioFocusEvent, AudioFocusSink};
use aylis_core::{ComponentId, EventArgs, Poster, PropEnum, PropValue, Ui};

use crate::session::Target;

/// O que aconteceu com o som do player (o `on_audio_focus_change`). O player já está como o
/// nome diz quando o evento chega: serve para acertar o botão da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioFocusChange {
    /// Outro app tomou a vez: pausado, e não volta sozinho.
    Lost,
    /// Outro app precisou da vez por um tempo (uma ligação, a voz do mapa): pausado até ela voltar.
    Paused,
    /// A vez voltou: tocando de novo.
    Resumed,
    /// O fone saiu: pausado, e não volta sozinho.
    Unplugged,
    /// O sistema não deu a vez (uma ligação em curso): não começou a tocar.
    Denied,
}

impl PropEnum for AudioFocusChange {
    const NAMES: &'static [&'static str] = &["lost", "paused", "resumed", "unplugged", "denied"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::Lost, Self::Paused, Self::Resumed, Self::Unplugged, Self::Denied].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// Um player que está com a vez.
struct Holder {
    player: ComponentId,
    /// Pausado pelo sistema por um tempo: volta a tocar com a vez.
    interrupted: bool,
}

#[derive(Default)]
struct Focus {
    holders: Vec<Holder>,
    /// O sistema deu a vez (falso também enquanto outro app a tem por um tempo).
    granted: bool,
    content: AudioContent,
    /// A pausa em curso é a do sistema: o player continua na lista.
    interrupting: bool,
}

/// Fica no player enquanto ele está com a vez: liberado tocando, ela é devolvida.
#[derive(Default)]
pub(crate) struct FocusHold(Option<(Poster, ComponentId)>);

impl Drop for FocusHold {
    fn drop(&mut self) {
        if let Some((poster, player)) = self.0.take() {
            poster.post(move |ui| left(ui, player));
        }
    }
}

fn fire(ui: &mut Ui, player: ComponentId, change: AudioFocusChange) {
    ui.fire(player, "on_audio_focus_change", &EventArgs::Value(PropValue::Enum(change.name().into())));
}

/// O player vai tocar: pede a vez ao sistema, se ainda não é do app. `Err`: o sistema não deu, e
/// o player não deve tocar.
pub(crate) fn before_play(ui: &mut Ui, player: ComponentId) -> Result<(), String> {
    if ui.services().audio_focus.is_none() {
        return Ok(());
    }
    let Some(content) = Target::of(ui, player).and_then(|t| t.focus_content(ui)) else {
        left(ui, player);
        return Ok(());
    };
    let f = ui.extension::<Focus>();
    if !(f.granted && f.content == content) {
        let poster = ui.poster();
        let sink: AudioFocusSink = Arc::new(move |event| poster.post(move |ui| changed(ui, event)));
        let granted = ui.services_mut().audio_focus.as_mut().is_some_and(|s| s.request(content, sink));
        let f = ui.extension::<Focus>();
        (f.granted, f.content) = (granted, content);
        if !granted {
            left(ui, player);
            fire(ui, player, AudioFocusChange::Denied);
            return Err(aylis_core::messages::t("outro app está usando o som agora"));
        }
    }
    let f = ui.extension::<Focus>();
    match f.holders.iter_mut().find(|h| h.player == player) {
        Some(h) => h.interrupted = false,
        None => f.holders.push(Holder { player, interrupted: false }),
    }
    let poster = ui.poster();
    if let Some(hold) = Target::of(ui, player).and_then(|t| t.focus_hold(ui)) {
        hold.0 = Some((poster, player));
    }
    Ok(())
}

/// O player parou (pausado, no fim, liberado): sai da lista, e o último devolve a vez.
pub(crate) fn left(ui: &mut Ui, player: ComponentId) {
    if ui.services().audio_focus.is_none() {
        return;
    }
    let f = ui.extension::<Focus>();
    if f.interrupting {
        return;
    }
    let before = f.holders.len();
    f.holders.retain(|h| h.player != player);
    if f.holders.len() == before {
        return;
    }
    if f.holders.is_empty() {
        f.granted = false;
        if let Some(s) = ui.services_mut().audio_focus.as_mut() {
            s.release();
        }
    }
    // Já fora da lista: o aviso da liberação não é mais preciso.
    if let Some(hold) = Target::of(ui, player).and_then(|t| t.focus_hold(ui)) {
        hold.0 = None;
    }
}

/// Confere o player depois de algo que pode ter mudado o som dele (o fim do arquivo, outro
/// `file`, o volume, o mudo, o `audio_focus`): quem ficou sem som devolve a vez, e quem passou a
/// ter som pede.
pub(crate) fn settle(ui: &mut Ui, player: ComponentId) {
    if ui.services().audio_focus.is_none() {
        return;
    }
    let holds = ui.extension::<Focus>().holders.iter().find(|h| h.player == player).map(|h| h.interrupted);
    let Some(t) = Target::of(ui, player) else { return left(ui, player) };
    let playing = t.playing(ui) || t.will_play(ui);
    let audible = t.focus_content(ui).is_some();
    match holds {
        // Pausado pelo sistema: espera a vez voltar, salvo sem som.
        Some(true) if !audible => left(ui, player),
        Some(false) if !playing || !audible => left(ui, player),
        None if audible && t.playing(ui) => {
            if before_play(ui, player).is_err() {
                t.pause(ui);
            }
        }
        _ => {}
    }
}

/// O `property_changed` dos players: `name` mudou, e a vez pode mudar com ele.
pub(crate) fn property_changed(ui: &mut Ui, player: ComponentId, name: &str) {
    if matches!(name, "volume" | "muted" | "audio_focus" | "file") && ui.services().audio_focus.is_some() {
        ui.poster().post(move |ui| settle(ui, player));
    }
}

/// O sistema avisou (já na thread da tela).
fn changed(ui: &mut Ui, event: AudioFocusEvent) {
    let players: Vec<(ComponentId, bool)> = ui.extension::<Focus>().holders.iter().map(|h| (h.player, h.interrupted)).collect();
    match event {
        AudioFocusEvent::Gained => {
            ui.extension::<Focus>().granted = !players.is_empty();
            for (id, _) in players.into_iter().filter(|(_, interrupted)| *interrupted) {
                if Target::of(ui, id).is_some_and(|t| t.play(ui).is_ok()) {
                    fire(ui, id, AudioFocusChange::Resumed);
                }
            }
        }
        AudioFocusEvent::LostForNow => {
            ui.extension::<Focus>().granted = false;
            for (id, _) in players.into_iter().filter(|(_, interrupted)| !*interrupted) {
                let Some(t) = Target::of(ui, id) else { continue };
                let f = ui.extension::<Focus>();
                f.interrupting = true;
                if let Some(h) = f.holders.iter_mut().find(|h| h.player == id) {
                    h.interrupted = true;
                }
                t.pause(ui);
                ui.extension::<Focus>().interrupting = false;
                fire(ui, id, AudioFocusChange::Paused);
            }
        }
        AudioFocusEvent::Lost | AudioFocusEvent::Unplugged => {
            let change = if event == AudioFocusEvent::Lost { AudioFocusChange::Lost } else { AudioFocusChange::Unplugged };
            for (id, _) in players {
                if let Some(t) = Target::of(ui, id) {
                    t.pause(ui);
                }
                left(ui, id);
                fire(ui, id, change);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Com um sistema de mentira e players sem saída de som: valem em qualquer máquina.

    use std::cell::RefCell;
    use std::rc::Rc;

    use aylis_core::platform::AudioFocusService;

    use super::*;
    use crate::{MediaPlayer, VideoPlayer};

    #[derive(Default)]
    struct System {
        calls: Vec<String>,
        sink: Option<AudioFocusSink>,
        refuse: bool,
    }

    struct Fake(Rc<RefCell<System>>);

    impl AudioFocusService for Fake {
        fn request(&mut self, content: AudioContent, events: AudioFocusSink) -> bool {
            let mut s = self.0.borrow_mut();
            s.calls.push(format!("pede {}", content.name()));
            s.sink = Some(events);
            !s.refuse
        }
        fn release(&mut self) {
            self.0.borrow_mut().calls.push("devolve".into());
        }
    }

    struct Bench {
        ui: Ui,
        system: Rc<RefCell<System>>,
        events: Rc<RefCell<Vec<String>>>,
    }

    impl Bench {
        /// Um player por nome, todos tocando.
        fn new(players: &[&str]) -> (Self, Vec<ComponentId>) {
            let mut ui = Ui::new();
            let root = ui.add_root(VideoPlayer::default());
            let system = Rc::new(RefCell::new(System::default()));
            ui.services_mut().audio_focus = Some(Box::new(Fake(system.clone())));
            let mut b = Bench { ui, system, events: Rc::default() };
            let mut ids = Vec::new();
            for name in players {
                let id = b.ui.add(MediaPlayer::silent(name), root);
                let (events, name) = (b.events.clone(), name.to_string());
                b.ui.on(id, "on_audio_focus_change", move |ui, sender, args| {
                    let EventArgs::Value(PropValue::Enum(change)) = args else { panic!("{args:?}") };
                    let state = if MediaPlayer::is_playing(ui, sender) { "tocando" } else { "parado" };
                    events.borrow_mut().push(format!("{name}: {change}, {state}"));
                });
                MediaPlayer::play(&mut b.ui, id).unwrap();
                ids.push(id);
            }
            (b, ids)
        }

        fn tell(&mut self, event: AudioFocusEvent) {
            let sink = self.system.borrow().sink.clone().unwrap();
            sink(event);
            self.ui.process_posted();
        }

        fn calls(&self) -> Vec<String> {
            std::mem::take(&mut self.system.borrow_mut().calls)
        }

        fn events(&self) -> Vec<String> {
            std::mem::take(&mut self.events.borrow_mut())
        }
    }

    #[test]
    fn a_short_loss_pauses_and_comes_back() {
        let (mut b, p) = Bench::new(&["a", "b"]);
        let (a, c) = (p[0], p[1]);
        assert_eq!(b.calls(), ["pede music"], "uma vez só para os dois");
        b.tell(AudioFocusEvent::LostForNow);
        assert_eq!(b.events(), ["a: paused, parado", "b: paused, parado"]);
        assert!(b.calls().is_empty(), "a vez vai voltar: não devolve");
        // A pessoa pausou o segundo enquanto a ligação durava: ele não volta.
        MediaPlayer::pause(&mut b.ui, c);
        b.tell(AudioFocusEvent::Gained);
        assert_eq!(b.events(), ["a: resumed, tocando"]);
        assert!(!MediaPlayer::is_playing(&b.ui, c));
        assert!(b.calls().is_empty());
        MediaPlayer::pause(&mut b.ui, a);
        assert_eq!(b.calls(), ["devolve"]);
    }

    #[test]
    fn a_loss_and_the_unplugged_headphone_pause_for_good() {
        let (mut b, p) = Bench::new(&["a"]);
        for (event, said) in [(AudioFocusEvent::Lost, "a: lost, parado"), (AudioFocusEvent::Unplugged, "a: unplugged, parado")] {
            b.calls();
            b.tell(event);
            assert_eq!((b.events(), b.calls()), (vec![said.to_string()], vec!["devolve".to_string()]));
            b.tell(AudioFocusEvent::Gained);
            assert!(!MediaPlayer::is_playing(&b.ui, p[0]) && b.events().is_empty(), "não volta sozinho");
            MediaPlayer::play(&mut b.ui, p[0]).unwrap();
            assert_eq!(b.calls(), ["pede music"]);
        }
        // O fone que saiu durante uma ligação: o som não volta pelo alto-falante.
        b.tell(AudioFocusEvent::LostForNow);
        b.tell(AudioFocusEvent::Unplugged);
        b.tell(AudioFocusEvent::Gained);
        assert_eq!(b.events(), ["a: paused, parado", "a: unplugged, parado"]);
    }

    #[test]
    fn a_refused_request_does_not_play() {
        let (mut b, p) = Bench::new(&["a"]);
        MediaPlayer::pause(&mut b.ui, p[0]);
        b.system.borrow_mut().refuse = true;
        assert!(MediaPlayer::play(&mut b.ui, p[0]).is_err());
        assert_eq!(b.events(), ["a: denied, parado"]);
        // Com o app cuidando do som, toca sem pedir.
        b.calls();
        b.ui.set_prop(p[0], "audio_focus", false).unwrap();
        MediaPlayer::play(&mut b.ui, p[0]).unwrap();
        assert!(MediaPlayer::is_playing(&b.ui, p[0]) && b.calls().is_empty());
    }

    #[test]
    fn a_silent_or_freed_player_gives_the_turn_back() {
        let (mut b, p) = Bench::new(&["a"]);
        b.calls();
        b.ui.set_prop(p[0], "volume", 0.0).unwrap();
        b.ui.process_posted();
        assert_eq!(b.calls(), ["devolve"], "sem som, a música do outro app pode tocar");
        assert!(MediaPlayer::is_playing(&b.ui, p[0]));
        b.ui.set_prop(p[0], "audio_content", PropValue::Enum("message".into())).unwrap();
        b.ui.set_prop(p[0], "volume", 0.01).unwrap();
        b.ui.process_posted();
        assert_eq!(b.calls(), ["pede message"]);
        b.ui.free(p[0]);
        b.ui.process_posted();
        assert_eq!(b.calls(), ["devolve"]);
    }
}
