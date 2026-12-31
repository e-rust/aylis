//! Ferramentas → Opções da IDE: as abas e os campos de cada ferramenta.

use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{app, options};

#[test]
fn the_options_screen_has_a_tab_per_language_and_mcp() {
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    options::open(&mut ide.ui, &state, &ide.ids);
    let ui = &mut ide.ui;
    let form = ui.find("frmOpcoesIde").expect("a tela abriu");
    let mut all = vec![form];
    let mut i = 0;
    while i < all.len() {
        all.extend(ui.children(all[i]).iter().copied());
        i += 1;
    }
    let tabs: Vec<String> = all
        .iter()
        .filter_map(|&c| ui.get::<aylis_controls::TabItem>(c).map(|t| t.caption.clone()))
        .collect();
    for wanted in ["Geral", "Publicação", "Editor externo", "Rust", "MCP", "Pacotes"] {
        assert!(tabs.iter().any(|t| t == wanted), "falta a aba {wanted}: {tabs:?}");
    }
    for gone in ["TypeScript", "C#", "Java", "Go", "C++", "Pascal", "Rust e Python"] {
        assert!(!tabs.iter().any(|t| t == gone), "sobrou a aba {gone}: {tabs:?}");
    }
    // A assinatura de código, só no Windows (o certificado da máquina, nunca do projeto).
    assert_eq!(tabs.iter().any(|t| t == options::SIGNING_TAB), cfg!(windows), "{tabs:?}");
    let buttons: Vec<String> = all.iter().filter_map(|&c| ui.get::<aylis_controls::Button>(c).map(|b| b.text.clone())).collect();
    assert!(buttons.iter().any(|b| b == "Configurar o Claude Code"), "{buttons:?}");
    assert!(buttons.iter().any(|b| b == "Gerar novo token"), "{buttons:?}");
    assert!(buttons.iter().any(|b| b == "Limpar agora"), "a pasta de compilação, na aba do Rust: {buttons:?}");
    assert!(buttons.iter().any(|b| b == "Testar as origens"), "as origens dos pacotes: {buttons:?}");
    // O Linux do WSL, só com uma distribuição instalada.
    assert_eq!(buttons.iter().any(|b| b == "Limpar o Linux"), aylis_tools::wsl_disk::current().is_some(), "{buttons:?}");

    // Todas as abas à vista, inteiras, sem rolar a barra (a Pacotes ficava escondida à direita).
    {
        use aylis_core::AccessibleItems;
        let renderer = aylis_skia::SkiaRenderer::new();
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        ui.layout();
        let (w, h) = ui.control(form).map_or((800.0, 600.0), |cb| (cb.width(), cb.height()));
        let _ = renderer.render_png(w as u32, h as u32, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
        let tab_control = all.iter().copied().find(|&c| ui.get::<aylis_controls::TabControl>(c).is_some()).unwrap();
        let items = ui.get::<aylis_controls::TabControl>(tab_control).unwrap().access_items(ui, tab_control);
        // Nas coordenadas do controle.
        let (tw, th) = ui.laid_out_bounds(tab_control).map(|b| (b.width, b.height)).unwrap();
        assert_eq!(items.len(), tabs.len());
        for item in &items {
            let r = item.rect.unwrap_or_else(|| panic!("a aba {} não aparece", item.name));
            assert!(r.x >= -0.5 && r.y >= -0.5 && r.right() <= tw + 0.5 && r.bottom() <= th + 0.5, "a aba {} cortada: {r:?} (abas {tw} × {th})", item.name);
        }
    }

    // A captura (para conferir o visual): AYLIS_SHOTS=pasta.
    if let Ok(dir) = std::env::var("AYLIS_SHOTS") {
        let renderer = aylis_skia::SkiaRenderer::new();
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        for (caption, index) in [("Geral", "geral"), ("Editor externo", "editor"), ("Rust", "rust"), ("MCP", "mcp"), (options::SIGNING_TAB, "assinatura")] {
            let Some(n) = tabs.iter().position(|t| t == caption) else { continue };
            let tab_control = all.iter().copied().find(|&c| ui.get::<aylis_controls::TabControl>(c).is_some()).unwrap();
            aylis_controls::TabControl::select(ui, tab_control, n);
            ui.layout();
            let (w, h) = ui.control(form).map_or((800.0, 600.0), |cb| (cb.width(), cb.height()));
            let background = ui.theme().color("background");
            let png = renderer.render_png(w as u32, h as u32, 1.0, background, |c| ui.paint(form, c)).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("opcoes_{index}.png")), png).unwrap();
        }
    }
}

