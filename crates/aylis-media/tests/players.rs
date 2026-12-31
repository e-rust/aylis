//! Os players e os componentes que andam com eles (Playlist, MediaInfo, MediaSession,
//! AudioSpectrum, AudioMixer, Sound, Microphone): os casos de borda achados na auditoria do
//! lote mídia (10/12). Tocam com volume 0 na saída padrão.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aylis_controls::*;
use aylis_core::*;
use aylis_media::*;

/// Guarda os textos pintados (o aviso de erro do player).
#[derive(Default)]
struct Texts(Vec<String>);

impl Canvas for Texts {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _: f32, _: f32) {}
    fn scale(&mut self, _: f32, _: f32) {}
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, text: &str, _: RectF, _: &TextStyle) {
        self.0.push(text.to_string());
    }
    fn measure_text(&mut self, text: &str, _: &TextStyle) -> SizeF {
        SizeF::new(text.chars().count() as f32 * 8.0, 16.0)
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {}
    fn image_size(&mut self, image: &Image) -> Option<SizeF> {
        image.known_size().or(Some(SizeF::new(4.0, 2.0)))
    }
}

/// Uma pasta temporária só deste teste, apagada no fim.
struct TempDir(PathBuf);

impl TempDir {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aylis_players_{test}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Um WAV mono de 22,05 kHz com um tom de 440 Hz.
    fn wav(&self, name: &str, seconds: f32) -> String {
        let rate = 22050u32;
        let frames = (rate as f32 * seconds) as u32;
        let data_len = frames * 2;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..frames {
            let s = ((i as f32 / rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 3000.0) as i16;
            out.extend_from_slice(&s.to_le_bytes());
        }
        self.write(name, &out)
    }

    /// Um arquivo que não é mídia.
    fn junk(&self, name: &str) -> String {
        self.write(name, &b"isto nao e um arquivo de midia ".repeat(50))
    }

    fn write(&self, name: &str, data: &[u8]) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, data).unwrap();
        p.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn setup() -> (Ui, ComponentId) {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_media::register(&mut ui);
    let f = ui.add_root(Form::new("players", 800.0, 600.0));
    (ui, f)
}

fn paint(ui: &mut Ui, f: ComponentId) -> Vec<String> {
    let mut t = Texts::default();
    ui.layout();
    ui.paint(f, &mut t);
    t.0
}

/// Roda a fila, os timers e a pintura por até `secs`, até `done`.
fn pump(ui: &mut Ui, f: ComponentId, secs: f64, start: Instant, mut done: impl FnMut(&Ui) -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs_f64(secs);
    while Instant::now() < until {
        ui.set_time(start.elapsed().as_secs_f64());
        ui.process_posted();
        ui.run_timers();
        paint(ui, f);
        if done(ui) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn log(ui: &mut Ui, id: ComponentId, event: &str) -> Rc<RefCell<Vec<String>>> {
    let l = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    ui.on(id, event, move |_, _, args| {
        c.borrow_mut().push(match args {
            EventArgs::Text(t) => t.clone(),
            EventArgs::Value(v) => format!("{v:?}"),
            other => format!("{other:?}"),
        });
    });
    l
}

fn sample_mp4() -> String {
    format!("{}/tests/data/sample.mp4", env!("CARGO_MANIFEST_DIR"))
}

/// Sem saída de áudio (a máquina da CI), o player não abre: o teste pula.
fn no_audio_output() -> bool {
    let none = output_devices().is_empty();
    if none {
        eprintln!("[aylis-skip] sem saída de áudio: teste pulado");
    }
    none
}

fn audio_player(ui: &mut Ui, f: ComponentId) -> ComponentId {
    let mp = ui.add(MediaPlayer::default(), f);
    ui.set_prop(mp, "volume", 0.0f32).unwrap();
    mp
}

#[test]
fn stop_while_opening_does_not_play_later() {
    if no_audio_output() {
        return;
    }
    let dir = TempDir::new("stop_opening");
    let (mut ui, f) = setup();
    let mp = audio_player(&mut ui, f);
    ui.set_prop(mp, "file", dir.wav("tone.wav", 2.0).as_str()).unwrap();
    let start = Instant::now();
    MediaPlayer::play(&mut ui, mp).unwrap();
    MediaPlayer::stop(&mut ui, mp);
    assert!(pump(&mut ui, f, 5.0, start, |ui| MediaPlayer::is_ready(ui, mp)), "o arquivo não abriu");
    pump(&mut ui, f, 0.2, start, |_| false);
    assert!(!MediaPlayer::is_playing(&ui, mp), "o stop feito enquanto abria não valeu");
}

#[test]
fn seek_stays_within_the_duration() {
    if no_audio_output() {
        return;
    }
    let dir = TempDir::new("seek_within");
    let (mut ui, f) = setup();
    let mp = audio_player(&mut ui, f);
    ui.set_prop(mp, "file", dir.wav("tone.wav", 1.0).as_str()).unwrap();
    let start = Instant::now();
    MediaPlayer::play(&mut ui, mp).unwrap();
    assert!(pump(&mut ui, f, 5.0, start, |ui| MediaPlayer::is_ready(ui, mp)), "o arquivo não abriu");
    MediaPlayer::pause(&mut ui, mp);
    MediaPlayer::seek(&mut ui, mp, 99.0);
    let d = MediaPlayer::duration(&ui, mp).unwrap();
    assert!(MediaPlayer::position(&ui, mp) <= d + 1e-6, "posição {} além da duração {d}", MediaPlayer::position(&ui, mp));
    MediaPlayer::seek(&mut ui, mp, f64::NAN);
    assert_eq!(MediaPlayer::position(&ui, mp), 0.0);
}

#[test]
fn autoplay_set_after_the_file_plays() {
    if no_audio_output() {
        return;
    }
    let dir = TempDir::new("autoplay");
    let (mut ui, f) = setup();
    let mp = audio_player(&mut ui, f);
    ui.set_prop(mp, "file", dir.wav("tone.wav", 2.0).as_str()).unwrap();
    ui.set_prop(mp, "autoplay", true).unwrap();
    let start = Instant::now();
    assert!(pump(&mut ui, f, 5.0, start, |ui| MediaPlayer::is_playing(ui, mp)), "o autoplay ligado depois do file não tocou");
}

#[test]
fn video_ready_already_knows_the_duration_and_size() {
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.control_mut(v).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let seen = Rc::new(RefCell::new(None));
    let s = seen.clone();
    ui.on(v, "on_ready", move |ui, _, _| {
        *s.borrow_mut() = Some((VideoPlayer::duration(ui, v), VideoPlayer::video_size(ui, v)));
    });
    let start = Instant::now();
    ui.set_prop(v, "file", sample_mp4().as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |_| seen.borrow().is_some()), "o vídeo não abriu");
    let (duration, size) = seen.borrow().unwrap();
    assert!(duration.is_some_and(|d| d > 0.0), "duração no on_ready: {duration:?}");
    assert!(size.is_some(), "tamanho no on_ready: {size:?}");
}

#[test]
fn video_open_error_is_shown_and_reported_once() {
    let dir = TempDir::new("video_error");
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.control_mut(v).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    let err = log(&mut ui, v, "on_error");
    let start = Instant::now();
    ui.set_prop(v, "file", dir.junk("junk.mp4").as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |_| !err.borrow().is_empty()), "o arquivo inválido não deu on_error");
    pump(&mut ui, f, 0.3, start, |_| false);
    assert_eq!(err.borrow().len(), 1, "{:?}", err.borrow());
    let texts = paint(&mut ui, f);
    assert!(texts.iter().any(|t| t.starts_with('⚠')), "o erro não aparece no player: {texts:?}");
    // Um arquivo bom tira o aviso.
    ui.set_prop(v, "file", sample_mp4().as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |ui| VideoPlayer::is_ready(ui, v)));
    assert!(!paint(&mut ui, f).iter().any(|t| t.starts_with('⚠')));
}

