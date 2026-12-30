//! As imagens da IDE no README (`docs/imagens/ide-*.png`), desenhadas sem janela:
//! `cargo run -p aylis-ide --example readme_images [pasta]`. Rode depois de mudar a aparência da IDE.

use std::path::{Path, PathBuf};

use aylis_core::ComponentId;
use aylis_ide::document::Document;
use aylis_ide::state::shared;
use aylis_ide::{actions, app, gallery};

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::args().nth(1).map_or_else(|| root.join("docs/imagens"), PathBuf::from);
    // Sempre numa cópia: abrir o código gera de novo, e o aparelho fica gravado no projeto.
    let copy = std::env::temp_dir().join(format!("aylis_readme_{}", std::process::id()));
    let project = |name: &str| {
        copy_dir(&root.join("examples").join(name), &copy.join(name));
        copy.join(name).join(format!("{name}.aylisproj"))
    };

    // O designer com um cadastro: os dados, os componentes não visuais embaixo.
    let mut erp = Ide::open(&project("ERP"));
    actions::open_project_form(&erp.ide.state, "frmRhFuncionariosCad");
    erp.save(&out, "ide-erp");

    let mut code = Ide::open(&project("Calculadora"));
    let state = code.ide.state.clone();
    actions::open_code(&mut code.ide.ui, &state, Some("tecla_click"));
    state.borrow_mut().code_view = true;
    state.borrow_mut().status = "Código do frmCalculadora".into();
    code.save(&out, "ide-codigo");

    // A tela na moldura de um celular.
    let mut landing = Ide::open(&project("Landing"));
    landing.ide.state.borrow_mut().doc.show_device(aylis_core::devices::parse("iPhone 15"));
    landing.save(&out, "ide-celular");

    let (state, ids) = (landing.ide.state.clone(), landing.ide.ids.clone());
    let form = gallery::open(&mut landing.ide.ui, &state, &ids);
    let ui = &mut landing.ide.ui;
    let mut all = vec![form];
    let mut i = 0;
    while i < all.len() {
        all.extend(ui.children(all[i]).iter().copied());
        i += 1;
    }
    let search = all.into_iter().find(|&id| ui.class_name(id) == Some("Edit")).expect("a busca da galeria");
    let _ = ui.set_prop(search, "text", "chart");
    ui.fire(search, "on_change", &aylis_core::EventArgs::Text("chart".into()));
    landing.save_form(form, &out, "ide-galeria");
    let _ = std::fs::remove_dir_all(&copy);
}

struct Ide {
    ide: app::Ide,
}

impl Ide {
    fn open(project: &Path) -> Ide {
        let state = shared(Document::new());
        let mut ide = app::build(state.clone());
        ide.ui.services_mut().text = Some(Box::new(aylis_skia::SkiaRenderer::new().text_service()));
        actions::open_recent(&mut ide.ui, &state, &ide.ids, project);
        Ide { ide }
    }

    fn save(&mut self, out: &Path, name: &str) {
        let form = self.ide.form;
        self.save_form(form, out, name);
    }

    fn save_form(&mut self, form: ComponentId, out: &Path, name: &str) {
        let ui = &mut self.ide.ui;
        // O form em edição mede o texto com a mesma fonte com que é desenhado.
        {
            let doc = &mut self.ide.state.borrow_mut().doc;
            doc.ui.services_mut().text = Some(Box::new(aylis_skia::SkiaRenderer::new().text_service()));
            doc.ui.layout();
        }
        // Duas vezes: a segunda já com as medidas da primeira.
        for _ in 0..2 {
            app::refresh(ui, &self.ide.state, &self.ide.ids);
            ui.layout();
            ui.advance(1.0);
        }
        let (w, h) = ui.control(form).map_or((1440.0, 900.0), |c| (c.width(), c.height()));
        let background = ui.theme().color("background");
        // O destaque do código avança a cada pintura, com prazo: desenha até a imagem não mudar
        // mais, senão o código e o minimapa saem sem cor.
        let renderer = aylis_skia::SkiaRenderer::new();
        let mut draw = || renderer.render_png(w as u32, h as u32, 1.0, background, |c| ui.paint(form, c)).expect("PNG");
        let mut png = draw();
        for _ in 0..500 {
            let next = draw();
            if next == png {
                break;
            }
            png = next;
        }
        let file = out.join(format!("{name}.png"));
        std::fs::write(&file, png).expect("gravar a imagem");
        println!("{}", file.display());
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("pasta");
    for e in std::fs::read_dir(from).expect("ler").flatten() {
        let to = to.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &to) } else { std::fs::copy(e.path(), to).map(|_| ()).expect("copiar") }
    }
}
