//! Android: os controles de mídia do sistema para o `MediaSession`, pela `AylisActivity`
//! (`android.media.session.MediaSession` e a notificação de mídia): o player da tela bloqueada
//! e das configurações rápidas, os botões do fone e do Bluetooth. Os comandos voltam pelo
//! `nativeMediaCommand`. Sem a `AylisActivity`, o serviço não é instalado e o componente não
//! liga.

use std::sync::Mutex;

use aylis_core::ComponentId;
use aylis_core::platform::{AudioContent, AudioFocusEvent, AudioFocusService, AudioFocusSink, MediaCommand, MediaCommandSink, MediaSessionService, NowPlaying};
use jni::objects::{JClass, JObject, JValue};
use jni::sys::{jint, jlong};
use jni::{JNIEnv, NativeMethod};

use crate::android_jni::with_env;

/// Quem recebe os comandos da sessão aberta (a thread da tela do Java chama).
static SINK: Mutex<Option<MediaCommandSink>> = Mutex::new(None);

/// As funções nativas da `AylisActivity` para a sessão de mídia.
pub(crate) fn natives() -> Vec<NativeMethod> {
    vec![
        NativeMethod { name: "nativeMediaCommand".into(), sig: "(IJ)V".into(), fn_ptr: native_media_command as *mut _ },
        NativeMethod { name: "nativeAudioFocus".into(), sig: "(I)V".into(), fn_ptr: native_audio_focus as *mut _ },
    ]
}

/// Quem recebe os avisos da vez do som.
static FOCUS: Mutex<Option<AudioFocusSink>> = Mutex::new(None);

extern "system" fn native_audio_focus(_env: JNIEnv, _class: JClass, code: jint) {
    let event = match code {
        0 => AudioFocusEvent::Gained,
        1 => AudioFocusEvent::Lost,
        2 => AudioFocusEvent::LostForNow,
        3 => AudioFocusEvent::Unplugged,
        _ => return,
    };
    let sink = FOCUS.lock().ok().and_then(|s| s.clone());
    if let Some(sink) = sink {
        sink(event);
    }
}

/// A vez do som pelo `AudioManager` (a `AylisActivity.audioFocus`), e o aviso do fone que saiu.
pub(crate) struct AndroidAudioFocus;

impl AudioFocusService for AndroidAudioFocus {
    fn request(&mut self, content: AudioContent, events: AudioFocusSink) -> bool {
        if let Ok(mut s) = FOCUS.lock() {
            *s = Some(events);
        }
        // Sem resposta do Java (uma `AylisActivity` antiga), toca como antes.
        with_env(|env, a| env.call_method(a, "audioFocus", "(I)Z", &[JValue::Int(content as i32)])?.z()).unwrap_or(true)
    }

    fn release(&mut self) {
        if let Ok(mut s) = FOCUS.lock() {
            *s = None;
        }
        with_env(|env, a| env.call_method(a, "audioFocusRelease", "()V", &[]).map(|_| ()));
    }
}

/// O comando que o Java manda: o código (veja [`command_of`]) e, no `seek`, a posição em ms.
fn command_of(code: i32, position_ms: i64) -> Option<MediaCommand> {
    Some(match code {
        0 => MediaCommand::Play,
        1 => MediaCommand::Pause,
        2 => MediaCommand::Toggle,
        3 => MediaCommand::Stop,
        4 => MediaCommand::Next,
        5 => MediaCommand::Previous,
        6 => MediaCommand::Seek(position_ms.max(0) as f64 / 1000.0),
        _ => return None,
    })
}

extern "system" fn native_media_command(_env: JNIEnv, _class: JClass, code: jint, position_ms: jlong) {
    let Some(cmd) = command_of(code, position_ms) else { return };
    let sink = SINK.lock().ok().and_then(|s| s.clone());
    if let Some(sink) = sink {
        sink(cmd);
    }
}

/// Segundos para milissegundos (o que o `MediaMetadata` e o `PlaybackState` usam).
fn ms(seconds: f64) -> i64 {
    (seconds.max(0.0) * 1000.0).round() as i64
}