#[test]
fn hidden_video_still_ends() {
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.control_mut(v).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let end = log(&mut ui, v, "on_end");
    let start = Instant::now();
    ui.set_prop(v, "file", sample_mp4().as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |ui| VideoPlayer::is_ready(ui, v)));
    let d = VideoPlayer::duration(&ui, v).unwrap();
    VideoPlayer::seek(&mut ui, v, (d - 0.5).max(0.0));
    ui.control_mut(v).unwrap().set_visible(false);
    VideoPlayer::play(&mut ui, v).unwrap();
    assert!(pump(&mut ui, f, 5.0, start, |_| !end.borrow().is_empty()), "o vídeo escondido não chegou ao fim");
    assert!(!VideoPlayer::is_playing(&ui, v));
}

/// O `play` num vídeo que já toca não mexe na posição: ela voltava ao último `play`, e a imagem
/// ficava parada até o relógio alcançar os quadros.
#[test]
fn play_on_a_playing_video_keeps_the_position() {
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.control_mut(v).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let start = Instant::now();
    ui.set_prop(v, "file", sample_mp4().as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |ui| VideoPlayer::is_ready(ui, v)));
    VideoPlayer::play(&mut ui, v).unwrap();
    assert!(pump(&mut ui, f, 5.0, start, |ui| VideoPlayer::position(ui, v) > 0.5), "o vídeo não andou");
    let before = VideoPlayer::position(&ui, v);
    VideoPlayer::play(&mut ui, v).unwrap();
    let after = VideoPlayer::position(&ui, v);
    assert!(VideoPlayer::is_playing(&ui, v) && after >= before - 0.05, "a posição foi de {before} para {after}");
}

