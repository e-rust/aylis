//! Os aparelhos para o Executar: uma thread olha o `adb devices -l` a cada 2 s (enquanto a saída
//! Android foi escolhida alguma vez) e a lista ao lado da saída mostra os aparelhos — os sem
//! autorização ou offline aparecem marcados. Plugar o cabo faz o aparelho aparecer sozinho.
//!
//! Com a saída iOS (num Mac), a lista tem o simulador, o de sempre, e os iPhones que o `devicectl`
//! do Xcode vê: escolher um executa nele, assinado.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aylis_controls::ComboBox;
use aylis_core::Ui;
use aylis_tools::env::AndroidDevice;
use aylis_tools::ios_device::Device as Iphone;

use crate::app::Ids;
use crate::state::Shared;

/// Quanto a thread espera entre uma olhada e outra.
const EVERY: Duration = Duration::from_secs(2);

/// O mesmo para os iPhones: o `devicectl` leva um segundo ou mais por consulta.
const EVERY_IPHONE: Duration = Duration::from_secs(5);

/// O que a thread achou e a interface ainda não leu.
#[derive(Default)]
pub struct Watch {
    fresh: Mutex<Option<Vec<AndroidDevice>>>,
}

/// O mesmo para os iPhones; só consulta com a saída iOS escolhida.
#[derive(Default)]
pub struct IphoneWatch {
    fresh: Mutex<Option<Vec<Iphone>>>,
    wanted: AtomicBool,
}

/// Começa a olhar os iPhones (uma vez; só num Mac, onde o iOS compila).
fn start_iphones(state: &Shared) {
    if !cfg!(target_os = "macos") || state.borrow().iphone_watch.is_some() {
        return;
    }
    let watch = Arc::new(IphoneWatch::default());
    let waker = state.borrow().waker.clone();
    state.borrow_mut().iphone_watch = Some(watch.clone());
    let _ = std::thread::Builder::new().name("aylis-ide-iphones".into()).spawn(move || {
        let mut last: Vec<Iphone> = Vec::new();
        while Arc::strong_count(&watch) > 1 {
            if watch.wanted.load(Ordering::Relaxed) {
                // Sem o Xcode, a lista fica só com o simulador (o Executar diz o que falta).
                let list = aylis_tools::ios_device::devices().unwrap_or_default();
                if last != list {
                    *watch.fresh.lock().unwrap_or_else(|e| e.into_inner()) = Some(list.clone());
                    last = list;
                    if let Some(w) = &waker {
                        w.wake_by_ref();
                    }
                }
            }
            std::thread::sleep(EVERY_IPHONE);
        }
    });
}

/// As linhas da lista com a saída iOS: o simulador, os iPhones e, se saiu do cabo, o escolhido
/// (executar em outro lugar sem avisar seria pior). Com a posição do escolhido.
fn iphone_rows(list: &[Iphone], chosen: Option<&Iphone>) -> (Vec<Option<Iphone>>, usize) {
    let mut rows = vec![None];
    rows.extend(list.iter().cloned().map(Some));
    let Some(chosen) = chosen else { return (rows, 0) };
    match rows.iter().position(|r| r.as_ref().is_some_and(|d| d.udid == chosen.udid)) {
        Some(i) => (rows, i),
        None => {
            rows.push(Some(chosen.clone()));
            let last = rows.len() - 1;
            (rows, last)
        }
    }
}

fn sync_iphones(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let (rows, index, connected) = {
        let st = state.borrow();
        let (rows, index) = iphone_rows(&st.iphones, st.run_iphone.as_ref());
        (rows, index, st.iphones.len())
    };
    let items: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| match row {
            None => ui.tr("Simulador"),
            Some(d) if i > connected => ui.tr("{0} (desconectado)").replace("{0}", &d.name),
            Some(d) if !d.paired => ui.tr("{0} (não pareado)").replace("{0}", &d.name),
            Some(d) => d.name.clone(),
        })
        .collect();
    show(ui, ids, items, index as i64);
}

/// Põe as linhas e a escolhida na lista (só o que mudou).
fn show(ui: &mut Ui, ids: &Ids, items: Vec<String>, index: i64) {
    if ui.get::<ComboBox>(ids.device_combo).is_some_and(|c| c.items != items) {
        let _ = ui.set_prop(ids.device_combo, "items", items);
    }
    if ui.get::<ComboBox>(ids.device_combo).is_some_and(|c| c.item_index != index) {
        let _ = ui.set_prop(ids.device_combo, "item_index", index);
    }
}

