//! Os níveis e o mudo dos aparelhos desta máquina. Só lê: o volume e o mudo não mudam, e nenhuma
//! entrada é aberta sem o pedido de quem roda (`AYLIS_TEST_OPEN_MIC=1`).

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use aylis_media::*;

/// Um tom de 440 Hz.
struct Tone(u32);

impl AudioSource for Tone {
    fn sample_rate(&self) -> u32 {
        48_000
    }
    fn channels(&self) -> u16 {
        1
    }
    fn duration(&self) -> Option<f64> {
        None
    }
    fn read(&mut self, out: &mut Vec<f32>) -> bool {
        for _ in 0..480 {
            out.push((std::f32::consts::TAU * 440.0 * self.0 as f32 / 48_000.0).sin());
            self.0 = (self.0 + 1) % 48_000;
        }
        true
    }
    fn seek(&mut self, _: f64) {}
}

/// Um tom bem baixinho deste programa mexe o medidor da saída padrão, e o silêncio o devolve ao
/// zero.
#[test]
fn the_default_output_follows_the_sound() {
    let (sender, list) = channel();
    let Ok(_watch) = AudioLevelsWatch::start(AudioLevelsOptions::default(), Box::new(move |l| drop(sender.send(l)))) else { return };
    if !matches!(list.recv_timeout(Duration::from_secs(10)), Ok(Ok(_))) {
        eprintln!("sem servidor de som");
        return;
    }
    let player = match AudioPlayer::start(Box::new(Tone(0)), None) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("sem saída de áudio ({e})");
            return;
        }
    };
    player.set_volume(0.04);
    player.play();
    let wait = |done: &dyn Fn(f32) -> bool| {
        let end = Instant::now() + Duration::from_secs(5);
        while let Ok(l) = list.recv_timeout(end.saturating_duration_since(Instant::now())) {
            let l = l.unwrap();
            let d = l.iter().find(|d| !d.is_input && d.is_default).expect("a saída padrão");
            if done(d.peak) {
                return Some(d.clone());
            }
        }
        None
    };
    let loud = wait(&|p| p > 0.001);
    println!("tocando: {loud:?}");
    drop(player);
    if loud.is_none() && std::env::var_os("AYLIS_TEST_SOUND").is_none() {
        eprintln!("a saída não mede o som deste programa aqui (sem aparelho, ou mudo)");
        return;
    }
    assert!(loud.is_some());
    assert!(wait(&|p| p < 0.001).is_some(), "volta ao silêncio (ou outro programa está tocando)");
}

/// A lista bate com a dos aparelhos (os ids e o padrão); parado, não entrega nada.
#[test]
fn every_device_has_a_level() {
    let (sender, list) = channel();
    let open_inputs = if std::env::var_os("AYLIS_TEST_OPEN_MIC").is_some() { vec!["default".to_string()] } else { Vec::new() };
    let watch = AudioLevelsWatch::start(AudioLevelsOptions { open_inputs: open_inputs.clone(), ..Default::default() }, Box::new(move |l| drop(sender.send(l))));
    let Ok(watch) = watch else {
        assert!(!cfg!(any(windows, target_os = "linux")));
        return;
    };
    let levels = match list.recv_timeout(Duration::from_secs(10)).expect("a primeira lista") {
        Ok(l) => l,
        Err(e) => {
            eprintln!("sem servidor de som: {e}");
            return;
        }
    };
    for d in &levels {
        println!("{} {:?} padrão {} mudo {} canais {} pico {}", if d.is_input { "entrada" } else { "saída" }, d.name, d.is_default, d.muted, d.channels, d.peak);
        assert!((0.0..=1.0).contains(&d.peak) && d.left <= d.peak && d.right <= d.peak);
    }
    // No Linux sem o servidor na biblioteca de som, os aparelhos dela são os do ALSA: outros ids.
    let same = |id: &str| levels.iter().any(|d| d.id.split(':').next() == id.split(':').next());
    for o in output_devices().into_iter().filter(|o| same(&o.id)) {
        let d = levels.iter().find(|d| !d.is_input && d.id == o.id).unwrap_or_else(|| panic!("falta a saída {}", o.id));
        assert_eq!((&d.name, d.is_default), (&o.name, o.is_default));
    }
    for i in input_devices().iter().filter(|i| !i.is_loopback && same(&i.id)) {
        let d = levels.iter().find(|d| d.is_input && d.id == i.id).unwrap_or_else(|| panic!("falta a entrada {}", i.id));
        assert_eq!((&d.name, d.is_default), (&i.name, i.is_default));
    }
    // Com uma entrada aberta (só o nível é lido), o ruído do microfone já mexe o medidor.
    let until = Instant::now() + Duration::from_secs(2);
    let mut updates = 0;
    let mut moved = false;
    while let Ok(l) = list.recv_timeout(until.saturating_duration_since(Instant::now())) {
        updates += 1;
        moved |= l.unwrap().iter().any(|d| d.is_input && d.is_default && d.peak > 0.0);
    }
    println!("{updates} mudanças em 2 s; a entrada padrão se mexeu: {moved}");
    assert!(updates <= 21, "no máximo uma por intervalo");
    // Solto, a thread acaba e o canal fecha.
    drop(watch);
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        match list.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(_) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => panic!("a thread não parou: {e}"),
        }
    }
}
