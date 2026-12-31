//! macOS e iOS: os controles de mídia do sistema para o `MediaSession` (a Central de Controle, a
//! tela bloqueada, os fones, as teclas de mídia), pelo `MPNowPlayingInfoCenter` (o que toca) e o
//! `MPRemoteCommandCenter` (os botões). No iPhone, os controles só aparecem com o som do app
//! tocando na categoria de reprodução, que o [`start`](MediaSessionService::start) põe; com o app
//! em segundo plano, o som só continua com o `audio` no `UIBackgroundModes`, que a publicação
//! declara quando um form usa o componente.

use aylis_core::ComponentId;
use aylis_core::platform::{MediaCommand, MediaCommandSink, MediaSessionService, NowPlaying};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, msg_send_id};
use objc2_foundation::{NSSize, NSString};

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

#[link(name = "MediaPlayer", kind = "framework")]
unsafe extern "C" {
    static MPMediaItemPropertyTitle: Object;
    static MPMediaItemPropertyArtist: Object;
    static MPMediaItemPropertyAlbumTitle: Object;
    static MPMediaItemPropertyPlaybackDuration: Object;
    static MPMediaItemPropertyArtwork: Object;
    static MPNowPlayingInfoPropertyElapsedPlaybackTime: Object;
    static MPNowPlayingInfoPropertyPlaybackRate: Object;
}

#[cfg(target_os = "ios")]
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVAudioSessionCategoryPlayback: Object;
    static AVAudioSessionCategoryPlayAndRecord: Object;
}

/// Um comando do centro ligado por nós: o nome do `MPRemoteCommand` e o que tirar no fim.
struct Target {
    command: &'static str,
    token: Retained<AnyObject>,
}

/// Os controles de mídia do app.
#[derive(Default)]
pub(crate) struct AppleMediaSession {
    targets: Vec<Target>,
    /// A capa já convertida, com os bytes dela (a posição muda a cada segundo, a capa não).
    artwork: Option<(Vec<u8>, Retained<AnyObject>)>,
}

/// O comando do centro pelo nome.
///
/// # Safety
/// Na thread da tela.
unsafe fn command(name: &str) -> Object {
    // SAFETY: o centro é um só, do sistema, e as propriedades existem desde o iOS 7.1 e o macOS
    // 10.12.2.
    unsafe {
        let center: Object = msg_send![class!(MPRemoteCommandCenter), sharedCommandCenter];
        match name {
            "play" => msg_send![center, playCommand],
            "pause" => msg_send![center, pauseCommand],
            "toggle" => msg_send![center, togglePlayPauseCommand],
            "stop" => msg_send![center, stopCommand],
            "next" => msg_send![center, nextTrackCommand],
            "previous" => msg_send![center, previousTrackCommand],
            _ => msg_send![center, changePlaybackPositionCommand],
        }
    }
}

/// A imagem da capa como `MPMediaItemArtwork`; `None` se os bytes não são uma imagem.
///
/// # Safety
/// Na thread da tela.
unsafe fn artwork(bytes: &[u8]) -> Option<Retained<AnyObject>> {
    // SAFETY: o `NSData` copia os bytes; a imagem e a capa são nossas (`msg_send_id!`), e o bloco,
    // que o sistema copia, segura a imagem.
    unsafe {
        let data: Object = msg_send![class!(NSData), dataWithBytes: bytes.as_ptr().cast::<std::ffi::c_void>(), length: bytes.len()];
        #[cfg(target_os = "macos")]
        let image: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(NSImage), alloc], initWithData: data];
        #[cfg(target_os = "ios")]
        let image: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(UIImage), alloc], initWithData: data];
        let image = image?;
        let size: NSSize = msg_send![&*image, size];
        let give = RcBlock::new(move |_asked: NSSize| -> Object { Retained::as_ptr(&image).cast_mut() });
        msg_send_id![msg_send_id![class!(MPMediaItemArtwork), alloc], initWithBoundsSize: size, requestHandler: &*give]
    }
}

impl AppleMediaSession {
    /// Liga um comando do centro a `make` (o evento vira o comando do app).
    fn listen(&mut self, name: &'static str, sink: &MediaCommandSink, make: fn(Object) -> MediaCommand) {
        let sink = sink.clone();
        let block = RcBlock::new(move |event: Object| -> isize {
            sink(make(event));
            // `MPRemoteCommandHandlerStatusSuccess`.
            0
        });
        // SAFETY: na thread da tela; o centro copia o bloco e devolve a marca dele, que fica
        // guardada para tirá-lo depois.
        let token: Option<Retained<AnyObject>> = unsafe { msg_send_id![command(name), addTargetWithHandler: &*block] };
        if let Some(token) = token {
            self.targets.push(Target { command: name, token });
        }
    }
}

/// A posição pedida pelo `MPChangePlaybackPositionCommandEvent`.
fn seek(event: Object) -> MediaCommand {
    // SAFETY: o evento do comando de posição, vivo durante o aviso.
    MediaCommand::Seek(if event.is_null() { 0.0 } else { unsafe { msg_send![event, positionTime] } })
}

/// O som do app na categoria de reprodução: sem ela, o iPhone não mostra os controles. Um app que
/// já grava (a categoria com microfone) fica como está.
#[cfg(target_os = "ios")]
fn playback_category() {
    // SAFETY: a sessão de som é uma só, do sistema; os erros são ignorados (ponteiro nulo aceito).
    unsafe {
        let session: Object = msg_send![class!(AVAudioSession), sharedInstance];
        let current: Object = msg_send![session, category];
        let records: bool = if current.is_null() { false } else { msg_send![current, isEqualToString: AVAudioSessionCategoryPlayAndRecord] };
        if !records {
            let _: bool = msg_send![session, setCategory: AVAudioSessionCategoryPlayback, error: std::ptr::null_mut::<Object>()];
        }
        let _: bool = msg_send![session, setActive: true, error: std::ptr::null_mut::<Object>()];
    }
}

