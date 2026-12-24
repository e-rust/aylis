//! Quanto da placa de vídeo está em uso por todos os programas ([`gpu_usage`]): o contador
//! `GPU Engine` do Windows e o `gpu_busy_percent` do Linux. Nada roda entre uma consulta e outra.

/// O uso da placa de vídeo mais ocupada, de 0 a 100, desde a consulta anterior: o do motor mais
/// usado dela, como no Gerenciador de Tarefas. -1 enquanto não há leitura (a primeira consulta só
/// liga o contador, o que o Windows leva uns décimos de segundo para fazer) e onde o sistema não
/// diz (o macOS, o celular, o navegador e, no Linux, o driver sem o `gpu_busy_percent`).
pub fn gpu_usage() -> f64 {
    imp::read().unwrap_or(-1.0)
}

/// O motor mais ocupado: soma os processos de cada motor (a instância é
/// `pid_<pid>_luid_<placa>_phys_<n>_eng_<n>_engtype_<tipo>`) e fica com o maior.
#[cfg_attr(not(windows), allow(dead_code))]
fn busiest(samples: &[(String, f64)]) -> f64 {
    let mut engines: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
    for (name, value) in samples {
        let Some((_, engine)) = name.split_once("_luid_") else { continue };
        // Uma instância é um motor de um processo: acima de 100% é leitura quebrada do driver.
        if (0.0..=100.5).contains(value) {
            *engines.entry(engine).or_default() += value;
        }
    }
    engines.into_values().fold(0.0, f64::max).min(100.0)
}

#[cfg(windows)]
mod imp {
    use std::sync::Mutex;
    use windows::Win32::System::Performance::{
        PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
        PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    };
    use windows::core::w;

    /// O `PDH_FMT_NOCAP100` (o crate não o exporta).
    const NO_CAP: u32 = 0x8000;

    enum State {
        Closed,
        Opening,
        /// O Windows não publica o contador nesta máquina.
        Missing,
        Open(Query),
    }

    struct Query {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
    }

    // SAFETY: a consulta do PDH vale em qualquer thread; o `Mutex` deixa uma de cada vez.
    unsafe impl Send for Query {}

    impl Drop for Query {
        fn drop(&mut self) {
            // SAFETY: a consulta é só deste objeto.
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    static STATE: Mutex<State> = Mutex::new(State::Closed);

    pub fn read() -> Option<f64> {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        match &*state {
            State::Closed => {
                *state = State::Opening;
                // Abrir leva uns 400 ms: numa thread, para não parar a tela.
                let opened = std::thread::Builder::new().name("aylis-gpu-usage".into()).spawn(|| {
                    let next = open().map_or(State::Missing, State::Open);
                    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = next;
                });
                if opened.is_err() {
                    *state = State::Closed;
                }
                None
            }
            State::Opening | State::Missing => None,
            State::Open(query) => sample(query),
        }
    }

    fn open() -> Option<Query> {
        // SAFETY: a consulta e o contador são locais; o caminho termina em zero.
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut query = Query { query, counter: PDH_HCOUNTER::default() };
            if PdhAddEnglishCounterW(query.query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut query.counter) != 0 {
                return None;
            }
            // A primeira leitura é a base da média.
            PdhCollectQueryData(query.query);
            Some(query)
        }
    }

    fn sample(query: &Query) -> Option<f64> {
        let format = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP);
        let (mut size, mut count) = (0u32, 0u32);
        // SAFETY: a primeira chamada diz o tamanho; o buffer tem pelo menos esse tamanho e o
        // alinhamento dos itens, e os nomes apontam para dentro dele, que vive até o fim.
        unsafe {
            if PdhCollectQueryData(query.query) != 0 || PdhGetFormattedCounterArrayW(query.counter, format, &mut size, &mut count, None) != PDH_MORE_DATA {
                return None;
            }
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()).max(1)];
            if PdhGetFormattedCounterArrayW(query.counter, format, &mut size, &mut count, Some(items.as_mut_ptr())) != 0 {
                return None;
            }
            let samples: Vec<(String, f64)> = items
                .iter()
                .take(count as usize)
                .filter(|i| i.FmtValue.CStatus == 0 && !i.szName.is_null())
                .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
                .collect();
            Some(super::busiest(&samples))
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    pub fn read() -> Option<f64> {
        std::fs::read_dir("/sys/class/drm")
            .ok()?
            .flatten()
            .filter_map(|card| std::fs::read_to_string(card.path().join("device/gpu_busy_percent")).ok()?.trim().parse::<f64>().ok())
            .reduce(f64::max)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn read() -> Option<f64> {
        None
    }
}
