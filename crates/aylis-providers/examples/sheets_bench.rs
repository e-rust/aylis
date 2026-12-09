//! Quanto custa abrir uma planilha grande no `DocViewer`: um XLSX de 200 mil linhas × 8
//! colunas (números, textos e datas, com cabeçalho formatado, faixas coloridas e células
//! mescladas), lido pelo provedor padrão e aberto no visualizador (a leitura e a primeira
//! pintura). Rode em release:
//!
//! `cargo run --release -p aylis-providers --example sheets_bench [linhas]`
//!
//! Os números vão para `medicoes/docview_planilha.json` (à mão, com o antes e o depois).

use std::time::Instant;

use aylis_core::pages::RecordingCanvas;
use aylis_core::{ComponentId, Ui};
use aylis_docview::DocViewer;
use rust_xlsxwriter::{Color, Format, Workbook};

fn sheet(rows: u32) -> Vec<u8> {
    let mut book = Workbook::new();
    let ws = book.add_worksheet();
    let head = Format::new().set_bold().set_background_color(Color::RGB(0x1F4E78)).set_font_color(Color::White);
    let band = Format::new().set_background_color(Color::RGB(0xDDEBF7));
    let money = Format::new().set_num_format("#,##0.00").set_italic();
    ws.merge_range(0, 0, 0, 7, "Relatório de vendas", &head).unwrap();
    for c in 0..8u16 {
        ws.write_with_format(1, c, format!("Coluna {c}"), &head).unwrap();
        ws.set_column_width(c, 14 + c as u32).unwrap();
    }
    for r in 2..rows + 2 {
        ws.write_number(r, 0, f64::from(r)).unwrap();
        ws.write_string(r, 1, format!("Cliente {}", r % 977)).unwrap();
        ws.write_number_with_format(r, 2, f64::from(r) * 1.5, &money).unwrap();
        ws.write_string(r, 3, if r % 2 == 0 { "Pago" } else { "Aberto" }).unwrap();
        ws.write_number(r, 4, f64::from(r % 1000) / 7.0).unwrap();
        if r % 10 == 0 {
            ws.write_string_with_format(r, 5, "destaque", &band).unwrap();
        } else {
            ws.write_string(r, 5, "normal").unwrap();
        }
        ws.write_number(r, 6, f64::from(r % 50)).unwrap();
        ws.write_string(r, 7, format!("obs {r}")).unwrap();
    }
    book.save_to_buffer().unwrap()
}

fn best<T>(runs: usize, mut f: impl FnMut() -> T) -> f64 {
    (0..runs)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(f());
            t.elapsed().as_secs_f64() * 1000.0
        })
        .fold(f64::MAX, f64::min)
}

fn main() {
    let rows: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(200_000);
    let bytes = sheet(rows);
    let dir = std::env::temp_dir().join("aylis-sheets-bench");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("grande.xlsx");
    std::fs::write(&file, &bytes).unwrap();
    println!("planilha: {rows} linhas × 8 colunas, {:.1} MB", bytes.len() as f64 / 1e6);

    let read = best(5, || read_model(&bytes));
    println!("leitura do modelo: {read:.0} ms (o melhor de 5)");

    let open = best(3, || {
        let mut ui = Ui::new();
        install(&mut ui);
        let id: ComponentId = ui.add_root(DocViewer::new(file.display().to_string()));
        ui.control_mut(id).unwrap().set_rect(0.0, 0.0, 1200.0, 800.0);
        ui.set_prop(id, "async_load", false).unwrap();
        ui.layout();
        DocViewer::load(&mut ui, id);
        ui.paint(id, &mut RecordingCanvas::new(None));
        ui.get::<DocViewer>(id).unwrap().page_count()
    });
    println!("abrir no DocViewer e pintar: {open:.0} ms (o melhor de 3)");
}

/// A leitura do modelo pelo provedor padrão de planilhas (valores, estilos, mesclas, larguras).
fn read_model(bytes: &[u8]) -> usize {
    use aylis_providers::docs::calamine_sheets::{MAX_SHEETS, read_workbook};
    read_workbook(bytes, "xlsx", MAX_SHEETS).unwrap().sheets[0].rows.len()
}

fn install(ui: &mut Ui) {
    aylis_providers::install_documents(ui);
}
