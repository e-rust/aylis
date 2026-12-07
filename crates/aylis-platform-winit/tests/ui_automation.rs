//! O que o Narrador lê: uma janela real com um form de cadastro, lida pela UI Automation do
//! Windows (o mesmo caminho dos leitores de tela e das ferramentas de automação). Confere o
//! papel (o tipo de controle), o nome, o valor, o AutomationId (o nome do componente) e as
//! ações: escrever no campo, marcar a caixa, mover o deslizante, clicar no botão e mudar o foco.
//!
//! Abre uma janela, por isso fica fora da bateria do `test-all` (como o `input_under_posts`).
//! Não usa mouse nem teclado de verdade: tudo pelos padrões da UI Automation. O que só dá para
//! conferir ouvindo o leitor está no roteiro de `docs/testes-em-dispositivos.md`.
//!
//! ```text
//! cargo test -p aylis-platform-winit --features cpu --test ui_automation
//! ```

fn main() {
    #[cfg(windows)]
    windows_main::run();
}

#[cfg(windows)]
mod windows_main {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use aylis_controls::{Button, CheckBox, Edit, Form, Label, TrackBar};
    use aylis_core::{ComponentId, PropValue, Ui};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationRangeValuePattern, IUIAutomationTogglePattern,
        IUIAutomationValuePattern, ToggleState_On, TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_CONTROLTYPE_ID,
        UIA_EditControlTypeId, UIA_InvokePatternId, UIA_RangeValuePatternId, UIA_SliderControlTypeId, UIA_TextControlTypeId, UIA_TogglePatternId,
        UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::{BSTR, PCWSTR};

    const TITLE: &str = "aylis — UI Automation";

    /// Um controle como a UI Automation o vê.
    #[derive(Debug)]
    struct Seen {
        id: String,
        name: String,
        kind: UIA_CONTROLTYPE_ID,
    }

    /// O que o teste pede à interface e lê dela (pela thread da janela).
    #[derive(Default)]
    struct Shared {
        edit_text: String,
        checked: bool,
        track: f64,
        clicks: u32,
        focused: Option<String>,
    }

