//! O EmojiPicker e as bandeiras de países (`aylis_core::emoji_flags`), com as fontes de verdade:
//! no Windows, a do sistema não as tem e o seletor as esconde (antes, mostrava as duas letras);
//! com a fonte de bandeiras do Aylis, aparecem todas as que ela tem. Num processo à parte: a
//! escolha e a fonte valem para o processo inteiro.
#![cfg(windows)]

use aylis_controls::*;
use aylis_core::emoji_flags::{EmojiFlags, is_flag, set_emoji_flags};
use aylis_core::*;

/// Quantas bandeiras o seletor mostra, depois de pintar (a consulta das fontes é na pintura).
fn shown(ui: &mut Ui, form: ComponentId, picker: ComponentId, renderer: &aylis_skia::SkiaRenderer, name: &str) -> usize {
    ui.layout();
    let background = ui.theme().color("background");
    let png = renderer.render_png(400, 400, 1.0, background, |c| ui.paint(form, c)).unwrap();
    std::fs::write(format!("{}/picker_flags_{name}.png", env!("CARGO_TARGET_TMPDIR")), png).unwrap();
    let sections = ui.get::<EmojiPicker>(picker).unwrap().sections();
    sections.iter().flat_map(|(_, items)| items).filter(|e| is_flag(e)).count()
}

#[test]
fn the_picker_shows_only_the_flags_that_are_drawn() {
    let all = emoji_list().iter().filter(|e| is_flag(e.emoji)).count();
    assert!(all > 250, "{all}");
    let renderer = aylis_skia::SkiaRenderer::new();
    let d2d = aylis_d2d::D2dRenderer::new().unwrap();
    for (engine, service) in [("skia", Box::new(renderer.text_service()) as Box<dyn TextService>), ("d2d", Box::new(d2d.text_service()))] {
        set_emoji_flags(EmojiFlags::System);
        let mut ui = Ui::new();
        let form = ui.add_root(Form::new("e", 400.0, 400.0));
        let picker = ui.add(EmojiPicker::default(), form);
        ui.control_mut(picker).unwrap().set_align(Align::Client);
        ui.services_mut().text = Some(service);
        ui.set_prop(picker, "filter", "bandeira").unwrap();
        ui.set_prop(picker, "max_results", 0i64).unwrap();
        assert_eq!(shown(&mut ui, form, picker, &renderer, &format!("{engine}_system")), 0, "{engine}: a do Windows não tem nenhuma");
        // Quem quer as letras desliga o `hide_unsupported`.
        ui.set_prop(picker, "hide_unsupported", false).unwrap();
        assert!(shown(&mut ui, form, picker, &renderer, &format!("{engine}_letters")) > 200);
        ui.set_prop(picker, "hide_unsupported", true).unwrap();

        // Trocada em execução, a escolha vale na pintura seguinte. Falta só a de Sark.
        aylis_core::fonts::register(include_bytes!("../../../resources/fonts/twemojiflags/TwemojiFlags.ttf").to_vec());
        set_emoji_flags(EmojiFlags::Embedded);
        ui.set_prop(picker, "filter", "").unwrap();
        assert_eq!(shown(&mut ui, form, picker, &renderer, &format!("{engine}_all")), all - 1, "{engine}");
        ui.set_prop(picker, "filter", "bandeira").unwrap();
        shown(&mut ui, form, picker, &renderer, &format!("{engine}_embedded"));
    }
}