#[test]
fn video_keyboard_controls_are_opt_in() {
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.control_mut(v).unwrap().set_rect(0.0, 0.0, 320.0, 180.0);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let start = Instant::now();
    ui.set_prop(v, "file", sample_mp4().as_str()).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |ui| VideoPlayer::is_ready(ui, v)));
    ui.set_focus(v);
    assert_ne!(ui.focused(f), Some(v), "desligado, o player não recebe foco");
    ui.set_prop(v, "keyboard_controls", true).unwrap();
    ui.set_focus(v);
    assert_eq!(ui.focused(f), Some(v));
    ui.key_down(f, KeyEvent { key: Key::Right, ..Default::default() });
    ui.process_posted();
    assert!(VideoPlayer::position(&ui, v) > 0.0, "→ não andou");
    ui.key_down(f, KeyEvent { key: Key::Space, ..Default::default() });
    ui.process_posted();
    assert!(VideoPlayer::is_playing(&ui, v), "Espaço não tocou");
    VideoPlayer::stop(&mut ui, v);
}

/// Uma lista de `n` faixas curtas, com o player ligado.
fn playlist(ui: &mut Ui, f: ComponentId, dir: &TempDir, files: &[String]) -> (ComponentId, ComponentId) {
    let _ = dir;
    let mp = audio_player(ui, f);
    let pl = ui.add(Playlist::default(), f);
    ui.set_prop(pl, "items", files.to_vec()).unwrap();
    ui.set_prop(pl, "player", PropValue::Component(Some(mp))).unwrap();
    ui.process_posted();
    (mp, pl)
}

#[test]
fn playlist_without_player_refuses_without_moving() {
    let dir = TempDir::new("pl_no_player");
    let (mut ui, f) = setup();
    let pl = ui.add(Playlist::default(), f);
    ui.set_prop(pl, "items", vec![dir.wav("a.wav", 0.3)]).unwrap();
    assert!(Playlist::play_index(&mut ui, pl, 0).is_err());
    assert!(Playlist::next(&mut ui, pl).is_err());
    assert!(Playlist::previous(&mut ui, pl).is_err());
    assert_eq!(ui.get::<Playlist>(pl).unwrap().index, -1);
}