/// O que vai na notificação (muda pouco); a posição e o estado vão à parte, a cada mudança.
#[derive(Clone, PartialEq)]
struct Metadata {
    title: String,
    artist: String,
    album: String,
    duration: i64,
    cover: Option<Vec<u8>>,
}

#[derive(Default)]
pub(crate) struct AndroidMediaSession {
    started: bool,
    /// O que foi mandado por último: a mesma capa e o mesmo título não atravessam o JNI de novo
    /// a cada posição nova.
    metadata: Option<Metadata>,
    state: Option<(bool, i64, bool, bool)>,
}

impl MediaSessionService for AndroidMediaSession {
    fn start(&mut self, _owner: Option<ComponentId>, commands: MediaCommandSink) -> Result<(), String> {
        if let Ok(mut s) = SINK.lock() {
            *s = Some(commands);
        }
        with_env(|env, a| env.call_method(a, "mediaStart", "()V", &[]).map(|_| ())).ok_or("a AylisActivity não respondeu")?;
        self.started = true;
        self.metadata = None;
        self.state = None;
        Ok(())
    }

    fn update(&mut self, now: &NowPlaying) {
        if !self.started {
            return;
        }
        let meta = Metadata { title: now.title.clone(), artist: now.artist.clone(), album: now.album.clone(), duration: ms(now.duration), cover: now.cover.clone() };
        if self.metadata.as_ref() != Some(&meta) {
            let cover_changed = self.metadata.as_ref().is_none_or(|m| m.cover != meta.cover);
            let sent = with_env(|env, a| {
                let (title, artist, album) = (env.new_string(&meta.title)?, env.new_string(&meta.artist)?, env.new_string(&meta.album)?);
                // A capa só atravessa quando muda (null: a mesma de antes).
                let cover = match (&meta.cover, cover_changed) {
                    (Some(bytes), true) => JObject::from(env.byte_array_from_slice(bytes)?),
                    _ => JObject::null(),
                };
                env.call_method(
                    a,
                    "mediaMetadata",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J[BZ)V",
                    &[(&title).into(), (&artist).into(), (&album).into(), JValue::Long(meta.duration), (&cover).into(), JValue::Bool(cover_changed.into())],
                )
                .map(|_| ())
            });
            if sent.is_some() {
                self.metadata = Some(meta);
            }
        }
        let state = (now.playing, ms(now.position), now.can_next, now.can_previous);
        if self.state != Some(state) {
            let sent = with_env(|env, a| {
                env.call_method(
                    a,
                    "mediaState",
                    "(ZJZZ)V",
                    &[JValue::Bool(state.0.into()), JValue::Long(state.1), JValue::Bool(state.2.into()), JValue::Bool(state.3.into())],
                )
                .map(|_| ())
            });
            if sent.is_some() {
                self.state = Some(state);
            }
        }
    }

    fn stop(&mut self) {
        if std::mem::take(&mut self.started) {
            with_env(|env, a| env.call_method(a, "mediaStop", "()V", &[]).map(|_| ()));
        }
        if let Ok(mut s) = SINK.lock() {
            *s = None;
        }
        self.metadata = None;
        self.state = None;
    }
}

#[cfg(test)]
mod tests {
    use aylis_core::platform::MediaCommand;

    /// Os códigos do `nativeMediaCommand` (os mesmos da `AylisActivity.mediaCommand`).
    #[test]
    fn the_java_codes_become_commands() {
        assert_eq!(super::command_of(0, 0), Some(MediaCommand::Play));
        assert_eq!(super::command_of(1, 0), Some(MediaCommand::Pause));
        assert_eq!(super::command_of(2, 0), Some(MediaCommand::Toggle));
        assert_eq!(super::command_of(3, 0), Some(MediaCommand::Stop));
        assert_eq!(super::command_of(4, 0), Some(MediaCommand::Next));
        assert_eq!(super::command_of(5, 0), Some(MediaCommand::Previous));
        assert_eq!(super::command_of(6, 12_500), Some(MediaCommand::Seek(12.5)));
        assert_eq!(super::command_of(9, 0), None);
        assert_eq!(super::ms(1.2345), 1235);
    }
}
