//! As imagens do disco (`images_folder`): desligadas por padrão, lidas noutra thread, e a altura do
//! `auto_size` refeita quando a imagem chega.

use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::{Align, Ui};
use aylis_markdown::Markdown;

/// Um PNG de 40 × 200, gravado na pasta do teste.
fn picture(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("a foto.png"), aylis_skia::encode_png(&[200u8; 40 * 200 * 4], 40, 200).unwrap()).unwrap();
}

fn height(text: &str, folder: &str, design: bool) -> f32 {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("F", 400.0, 600.0));
    ui.show(form).unwrap();
    ui.set_design_mode(design);
    let mut page = Markdown::default();
    page.text = text.into();
    page.images_folder = folder.into();
    let page = ui.add(page, form);
    ui.control_mut(page).unwrap().set_align(Align::Top).set_auto_size(true);
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(600) {
        ui.layout();
        renderer.render_png(400, 600, 1.0, ui.theme().color("background"), |c| ui.paint(form, c)).unwrap();
        ui.process_posted();
        std::thread::sleep(Duration::from_millis(20));
    }
    ui.layout();
    ui.bounds(page).unwrap().height
}

#[test]
fn images_come_from_the_disk_only_with_the_folder() {
    let dir = std::env::temp_dir().join(format!("aylis_markdown_images_{}", std::process::id()));
    picture(&dir);
    let folder = dir.display().to_string();
    let full = format!("![x]({}/a%20foto.png)", folder.replace('\\', "/"));
    assert!(height("![x](a%20foto.png)", &folder, false) > 200.0, "da pasta");
    assert!(height(&full, "X:/outra", false) > 200.0, "um caminho completo, de qualquer lugar");
    assert!(height(&full, "", false) < 100.0, "desligado por padrão");
    assert!(height(&full, &folder, true) < 100.0, "no designer, o disco não é lido");
    assert!(height("![x](falta.png)", &folder, false) < 100.0);
    std::fs::remove_dir_all(&dir).unwrap();
}