#[test]
fn playlist_skips_a_bad_track_with_one_error() {
    if no_audio_output() {
        return;
    }
    let dir = TempDir::new("pl_bad");
    let (mut ui, f) = setup();
    let files = [dir.wav("a.wav", 0.3), dir.junk("b.wav"), dir.wav("c.wav", 0.3)];
    let (_, pl) = playlist(&mut ui, f, &dir, &files);
    let track = log(&mut ui, pl, "on_track_change");
    let err = log(&mut ui, pl, "on_error");
    let start = Instant::now();
    Playlist::play_index(&mut ui, pl, 0).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |_| track.borrow().last().is_some_and(|t| t.contains("-1"))), "a lista não terminou: {:?}", track.borrow());
    assert_eq!(err.borrow().len(), 1, "{:?}", err.borrow());
    assert_eq!(*track.borrow(), ["Int(0)", "Int(2)", "Int(-1)"]);
}

#[test]
fn playlist_next_on_the_last_track_stops() {
    let dir = TempDir::new("pl_last");
    let (mut ui, f) = setup();
    let files = [dir.wav("a.wav", 2.0), dir.wav("b.wav", 2.0)];
    let (mp, pl) = playlist(&mut ui, f, &dir, &files);
    Playlist::play_index(&mut ui, pl, 1).unwrap();
    Playlist::next(&mut ui, pl).unwrap();
    assert_eq!(ui.get::<Playlist>(pl).unwrap().index, -1);
    assert!(!MediaPlayer::is_playing(&ui, mp));
}

#[test]
fn playlist_index_by_code_loads_the_track() {
    let dir = TempDir::new("pl_index");
    let (mut ui, f) = setup();
    let files = [dir.wav("a.wav", 1.0), dir.wav("b.wav", 1.0)];
    let (mp, pl) = playlist(&mut ui, f, &dir, &files);
    ui.set_prop(pl, "index", 1i64).unwrap();
    ui.process_posted();
    assert_eq!(ui.get::<MediaPlayer>(mp).unwrap().file, files[1]);
    assert!(!MediaPlayer::is_playing(&ui, mp), "parado, mudar o index só abre a faixa");
}

#[test]
fn playlist_shuffle_draws_a_new_order_each_round() {
    let dir = TempDir::new("pl_shuffle");
    let (mut ui, f) = setup();
    let files: Vec<String> = (0..8).map(|i| dir.wav(&format!("t{i}.wav"), 0.2)).collect();
    let (_, pl) = playlist(&mut ui, f, &dir, &files);
    ui.set_prop(pl, "shuffle", true).unwrap();
    ui.set_prop(pl, "repeat", PropValue::Enum("all".into())).unwrap();
    Playlist::play_index(&mut ui, pl, 0).unwrap();
    let mut seen = vec![0i64];
    for _ in 0..(8 * 3 - 1) {
        Playlist::next(&mut ui, pl).unwrap();
        seen.push(ui.get::<Playlist>(pl).unwrap().index);
    }
    let rounds: Vec<&[i64]> = seen.chunks(8).collect();
    for r in &rounds {
        let mut sorted = r.to_vec();
        sorted.sort();
        assert_eq!(sorted, (0..8).collect::<Vec<i64>>(), "uma volta passa por todas: {seen:?}");
    }
    assert!(rounds[1] != rounds[0] || rounds[2] != rounds[1], "o aleatório repetiu a mesma ordem: {seen:?}");
}

#[test]
fn playlist_plays_on_a_video_player() {
    let dir = TempDir::new("pl_video");
    let (mut ui, f) = setup();
    let v = ui.add(VideoPlayer::default(), f);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let pl = ui.add(Playlist::default(), f);
    let files = [dir.wav("a.wav", 0.3), dir.wav("b.wav", 0.3)];
    ui.set_prop(pl, "items", files.to_vec()).unwrap();
    ui.set_prop(pl, "player", PropValue::Component(Some(v))).unwrap();
    let track = log(&mut ui, pl, "on_track_change");
    let start = Instant::now();
    Playlist::play_index(&mut ui, pl, 0).unwrap();
    assert!(pump(&mut ui, f, 10.0, start, |_| track.borrow().last().is_some_and(|t| t.contains("-1"))), "a lista no VideoPlayer não terminou: {:?}", track.borrow());
    assert_eq!(*track.borrow(), ["Int(0)", "Int(1)", "Int(-1)"]);
}