impl MediaSessionService for AppleMediaSession {
    fn start(&mut self, _owner: Option<ComponentId>, commands: MediaCommandSink) -> Result<(), String> {
        self.stop();
        #[cfg(target_os = "ios")]
        playback_category();
        self.listen("play", &commands, |_| MediaCommand::Play);
        self.listen("pause", &commands, |_| MediaCommand::Pause);
        self.listen("toggle", &commands, |_| MediaCommand::Toggle);
        self.listen("stop", &commands, |_| MediaCommand::Stop);
        self.listen("next", &commands, |_| MediaCommand::Next);
        self.listen("previous", &commands, |_| MediaCommand::Previous);
        self.listen("seek", &commands, seek);
        Ok(())
    }

    fn update(&mut self, now: &NowPlaying) {
        match &now.cover {
            Some(bytes) if self.artwork.as_ref().is_none_or(|(b, _)| b != bytes) => {
                // SAFETY: na thread da tela.
                self.artwork = unsafe { artwork(bytes) }.map(|a| (bytes.clone(), a));
            }
            None => self.artwork = None,
            _ => {}
        }
        // SAFETY: na thread da tela; o dicionário é do `autorelease` do laço, as chaves são
        // constantes do sistema e os valores, objetos vivos durante a chamada.
        unsafe {
            let info: Object = msg_send![class!(NSMutableDictionary), dictionary];
            let text = |key: Object, value: &str| {
                if !value.is_empty() {
                    let value = NSString::from_str(value);
                    let _: () = msg_send![info, setObject: &*value, forKey: key];
                }
            };
            let number = |key: Object, value: f64| {
                let value: Object = msg_send![class!(NSNumber), numberWithDouble: value];
                let _: () = msg_send![info, setObject: value, forKey: key];
            };
            text(MPMediaItemPropertyTitle, &now.title);
            text(MPMediaItemPropertyArtist, &now.artist);
            text(MPMediaItemPropertyAlbumTitle, &now.album);
            if now.duration > 0.0 {
                number(MPMediaItemPropertyPlaybackDuration, now.duration);
            }
            number(MPNowPlayingInfoPropertyElapsedPlaybackTime, now.position.max(0.0));
            number(MPNowPlayingInfoPropertyPlaybackRate, if now.playing { 1.0 } else { 0.0 });
            if let Some((_, art)) = &self.artwork {
                let _: () = msg_send![info, setObject: &**art, forKey: MPMediaItemPropertyArtwork];
            }
            let center: Object = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
            let _: () = msg_send![center, setNowPlayingInfo: info];
            // No macOS, o estado não sai do som que toca: 1 tocando, 2 em pausa.
            #[cfg(target_os = "macos")]
            let _: () = msg_send![center, setPlaybackState: if now.playing { 1usize } else { 2usize }];
            for (name, on) in [("next", now.can_next), ("previous", now.can_previous), ("seek", now.duration > 0.0)] {
                let _: () = msg_send![command(name), setEnabled: on];
            }
        }
    }

    fn stop(&mut self) {
        // SAFETY: na thread da tela; cada marca é a que o próprio comando devolveu.
        unsafe {
            for target in self.targets.drain(..) {
                let _: () = msg_send![command(target.command), removeTarget: &*target.token];
            }
            let center: Object = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
            let _: () = msg_send![center, setNowPlayingInfo: NIL];
            #[cfg(target_os = "macos")]
            let _: () = msg_send![center, setPlaybackState: 3usize];
        }
        self.artwork = None;
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// O sistema devolve o que o app disse que toca, os botões seguem o `can_next` e, parado, não
    /// sobra nada (o centro do processo, sem janela).
    #[test]
    fn the_system_knows_what_is_playing() {
        let mut session = AppleMediaSession::default();
        session.start(None, std::sync::Arc::new(|_| {})).unwrap();
        assert_eq!(session.targets.len(), 7);
        let cover = include_bytes!("../examples/data/play.png").to_vec();
        let now = NowPlaying { title: "Canção".into(), artist: "Ana".into(), duration: 180.0, position: 12.5, playing: true, can_next: true, cover: Some(cover), ..Default::default() };
        session.update(&now);
        assert!(session.artwork.is_some());
        // SAFETY: o centro e o dicionário dele, lidos na mesma thread do teste.
        unsafe {
            let center: Object = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
            let info: Object = msg_send![center, nowPlayingInfo];
            let title: Object = msg_send![info, objectForKey: MPMediaItemPropertyTitle];
            let same: bool = msg_send![title, isEqualToString: &*NSString::from_str("Canção")];
            assert!(same);
            let elapsed: Object = msg_send![info, objectForKey: MPNowPlayingInfoPropertyElapsedPlaybackTime];
            let elapsed: f64 = msg_send![elapsed, doubleValue];
            assert_eq!(elapsed, 12.5);
            let album: Object = msg_send![info, objectForKey: MPMediaItemPropertyAlbumTitle];
            assert!(album.is_null(), "vazio fica de fora");
            let (next, previous): (bool, bool) = (msg_send![command("next"), isEnabled], msg_send![command("previous"), isEnabled]);
            assert!(next && !previous);
            session.stop();
            let info: Object = msg_send![center, nowPlayingInfo];
            let left: usize = if info.is_null() { 0 } else { msg_send![info, count] };
            assert_eq!(left, 0);
        }
    }
}
