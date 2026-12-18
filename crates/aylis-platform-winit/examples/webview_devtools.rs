//! O protocolo do DevTools (CDP) pela própria vista do `WebView`, sem abrir porta (só no
//! Windows): liga os eventos de console e de rede, roda uma expressão na página e escreve no
//! console tudo o que volta.
//!
//! ```text
//! cargo run -p aylis-platform-winit --features webview --example webview_devtools -- [--close 6000]
//! ```

use aylis_core::*;
use aylis_webview::WebView;

const PAGE: &str = r#"<!doctype html>
<html><body style="font-family: Segoe UI, sans-serif; margin: 24px">
<p>Página de teste do DevTools.</p>
<script>
setTimeout(() => {
  console.log('olá do console', 42);
  fetch('https://example.com/?aylis').catch(() => {});
}, 1500);
</script>
</body></html>"#;

fn say(text: String) {
    println!("{text}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_webview::register(&mut ui);
    let form = ui.create("Form", None)?;
    ui.set_prop(form, "caption", "webview_devtools")?;
    ui.set_prop(form, "width", 640.0)?;
    ui.set_prop(form, "height", 420.0)?;
    let mut web = WebView::new("");
    web.load_html(PAGE);
    let web = ui.add(web, form);
    ui.control_mut(web).unwrap().set_align(Align::Client);
    let started = std::cell::Cell::new(false);
    ui.on(web, "on_load", move |ui, sender, _| {
        if started.replace(true) {
            return;
        }
        // Os eventos de um domínio só vêm depois do `enable` dele.
        if let Some(view) = ui.get::<WebView>(sender) {
            view.devtools_subscribe("Runtime.consoleAPICalled");
            view.devtools_subscribe("Network.requestWillBeSent");
        }
        WebView::devtools_call(ui, sender, "Runtime.enable", "");
        WebView::devtools_call(ui, sender, "Network.enable", "");
        let call = WebView::devtools_call(ui, sender, "Runtime.evaluate", r#"{"expression": "document.title = 'CDP'; 6 * 7", "returnByValue": true}"#);
        say(format!("chamada: {call:?}"));
        WebView::devtools_call(ui, sender, "Metodo.inexistente", "");
    });
    ui.on(web, "on_devtools_result", |_, _, args| say(format!("resposta: {}", args.text().unwrap_or_default())));
    ui.on(web, "on_devtools_event", |_, _, args| {
        let text = args.text().unwrap_or_default();
        say(format!("evento: {}", text.chars().take(160).collect::<String>()));
    });
    if let Some(ms) = args.iter().position(|a| a == "--close").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<u64>().ok()) {
        ui.set_timeout(ms, |ui| ui.request_close());
    }
    aylis_platform_winit::run(ui, form)?;
    Ok(())
}