#[test]
fn media_info_follows_a_video_player_and_clears_on_empty_file() {
    let dir = TempDir::new("info");
    let (mut ui, f) = setup();
    let good = dir.wav("info.wav", 0.5);
    let mi = ui.add(MediaInfo::default(), f);
    let loaded = log(&mut ui, mi, "on_loaded");
    let start = Instant::now();
    ui.set_prop(mi, "file", good.as_str()).unwrap();
    assert!(pump(&mut ui, f, 5.0, start, |_| !loaded.borrow().is_empty()));
    ui.set_prop(mi, "file", "").unwrap();
    pump(&mut ui, f, 0.3, start, |_| false);
    assert_eq!(ui.get::<MediaInfo>(mi).unwrap().duration, 0.0, "o file vazio manteve as tags");
    if no_audio_output() {
        return;
    }
    // Ligado a um VideoPlayer.
    let v = ui.add(VideoPlayer::default(), f);
    ui.set_prop(v, "volume", 0.0f32).unwrap();
    let mi2 = ui.add(MediaInfo::default(), f);
    ui.set_prop(mi2, "source", PropValue::Component(Some(v))).unwrap();
    let loaded2 = log(&mut ui, mi2, "on_loaded");
    ui.set_prop(v, "file", good.as_str()).unwrap();
    assert!(pump(&mut ui, f, 5.0, start, |_| !loaded2.borrow().is_empty()), "o MediaInfo não leu o arquivo do VideoPlayer");
}

#[derive(Default)]
struct FakeSession(Rc<RefCell<Vec<String>>>);

impl aylis_core::platform::MediaSessionService for FakeSession {
    fn start(&mut self, _: Option<ComponentId>, _: aylis_core::platform::MediaCommandSink) -> Result<(), String> {
        self.0.borrow_mut().push("start".into());
        Ok(())
    }
    fn update(&mut self, _: &aylis_core::platform::NowPlaying) {
        self.0.borrow_mut().push("update".into());
    }
    fn stop(&mut self) {
        self.0.borrow_mut().push("stop".into());
    }
}

#[test]
fn media_session_leaves_the_system_controls_when_freed() {
    let (mut ui, f) = setup();
    for free_player in [false, true] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        ui.services_mut().media_session = Some(Box::new(FakeSession(calls.clone())));
        let mp = audio_player(&mut ui, f);
        ui.set_prop(mp, "file", "musica.mp3").unwrap();
        let s = ui.add(MediaSession::default(), f);
        ui.set_prop(s, "player", PropValue::Component(Some(mp))).unwrap();
        ui.process_posted();
        assert_eq!(calls.borrow().first().map(String::as_str), Some("start"));
        ui.free(if free_player { mp } else { s });
        ui.process_posted();
        assert_eq!(calls.borrow().last().map(String::as_str), Some("stop"), "liberar o {}: {:?}", if free_player { "player" } else { "MediaSession" }, calls.borrow());
    }
}

#[test]
fn spectrum_without_signal_is_flat_at_runtime() {
    let (mut ui, f) = setup();
    let s = ui.add(AudioSpectrum::default(), f);
    ui.control_mut(s).unwrap().set_rect(0.0, 0.0, 320.0, 96.0);
    for i in 0..10 {
        ui.set_time(i as f64 * 0.05);
        paint(&mut ui, f);
    }
    let max = AudioSpectrum::levels(&ui, s).iter().copied().fold(0.0f32, f32::max);
    assert_eq!(max, 0.0, "em execução, sem source, o espectro mostrou barras de exemplo");
}