    fn element_by_id(automation: &IUIAutomation, root: &IUIAutomationElement, id: &str) -> windows::core::Result<Option<IUIAutomationElement>> {
        // SAFETY: chamadas COM sobre objetos vivos da UI Automation.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                if e.CurrentAutomationId()?.to_string() == id {
                    return Ok(Some(e));
                }
            }
            Ok(None)
        }
    }

    fn controls(automation: &IUIAutomation, root: &IUIAutomationElement) -> windows::core::Result<Vec<Seen>> {
        let mut out = Vec::new();
        // SAFETY: chamadas COM sobre objetos vivos da UI Automation.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                out.push(Seen { id: e.CurrentAutomationId()?.to_string(), name: e.CurrentName()?.to_string(), kind: e.CurrentControlType()? });
            }
        }
        Ok(out)
    }

    /// Espera a interface refletir o que a UI Automation pediu (as ações chegam pela thread
    /// da janela).
    fn wait(shared: &Mutex<Shared>, ok: impl Fn(&Shared) -> bool) -> bool {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            if ok(&shared.lock().unwrap()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        false
    }

    /// Lê e mexe na janela pela UI Automation; devolve as falhas (vazio: tudo certo).
    fn inspect(hwnd: HWND, shared: &Mutex<Shared>) -> windows::core::Result<Vec<String>> {
        let mut failures = Vec::new();
        // SAFETY: a COM desta thread (a do teste) e chamadas sobre objetos vivos dela.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(hwnd)?;
            // A árvore só é montada quando um cliente pede: espera chegar.
            let started = Instant::now();
            let mut seen = controls(&automation, &root)?;
            while !seen.iter().any(|s| s.id == "btnSalvar") && started.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(100));
                seen = controls(&automation, &root)?;
            }
            println!("ui_automation: {} elementos", seen.len());
            for s in &seen {
                println!("  {:?} {:?} ({})", s.id, s.name, s.kind.0);
            }
            let expect = [
                ("lblNome", UIA_TextControlTypeId, "Nome:"),
                ("edtNome", UIA_EditControlTypeId, "Seu nome"),
                ("chkTermos", UIA_CheckBoxControlTypeId, "Aceito os termos"),
                ("trkVolume", UIA_SliderControlTypeId, "Volume"),
                ("btnSalvar", UIA_ButtonControlTypeId, "Salvar"),
            ];
            for (id, kind, name) in expect {
                match seen.iter().find(|s| s.id == id) {
                    None => failures.push(format!("{id}: não aparece na árvore")),
                    Some(s) if s.kind != kind => failures.push(format!("{id}: tipo {} (esperado {})", s.kind.0, kind.0)),
                    Some(s) if s.name != name => failures.push(format!("{id}: nome {:?} (esperado {name:?})", s.name)),
                    _ => {}
                }
            }
            // Escrever no campo (o ValuePattern).
            if let Some(e) = element_by_id(&automation, &root, "edtNome")? {
                match e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                Err(err) => failures.push(format!("edtNome: sem ValuePattern ({err})")),
                Ok(value) => {
                value.SetValue(&BSTR::from("Ana"))?;
                if !wait(shared, |s| s.edit_text == "Ana") {
                    failures.push("edtNome: o SetValue não chegou ao campo".into());
                }
                std::thread::sleep(Duration::from_millis(300));
                let read = value.CurrentValue()?.to_string();
                if read != "Ana" {
                    failures.push(format!("edtNome: o valor lido é {read:?}"));
                }
                }
                }
            }
            // Marcar a caixa (o TogglePattern).
            if let Some(e) = element_by_id(&automation, &root, "chkTermos")? {
                match e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                Err(err) => failures.push(format!("chkTermos: sem TogglePattern ({err})")),
                Ok(toggle) => {
                toggle.Toggle()?;
                if !wait(shared, |s| s.checked) {
                    failures.push("chkTermos: o Toggle não marcou".into());
                }
                std::thread::sleep(Duration::from_millis(300));
                if toggle.CurrentToggleState()? != ToggleState_On {
                    failures.push("chkTermos: o estado lido não é marcado".into());
                }
                }
                }
            }
            // O deslizante: o valor e o mínimo e máximo (o RangeValuePattern).
            if let Some(e) = element_by_id(&automation, &root, "trkVolume")? {
                match e.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId) {
                    Ok(range) => {
                        let (v, min, max) = (range.CurrentValue()?, range.CurrentMinimum()?, range.CurrentMaximum()?);
                        if (v, min, max) != (5.0, 0.0, 10.0) {
                            failures.push(format!("trkVolume: valor {v} de {min} a {max}"));
                        }
                        if range.SetValue(8.0).is_err() || !wait(shared, |s| s.track == 8.0) {
                            failures.push("trkVolume: o SetValue não moveu o deslizante".into());
                        }
                    }
                    Err(e) => failures.push(format!("trkVolume: sem RangeValuePattern ({e})")),
                }
            }
            // Clicar no botão (o InvokePattern).
            if let Some(e) = element_by_id(&automation, &root, "btnSalvar")? {
                match e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                Err(err) => failures.push(format!("btnSalvar: sem InvokePattern ({err})")),
                Ok(invoke) => {
                invoke.Invoke()?;
                if !wait(shared, |s| s.clicks == 1) {
                    failures.push("btnSalvar: o Invoke não clicou".into());
                }
                }
                }
                // O foco pela UI Automation (o leitor anda pelos controles assim).
                e.SetFocus()?;
                if !wait(shared, |s| s.focused.as_deref() == Some("btnSalvar")) {
                    failures.push("btnSalvar: o SetFocus não moveu o foco".into());
                }
                std::thread::sleep(Duration::from_millis(300));
                let focused = automation.GetFocusedElement()?.CurrentAutomationId()?.to_string();
                if focused != "btnSalvar" {
                    failures.push(format!("o elemento com foco lido é {focused:?}"));
                }
            }
        }
        Ok(failures)
    }

    pub fn run() {
        let mut ui = Ui::new();
        aylis_controls::register(&mut ui);
        let form = ui.add_root(Form::new(TITLE, 420.0, 320.0));
        let add = |ui: &mut Ui, id: ComponentId, name: &str, y: f32, h: f32| {
            ui.set_name(id, name).unwrap();
            ui.control_mut(id).unwrap().set_rect(16.0, y, 300.0, h);
            id
        };
        let label = ui.add(Label::new("Nome:"), form);
        add(&mut ui, label, "lblNome", 16.0, 22.0);
        let edit = ui.add(Edit::new(""), form);
        add(&mut ui, edit, "edtNome", 40.0, 28.0);
        ui.set_prop(edit, "placeholder", "Seu nome").unwrap();
        let check = ui.add(CheckBox::new("Aceito os termos"), form);
        add(&mut ui, check, "chkTermos", 80.0, 24.0);
        let track = ui.add(TrackBar::new(5.0, 0.0, 10.0), form);
        add(&mut ui, track, "trkVolume", 116.0, 28.0);
        ui.control_mut(track).unwrap().set_accessible_name("Volume");
        let button = ui.add(Button::new("Salvar"), form);
        add(&mut ui, button, "btnSalvar", 160.0, 32.0);

        let shared: Arc<Mutex<Shared>> = Arc::default();
        let clicks = Arc::new(AtomicU32::new(0));
        let c = clicks.clone();
        ui.on(button, "on_click", move |_, _, _| {
            c.fetch_add(1, Ordering::Relaxed);
        });
        let names = [(edit, "edtNome"), (check, "chkTermos"), (track, "trkVolume"), (button, "btnSalvar")];
        // O estado da interface, lido na thread da janela (o teste roda noutra).
        let read = move |ui: &mut Ui, s: &Mutex<Shared>| {
            let mut s = s.lock().unwrap();
            s.edit_text = match ui.get_prop(edit, "text") {
                Ok(PropValue::String(t)) => t,
                _ => String::new(),
            };
            s.checked = ui.get_prop(check, "checked") == Ok(PropValue::Bool(true));
            s.track = ui.get_prop(track, "value").ok().and_then(|v| v.to_f64().ok()).unwrap_or(0.0);
            s.clicks = clicks.load(Ordering::Relaxed);
            s.focused = ui.focused(form).and_then(|f| names.iter().find(|(id, _)| *id == f).map(|(_, n)| n.to_string()));
        };

        let outcome: Arc<Mutex<Option<Result<Vec<String>, String>>>> = Arc::default();
        let (out, poster, s) = (outcome.clone(), ui.poster(), shared.clone());
        let (refresh, state) = (ui.poster(), shared.clone());
        std::thread::spawn(move || {
            let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
            let started = Instant::now();
            let hwnd = loop {
                // SAFETY: o título é uma string UTF-16 terminada em zero que vive até o fim do laço.
                if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }
                    && !h.is_invalid()
                {
                    break Some(HWND(h.0));
                }
                if started.elapsed() > Duration::from_secs(30) {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let pump = Arc::new(AtomicBool::new(true));
            let p = pump.clone();
            std::thread::spawn(move || {
                while p.load(Ordering::Relaxed) {
                    let (state, read) = (state.clone(), read.clone());
                    refresh.post(move |ui| read(ui, &state));
                    std::thread::sleep(Duration::from_millis(30));
                }
            });
            let result = match hwnd {
                Some(hwnd) => inspect(hwnd, &s).map_err(|e| e.to_string()),
                None => Err("a janela do teste não apareceu".into()),
            };
            pump.store(false, Ordering::Relaxed);
            *out.lock().unwrap() = Some(result);
            poster.post(|ui| ui.request_close());
        });

        aylis_platform_winit::run(ui, form).expect("o laço da janela");
        match outcome.lock().unwrap().take() {
            Some(Ok(failures)) => assert!(failures.is_empty(), "a UI Automation:\n  {}", failures.join("\n  ")),
            Some(Err(e)) => panic!("a UI Automation falhou: {e}"),
            None => panic!("o laço acabou antes da conferência"),
        }
    }
}
