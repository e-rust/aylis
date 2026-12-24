//! O foco do teclado ao esconder ou liberar um `WebView` que o tinha: 2,5 s depois de carregar,
//! a página põe o cursor num campo sozinha (com o app em primeiro plano, o WebView2 toma o foco
//! do sistema sem clique); 1,5 s depois o WebView some, e as teclas têm de voltar ao `Edit` do
//! form. Escreve no console onde está o foco do sistema (`GetFocus`) antes e depois, e cada texto
//! que o `Edit` recebe.
//!
//! ```text
//! cargo run -p aylis-platform-winit --features webview --example webview_focus -- [--free | --click | --set-focus] [--close N]
//! ```
//!
//! `--set-focus` deixa o WebView à vista e chama `ui.set_focus(edit)`, como o app que leva o cursor
//! da página para um campo dele. `--free` libera o WebView em vez de escondê-lo; `--click` o deixa à vista e clica no `Edit` (as
//! mensagens do clique vão só à janela do exemplo): o teclado também tem de voltar ao form. Para conferir com o teclado simulado: clique
//! no `Edit` (o app vai para a frente), espere o `passo:` e digite.

use aylis_core::*;
use aylis_webview::WebView;

const PAGE: &str = r#"<!doctype html>
<html><body style="font-family: Segoe UI, sans-serif; margin: 24px">
<p>O campo abaixo ganha o cursor sozinho.</p>
<input id="campo" style="width: 90%; height: 120px">
<script>
window.addEventListener('load', () => setTimeout(() => {
  document.getElementById('campo').focus();
  window.ipc.postMessage('campo com foco');
}, 2500));
</script>
</body></html>"#;

/// Onde está o foco do teclado do sistema, visto da thread da interface.
fn system_focus() -> &'static str {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
        // SAFETY: só leituras de janelas; todas aceitam a janela nula.
        unsafe {
            let focus = GetFocus();
            if focus.is_invalid() {
                "nenhuma janela desta thread"
            } else if focus == GetAncestor(focus, GA_ROOT) {
                "a janela do form"
            } else {
                "uma janela filha (a vista)"
            }
        }
    }
    #[cfg(not(windows))]
    "(só no Windows)"
}

/// Põe o foco do sistema na vista, como um clique na página (sem o app em primeiro plano, a
/// página não o toma sozinha).
fn focus_the_view() {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GW_CHILD, GetAncestor, GetWindow};
        // SAFETY: só janelas da thread da interface; a vista é a única filha do form.
        unsafe {
            if let Ok(view) = GetWindow(GetAncestor(GetFocus(), GA_ROOT), GW_CHILD) {
                let _ = SetFocus(Some(view));
            }
        }
    }
}

/// Um clique no `Edit` do form, pelas mensagens da janela (o mouse do computador não anda).
fn click_the_edit() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};
        let at = LPARAM(40 | (14 << 16));
        // SAFETY: mensagens simples à janela do próprio exemplo, sem ponteiros.
        unsafe {
            let form = GetAncestor(GetFocus(), GA_ROOT);
            let _ = PostMessageW(Some(form), WM_MOUSEMOVE, WPARAM(0), at);
            let _ = PostMessageW(Some(form), WM_LBUTTONDOWN, WPARAM(1), at);
            let _ = PostMessageW(Some(form), WM_LBUTTONUP, WPARAM(0), at);
        }
    }
}

fn say(text: String) {
    println!("{text}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let free = args.iter().any(|a| a == "--free");
    let click = args.iter().any(|a| a == "--click");
    let set_focus = args.iter().any(|a| a == "--set-focus");
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_webview::register(&mut ui);
    let form = ui.create("Form", None)?;
    ui.set_prop(form, "caption", "webview_focus")?;
    ui.set_prop(form, "width", 640.0)?;
    ui.set_prop(form, "height", 420.0)?;
    let edit = ui.create("Edit", Some(form))?;
    ui.set_prop(edit, "align", "top")?;
    ui.on(edit, "on_change", move |ui, e, _| say(format!("texto: {:?}", ui.get_prop(e, "text").map(|v| format!("{v:?}")).unwrap_or_default())));
    let mut web = WebView::new("");
    web.load_html(PAGE);
    let web = ui.add(web, form);
    ui.control_mut(web).unwrap().set_align(Align::Client);
    ui.set_focus(edit);
    ui.on(web, "on_message", move |ui, _, args| {
        let EventArgs::Text(text) = args else { return };
        say(format!("página: {text}"));
        if click || set_focus {
            focus_the_view();
        }
        ui.set_timeout(1000, move |_| say(format!("foco antes: {}", system_focus())));
        ui.set_timeout(1500, move |ui| {
            if click {
                click_the_edit();
                say("passo: clique no Edit".into());
            } else if set_focus {
                say(format!("passo: set_focus = {}", ui.set_focus(edit)));
            } else if free {
                ui.free(web);
                say("passo: liberado".into());
            } else {
                let _ = ui.set_prop(web, "visible", false);
                say("passo: escondido".into());
            }
        });
        ui.set_timeout(2000, move |_| say(format!("foco depois: {}", system_focus())));
    });
    if let Some(ms) = args.iter().position(|a| a == "--close").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<u64>().ok()) {
        ui.set_timeout(ms, |ui| ui.request_close());
    }
    aylis_platform_winit::run(ui, form)?;
    Ok(())
}