#[test]
fn mixer_record_turns_a_stopped_mixer_on() {
    let dir = TempDir::new("mixer");
    let (mut ui, f) = setup();
    let m = ui.add(AudioMixer::default(), f);
    AudioMixer::record(&mut ui, m).expect("o record com o mixer desligado");
    assert!(ui.get::<AudioMixer>(m).unwrap().active);
    std::thread::sleep(Duration::from_millis(100));
    let path = dir.0.join("mix.wav");
    AudioMixer::stop_recording(&ui, m, &path).unwrap();
    assert!(path.exists());
}

#[test]
fn sound_play_by_name_returns_nothing() {
    let (mut ui, f) = setup();
    let s = ui.add(Sound::default(), f);
    let play = ui.component(s).unwrap().methods().iter().find(|m| m.name == "play").map(|m| m.returns);
    assert_eq!(play, Some(None), "o play vai pela fila: não tem o que devolver");
}

#[test]
fn microphone_names_a_missing_device() {
    let (mut ui, f) = setup();
    let m = ui.add(Microphone::default(), f);
    let err = log(&mut ui, m, "on_error");
    ui.set_prop(m, "device", "dispositivo que não existe").unwrap();
    ui.set_prop(m, "active", true).unwrap();
    let start = Instant::now();
    pump(&mut ui, f, 3.0, start, |_| !err.borrow().is_empty());
    assert!(err.borrow().iter().any(|e| e.contains("dispositivo que não existe")), "{:?}", err.borrow());
}

/// O `seek` custa o mesmo numa tela pequena e numa de 20 mil componentes: quem segue o player vem
/// da lista guardada (`links.rs`), sem percorrer a árvore. O arraste do `SeekBar` busca a cada
/// passo.
#[test]
fn seek_does_not_walk_a_large_screen() {
    if no_audio_output() {
        return;
    }
    let dir = TempDir::new("seek_large");
    let file = dir.wav("tone.wav", 5.0);
    let measure = |extra: usize| {
        let (mut ui, f) = setup();
        for _ in 0..extra {
            ui.add(Layout::default(), f);
        }
        let mp = audio_player(&mut ui, f);
        let list = ui.add(Playlist::default(), f);
        ui.set_prop(list, "player", PropValue::Component(Some(mp))).unwrap();
        let session = ui.add(MediaSession::default(), f);
        ui.set_prop(session, "player", PropValue::Component(Some(mp))).unwrap();
        ui.set_prop(mp, "file", file.as_str()).unwrap();
        // O arquivo só abre quando se pede para tocar.
        MediaPlayer::play(&mut ui, mp).unwrap();
        let start = Instant::now();
        while !MediaPlayer::is_ready(&ui, mp) {
            assert!(start.elapsed() < Duration::from_secs(10), "o arquivo não abriu");
            ui.process_posted();
            ui.run_timers();
            std::thread::sleep(Duration::from_millis(2));
        }
        MediaPlayer::pause(&mut ui, mp);
        // A primeira busca monta a lista (uma passada só).
        MediaPlayer::seek(&mut ui, mp, 0.1);
        let mut times: Vec<f64> = (0..400)
            .map(|i| {
                let start = Instant::now();
                MediaPlayer::seek(&mut ui, mp, (i % 40) as f64 / 10.0);
                start.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        times.sort_by(f64::total_cmp);
        // O que era feito a cada busca: a árvore inteira.
        let start = Instant::now();
        let followers = ui.components().filter(|&c| ui.get::<Playlist>(c).is_some() || ui.get::<MediaSession>(c).is_some()).count();
        (times[200], start.elapsed().as_secs_f64() * 1e6, followers)
    };
    let (small, _, _) = measure(10);
    let (large, walk, followers) = measure(20_000);
    println!("seek: {small:.1} µs com 10 componentes, {large:.1} µs com 20 mil; percorrer a árvore: {walk:.1} µs");
    assert_eq!(followers, 2);
    assert!(large < small * 5.0 + 50.0, "a busca cresceu com a tela: {small:.1} → {large:.1} µs");
}