/// A fonte do código e o tamanho da interface, nas Opções → Geral: o OK aplica na hora (no editor
/// já aberto e no zoom do app), guarda para a próxima IDE, e o "Padrão" e o 100% desfazem.
#[test]
fn the_code_font_and_the_interface_scale_are_applied_and_remembered() {
    let file = std::env::temp_dir().join(format!("aylis-fonte-{}.rs", std::process::id()));
    std::fs::write(&file, "fn main() {}\n").unwrap();
    let state = shared(Document::new());
    let mut ide = app::build(state.clone());
    let ui = &mut ide.ui;
    let code = aylis_ide::codewindow::open(ui, &file, 1).unwrap();
    let font = |ui: &aylis_core::Ui, memo| ui.get_prop(memo, "font_size").ok().and_then(|v| v.to_f64().ok());
    let standard = font(ui, code.memo);
    let choose = |ui: &mut aylis_core::Ui, font: i64, scale: i64, button: &str| {
        options::open(ui, &state, &ide.ids);
        let form = ui.find("frmOpcoesIde").expect("a tela abriu");
        for (name, index) in [("cbxFonteCodigo", font), ("cbxTamanhoInterface", scale)] {
            let combo = ui.find(name).unwrap_or_else(|| panic!("{name}"));
            ui.set_prop(combo, "item_index", index).unwrap();
        }
        let mut all = vec![form];
        let mut i = 0;
        while i < all.len() {
            all.extend(ui.children(all[i]).iter().copied());
            i += 1;
        }
        let button = all.into_iter().find(|&c| ui.get::<aylis_controls::Button>(c).is_some_and(|b| b.text == button)).unwrap();
        ui.click(button);
        assert!(ui.find("frmOpcoesIde").is_none(), "fechou");
    };
    // 18 é o 11º da lista (Padrão, 8, 9...); 125% é o quinto.
    choose(ui, 11, 4, "Cancelar");
    assert_eq!((font(ui, code.memo), ui.zoom()), (standard, 1.0), "cancelar não muda nada");
    choose(ui, 11, 4, "OK");
    assert_eq!((font(ui, code.memo), ui.zoom()), (Some(18.0), 1.25));

    // Outra IDE: abre com os dois, e a tela mostra o escolhido.
    let mut again = app::build(shared(Document::new()));
    aylis_ide::actions::restore_layout(&mut again.ui, &again.ids);
    assert_eq!(again.ui.zoom(), 1.25);
    let reopened = aylis_ide::codewindow::open(&mut again.ui, &file, 1).unwrap();
    assert_eq!(font(&again.ui, reopened.memo), Some(18.0));
    options::open(&mut again.ui, &again.state, &again.ids);
    let shown = |name: &str| again.ui.find(name).and_then(|c| again.ui.get::<aylis_controls::ComboBox>(c)).map(|c| c.text().to_string());
    assert_eq!((shown("cbxFonteCodigo").as_deref(), shown("cbxTamanhoInterface").as_deref()), (Some("18"), Some("125%")));
    drop(again);

    choose(ui, 0, 2, "OK");
    assert_eq!((font(ui, code.memo), ui.zoom()), (standard, 1.0));
    assert_eq!((aylis_ide::actions::code_font_size(), aylis_ide::actions::interface_scale()), (0.0, 100));
    let _ = std::fs::remove_file(&file);
}