/// Começa a olhar os aparelhos (uma vez; sem o Android SDK, não faz nada).
pub fn start(state: &Shared) {
    if state.borrow().device_watch.is_some() {
        return;
    }
    let Some(sdk) = aylis_tools::env::android_sdk() else { return };
    let watch = Arc::new(Watch::default());
    let waker = state.borrow().waker.clone();
    state.borrow_mut().device_watch = Some(watch.clone());
    let _ = std::thread::Builder::new().name("aylis-ide-adb".into()).spawn(move || {
        let mut last: Option<Vec<AndroidDevice>> = None;
        // A IDE soltou o vigia (fechou): a thread acaba.
        while Arc::strong_count(&watch) > 1 {
            let list = aylis_tools::env::android_device_list(&sdk);
            if last.as_ref() != Some(&list) {
                *watch.fresh.lock().unwrap_or_else(|e| e.into_inner()) = Some(list.clone());
                last = Some(list);
                if let Some(w) = &waker {
                    w.wake_by_ref();
                }
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// Pega a lista nova, se houver (na bomba de mensagens). `true` se mudou.
pub fn poll(state: &Shared) -> bool {
    let fresh = state.borrow().iphone_watch.as_ref().and_then(|w| w.fresh.lock().unwrap_or_else(|e| e.into_inner()).take());
    let iphones = fresh.is_some();
    if let Some(list) = fresh {
        state.borrow_mut().iphones = list;
    }
    poll_android(state) || iphones
}

fn poll_android(state: &Shared) -> bool {
    let Some(watch) = state.borrow().device_watch.clone() else { return false };
    let Some(list) = watch.fresh.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
    let mut st = state.borrow_mut();
    st.run_device = choose(st.run_device.take(), &list);
    st.devices = list;
    true
}

/// O aparelho do Executar: o escolhido enquanto o adb ainda o vê (mesmo offline: o cabo pode
/// voltar); se sumiu, o primeiro pronto.
fn choose(current: Option<String>, list: &[AndroidDevice]) -> Option<String> {
    match current {
        Some(s) if list.iter().any(|d| d.serial == s) => Some(s),
        current => list.iter().find(|d| d.is_ready()).map(|d| d.serial.clone()).or(current),
    }
}

/// Mostra a lista só com a saída Android ou iOS, com os aparelhos de agora.
pub fn sync(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let target = state.borrow().run_target;
    let (android, ios) = (target == aylis_tools::Target::Android, target == aylis_tools::Target::Ios);
    if android {
        start(state);
    }
    if ios {
        start_iphones(state);
    }
    if let Some(w) = &state.borrow().iphone_watch {
        w.wanted.store(ios, Ordering::Relaxed);
    }
    let visible = ui.control(ids.device_combo).is_some_and(|c| c.visible());
    if visible != (android || ios) {
        ui.control_mut(ids.device_combo).unwrap().set_visible(android || ios);
    }
    if ios {
        sync_iphones(ui, state, ids);
    }
    if !android {
        return;
    }
    let (items, index) = {
        let st = state.borrow();
        if st.devices.is_empty() {
            (aylis_core::texts(["nenhum aparelho conectado"]), 0)
        } else {
            let labels: Vec<String> = st.devices.iter().map(|d| d.label()).collect();
            let index = st.run_device.as_ref().and_then(|s| st.devices.iter().position(|d| &d.serial == s)).unwrap_or(0);
            (labels, index as i64)
        }
    };
    show(ui, ids, items, index);
}

/// Escolheu na lista.
pub fn chosen(state: &Shared, index: usize) {
    let mut st = state.borrow_mut();
    if st.run_target == aylis_tools::Target::Ios {
        let (rows, _) = iphone_rows(&st.iphones, st.run_iphone.as_ref());
        st.run_iphone = rows.into_iter().nth(index).flatten();
        return;
    }
    if let Some(d) = st.devices.get(index) {
        st.run_device = Some(d.serial.clone());
    }
}

/// O aparelho que o Executar usa com a saída escolhida (`None`: o primeiro do adb, ou o
/// simulador do iOS).
pub fn for_run(state: &Shared) -> Option<String> {
    let st = state.borrow();
    match st.run_target {
        aylis_tools::Target::Android => st.run_device.clone(),
        aylis_tools::Target::Ios => st.run_iphone.as_ref().map(|d| d.udid.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O Executar no iPhone conectado: o simulador é o de sempre, escolher o iPhone executa nele, e
    /// tirado do cabo ele continua escolhido (não vai para o simulador em silêncio).
    #[test]
    fn the_run_goes_to_the_chosen_iphone() {
        let iphone = |name: &str| Iphone { id: format!("id-{name}"), udid: format!("udid-{name}"), name: name.into(), paired: true };
        let state = Shared::default();
        state.borrow_mut().run_target = aylis_tools::Target::Ios;
        state.borrow_mut().iphones = vec![iphone("Ana"), iphone("Rui")];
        assert_eq!(for_run(&state), None, "o simulador");
        chosen(&state, 2);
        assert_eq!(for_run(&state).as_deref(), Some("udid-Rui"));
        state.borrow_mut().iphones = vec![iphone("Ana")];
        let (rows, index) = iphone_rows(&state.borrow().iphones, state.borrow().run_iphone.as_ref());
        assert_eq!((rows.len(), index), (3, 2));
        assert_eq!(for_run(&state).as_deref(), Some("udid-Rui"));
        chosen(&state, 0);
        assert_eq!(for_run(&state), None);
        state.borrow_mut().run_target = aylis_tools::Target::Desktop;
        assert_eq!(for_run(&state), None);
    }

    fn device(serial: &str, state: &str) -> AndroidDevice {
        AndroidDevice { serial: serial.into(), model: String::new(), state: state.into() }
    }

    #[test]
    fn the_chosen_device_stays_while_adb_sees_it() {
        let list = vec![device("A", "offline"), device("B", "device")];
        assert_eq!(choose(None, &list).as_deref(), Some("B"), "o primeiro pronto");
        assert_eq!(choose(Some("A".into()), &list).as_deref(), Some("A"), "offline continua escolhido");
        assert_eq!(choose(Some("C".into()), &list).as_deref(), Some("B"), "sumiu: o primeiro pronto");
        assert_eq!(choose(Some("C".into()), &[]).as_deref(), Some("C"), "sem nenhum, fica o de antes");
    }
}
