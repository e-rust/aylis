//! A leitura de códigos de barras em Rust puro (o rxing), em todas as plataformas: o `RxingProvider`
//! e o que o `BarcodeScanner` usa sem provedor fora do celular.

use aylis_core::providers::*;
use aylis_core::Component;

/// Lê os códigos de barras do `BarcodeScanner` em Rust puro, igual em todas as plataformas. No
/// Windows, no Linux, no macOS e no navegador já é o padrão; no Android e no iPhone, ligue em
/// `provider` para usar no lugar do ML Kit.
#[derive(Default)]
pub struct RxingProvider;

impl Component for RxingProvider {
    fn class_name(&self) -> &'static str {
        "RxingProvider"
    }

    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ml(self))
    }
}

impl MlProvider for RxingProvider {
    fn runner(&self) -> MlRunner {
        std::sync::Arc::new(run)
    }
}

/// Só os códigos de barras; o resto o provedor não tem.
pub(super) fn run(request: MlRequest, job: &MlJob) -> Result<MlAnswer, String> {
    match request {
        MlRequest::Barcodes { image, formats } => read(&image, formats, job).map(MlAnswer::Barcodes),
        other => Err(other.unsupported()),
    }
}

#[cfg(not(feature = "barcode-reader"))]
fn read(_: &aylis_core::Image, _: BarcodeFormats, _: &MlJob) -> Result<Vec<ScannedBarcode>, String> {
    Err(aylis_core::messages::t("a leitura de códigos de barras ficou fora deste app: ligue a feature `barcode-reader` do aylis"))
}

#[cfg(feature = "barcode-reader")]
use reader::read;

#[cfg(feature = "barcode-reader")]
mod reader {
    use std::collections::HashSet;

    use aylis_core::Image;
    use aylis_core::messages::t;
    use aylis_core::providers::*;
    use rxing::common::HybridBinarizer;
    use rxing::{BinaryBitmap, DecodeHints, Luma8LuminanceSource, MultiFormatReader, Reader};

    /// O maior lado da primeira leitura: um código que ocupa um pedaço razoável da foto aparece bem
    /// nele, e uma foto de 12 megapixels não custa segundos.
    const FIRST_SIDE: u32 = 1600;
    /// Uma sobra menor que isto não tem código que se leia.
    const MIN_SIDE: u32 = 60;
    /// Quantas vezes a sobra em volta de um código é repartida de novo.
    const DEPTH: u32 = 4;

    /// A imagem em tons de cinza.
    struct Gray {
        width: u32,
        height: u32,
        data: Vec<u8>,
    }

    impl Gray {
        /// O transparente vale como papel branco.
        fn new((width, height, rgba): (u32, u32, Vec<u8>)) -> Self {
            let luma = |p: &[u8]| {
                let y = (p[0] as u32 * 77 + p[1] as u32 * 151 + p[2] as u32 * 28) >> 8;
                let a = p[3] as u32;
                ((y * a + 255 * (255 - a)) / 255) as u8
            };
            Self { width, height, data: rgba.chunks_exact(4).map(luma).collect() }
        }

        /// Reduzida `by` vezes, pela média (pular pixels desfaria as barras finas).
        fn reduced(&self, by: u32) -> Self {
            let (width, height) = (self.width / by, self.height / by);
            let mut data = Vec::with_capacity((width * height) as usize);
            for y in 0..height {
                for x in 0..width {
                    let sum: u32 = (0..by).flat_map(|dy| (0..by).map(move |dx| (dx, dy))).map(|(dx, dy)| self.data[((y * by + dy) * self.width + x * by + dx) as usize] as u32).sum();
                    data.push((sum / (by * by)) as u8);
                }
            }
            Self { width, height, data }
        }

        fn crop(&self, a: Area) -> Vec<u8> {
            (a.y..a.y + a.height).flat_map(|y| &self.data[(y * self.width + a.x) as usize..(y * self.width + a.x + a.width) as usize]).copied().collect()
        }
    }

    #[derive(Clone, Copy)]
    struct Area {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    }

    /// Um código achado: os cantos nos pixels da imagem lida.
    struct Found {
        text: String,
        format: BarcodeFormat,
        points: Vec<(f64, f64)>,
    }

    impl Found {
        fn bounds(&self) -> (f64, f64, f64, f64) {
            self.points.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)))
        }

        /// O código de linhas dá só a linha que foi lida: o mesmo texto acima ou abaixo dela, na mesma
        /// faixa, é o mesmo código, que assim ganha altura.
        fn same_as(&self, other: &Found) -> bool {
            let (a, b) = (self.bounds(), other.bounds());
            self.text == other.text && self.format == other.format && linear(self.format) && ((a.0 < b.2 && b.0 < a.2) || (a.1 < b.3 && b.1 < a.3))
        }
    }

    fn linear(format: BarcodeFormat) -> bool {
        use BarcodeFormat::*;
        matches!(format, Code128 | Code39 | Code93 | Codabar | Ean13 | Ean8 | Itf | UpcA | UpcE)
    }

    fn to_rxing(format: BarcodeFormat) -> Option<rxing::BarcodeFormat> {
        use rxing::BarcodeFormat as R;
        Some(match format {
            BarcodeFormat::Unknown => return None,
            BarcodeFormat::Code128 => R::CODE_128,
            BarcodeFormat::Code39 => R::CODE_39,
            BarcodeFormat::Code93 => R::CODE_93,
            BarcodeFormat::Codabar => R::CODABAR,
            BarcodeFormat::DataMatrix => R::DATA_MATRIX,
            BarcodeFormat::Ean13 => R::EAN_13,
            BarcodeFormat::Ean8 => R::EAN_8,
            BarcodeFormat::Itf => R::ITF,
            BarcodeFormat::Qr => R::QR_CODE,
            BarcodeFormat::UpcA => R::UPC_A,
            BarcodeFormat::UpcE => R::UPC_E,
            BarcodeFormat::Pdf417 => R::PDF_417,
            BarcodeFormat::Aztec => R::AZTEC,
        })
    }

    const ALL: [BarcodeFormat; 13] = [
        BarcodeFormat::Qr,
        BarcodeFormat::Ean13,
        BarcodeFormat::Code128,
        BarcodeFormat::Code39,
        BarcodeFormat::Code93,
        BarcodeFormat::Codabar,
        BarcodeFormat::DataMatrix,
        BarcodeFormat::Ean8,
        BarcodeFormat::Itf,
        BarcodeFormat::UpcA,
        BarcodeFormat::UpcE,
        BarcodeFormat::Pdf417,
        BarcodeFormat::Aztec,
    ];

    /// Os formatos que se procuram juntos (os de linhas dividem a leitura de cada linha).
    const GROUPS: [&[BarcodeFormat]; 4] = [
        &[
            BarcodeFormat::Ean13,
            BarcodeFormat::Ean8,
            BarcodeFormat::UpcA,
            BarcodeFormat::UpcE,
            BarcodeFormat::Code128,
            BarcodeFormat::Code39,
            BarcodeFormat::Code93,
            BarcodeFormat::Codabar,
            BarcodeFormat::Itf,
        ],
        &[BarcodeFormat::Qr],
        &[BarcodeFormat::DataMatrix],
        &[BarcodeFormat::Pdf417, BarcodeFormat::Aztec],
    ];

    pub fn read(image: &Image, formats: BarcodeFormats, job: &MlJob) -> Result<Vec<ScannedBarcode>, String> {
        let (width, height, pixels) = image.source().to_rgba8().ok_or_else(|| t("a imagem não abriu"))?;
        let full = Gray::new((width, height, pixels.into_owned()));
        if full.width == 0 || full.height == 0 || full.data.len() != (full.width as usize) * (full.height as usize) {
            return Err(t("a imagem não abriu"));
        }
        let wanted: Vec<BarcodeFormat> = if formats.is_empty() { ALL.to_vec() } else { formats.iter().collect() };
        let groups: Vec<DecodeHints> = GROUPS
            .iter()
            .map(|g| wanted.iter().filter(|f| g.contains(f)).filter_map(|f| to_rxing(*f)).collect::<HashSet<_>>())
            .filter(|formats| !formats.is_empty())
            .map(|formats| DecodeHints { TryHarder: Some(true), PossibleFormats: Some(formats), ..Default::default() })
            .collect();
        let by = full.width.max(full.height).div_ceil(FIRST_SIDE);
        let mut found = Vec::new();
        if by > 1 {
            found = search(&full.reduced(by), &groups, job);
            found.iter_mut().flat_map(|f| f.points.iter_mut()).for_each(|p| *p = (p.0 * by as f64, p.1 * by as f64));
        }
        // Um código pequeno numa foto grande só aparece no tamanho dela.
        if found.is_empty() {
            found = search(&full, &groups, job);
        }
        Ok(found.into_iter().map(barcode).collect())
    }

    /// Cada grupo de formatos procura por conta própria e ao mesmo tempo que os outros: o tempo fica o do
    /// mais demorado, e não a soma. No navegador não há threads, e vai um por vez.
    fn search(gray: &Gray, groups: &[DecodeHints], job: &MlJob) -> Vec<Found> {
        let one = |hints: &DecodeHints| {
            let whole = Area { x: 0, y: 0, width: gray.width, height: gray.height };
            let mut found = Vec::new();
            search_area(gray, whole, hints, None, &mut found, job, DEPTH);
            found
        };
        #[cfg(target_arch = "wasm32")]
        let each: Vec<Vec<Found>> = groups.iter().map(one).collect();
        #[cfg(not(target_arch = "wasm32"))]
        let each: Vec<Vec<Found>> = std::thread::scope(|scope| {
            let threads: Vec<_> = groups.iter().skip(1).map(|hints| scope.spawn(|| one(hints))).collect();
            let first = groups.first().map(one).unwrap_or_default();
            std::iter::once(first).chain(threads.into_iter().map(|t| t.join().unwrap_or_default())).collect()
        });
        let mut all: Vec<Found> = each.into_iter().flatten().collect();
        // As barras lidas por engano no desenho de um QR Code não são um código.
        let matrices: Vec<_> = all.iter().filter(|f| !linear(f.format)).map(Found::bounds).collect();
        all.retain(|f| {
            let b = f.bounds();
            !linear(f.format) || !matrices.iter().any(|m| m.0 <= b.0 && m.1 <= b.1 && m.2 >= b.2 && m.3 >= b.3)
        });
        all
    }

    /// O código da área e, depois, os da esquerda, de cima, da direita e de baixo dele. (O leitor de
    /// vários do rxing faz o mesmo, mas descarta um código de linhas lido junto de um QR Code.) `inverted`: em
    /// volta de um código, só se procura outro com a mesma polaridade, porque a folha é uma só.
    fn search_area(gray: &Gray, area: Area, hints: &DecodeHints, inverted: Option<bool>, found: &mut Vec<Found>, job: &MlJob, depth: u32) {
        if depth == 0 || area.width < MIN_SIDE || area.height < 8 || job.cancelled() {
            return;
        }
        let Some((mut one, inverted)) = decode(gray.crop(area), area.width, area.height, hints, inverted) else { return };
        let (left, top, right, bottom) = one.bounds();
        one.points.iter_mut().for_each(|p| *p = (p.0 + area.x as f64, p.1 + area.y as f64));
        match found.iter_mut().find(|f| f.same_as(&one)) {
            Some(same) => same.points.append(&mut one.points),
            None => found.push(one),
        }
        let clamp = |v: f64, max: u32| v.clamp(0.0, max as f64) as u32;
        let (left, top, right, bottom) = (clamp(left, area.width), clamp(top, area.height), clamp(right, area.width), clamp(bottom, area.height));
        for next in [
            Area { width: left, ..area },
            Area { height: top, ..area },
            Area { x: area.x + right, width: area.width - right, ..area },
            Area { y: area.y + bottom, height: area.height - bottom, ..area },
        ] {
            // Uma linha lida na borda não deixa a mesma área se repetir.
            if next.width < area.width || next.height < area.height {
                search_area(gray, next, hints, Some(inverted), found, job, depth - 1);
            }
        }
    }

    /// O código escuro no claro e, sem achar, o claro no escuro. (A opção da biblioteca para o
    /// segundo só vale para parte dos códigos de linhas.)
    fn decode(luma: Vec<u8>, width: u32, height: u32, hints: &DecodeHints, inverted: Option<bool>) -> Option<(Found, bool)> {
        let negative: Vec<u8> = if inverted == Some(false) { Vec::new() } else { luma.iter().map(|v| 255 - v).collect() };
        let dark = (inverted != Some(true)).then(|| decode_dark(luma, width, height, hints)).flatten().map(|f| (f, false));
        dark.or_else(|| (inverted != Some(false)).then(|| decode_dark(negative, width, height, hints)).flatten().map(|f| (f, true)))
    }

    fn decode_dark(luma: Vec<u8>, width: u32, height: u32, hints: &DecodeHints) -> Option<Found> {
        // Um defeito da biblioteca numa imagem estranha não derruba a thread do pedido.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let source = Luma8LuminanceSource::new(luma, width, height).ok()?;
            let result = MultiFormatReader::default().decode_with_hints(&mut BinaryBitmap::new(HybridBinarizer::new(source)), hints).ok()?;
            let format = ALL.into_iter().find(|f| to_rxing(*f).as_ref() == Some(result.getBarcodeFormat())).unwrap_or_default();
            let points: Vec<(f64, f64)> = result.getPoints().iter().map(|p| (p.x as f64, p.y as f64)).filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
            (!points.is_empty()).then(|| Found { text: result.getText().to_string(), format, points })
        }))
        .ok()
        .flatten()
    }

    fn barcode(found: Found) -> ScannedBarcode {
        let (left, top, right, bottom) = found.bounds();
        let (kind, display_text) = content(&found.text, found.format);
        let corner = |x, y| MlPoint { x, y };
        ScannedBarcode {
            kind,
            display_text,
            format: found.format,
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
            corners: vec![corner(left, top), corner(right, top), corner(right, bottom), corner(left, bottom)],
            text: found.text,
        }
    }

    /// O que o texto diz ser e como mostrá-lo.
    pub(super) fn content(text: &str, format: BarcodeFormat) -> (BarcodeContent, String) {
        use BarcodeContent::*;
        let after = |prefix: &str| text.get(..prefix.len()).filter(|p| p.eq_ignore_ascii_case(prefix)).map(|_| &text[prefix.len()..]);
        // `WIFI:S:casa;T:WPA;;`, `MATMSG:TO:a@b;;`, `MECARD:N:Ana;;`: um campo.
        let field = |rest: &str, name: &str| {
            let mut out = String::new();
            let mut start = 0;
            let mut escaped = false;
            for (i, c) in rest.char_indices() {
                if c == ';' && !escaped {
                    if let Some(value) = rest[start..i].strip_prefix(name) {
                        out = value.replace("\\;", ";").replace("\\:", ":").replace("\\,", ",").replace("\\\\", "\\");
                        break;
                    }
                    start = i + 1;
                }
                escaped = c == '\\' && !escaped;
            }
            out
        };
        let until = |s: &str, stop: &[char]| s.split(stop).next().unwrap_or_default().to_string();
        let line = |name: &str| text.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.split(';').next().is_some_and(|k| k.eq_ignore_ascii_case(name))).map(|(_, v)| v.trim().to_string())).unwrap_or_default();
        let or_text = |kind, shown: String| (kind, if shown.is_empty() { text.to_string() } else { shown });
        match format {
            BarcodeFormat::Ean13 if text.starts_with("978") || text.starts_with("979") => return (Isbn, text.to_string()),
            BarcodeFormat::Ean13 | BarcodeFormat::Ean8 | BarcodeFormat::UpcA | BarcodeFormat::UpcE => return (Product, text.to_string()),
            _ => {}
        }
        if let Some(rest) = after("WIFI:") {
            return or_text(Wifi, field(rest, "S:"));
        }
        if let Some(rest) = after("mailto:") {
            return or_text(Email, until(rest, &['?']));
        }
        if let Some(rest) = after("MATMSG:") {
            return or_text(Email, field(rest, "TO:"));
        }
        if let Some(rest) = after("tel:") {
            return or_text(Phone, rest.to_string());
        }
        if let Some(rest) = after("smsto:").or_else(|| after("sms:")) {
            return or_text(Sms, until(rest, &['?', ':']));
        }
        if let Some(rest) = after("geo:") {
            return or_text(Geo, until(rest, &['?']));
        }
        if let Some(rest) = after("MECARD:") {
            return or_text(Contact, field(rest, "N:"));
        }
        if after("BEGIN:VCARD").is_some() {
            return or_text(Contact, line("FN"));
        }
        if after("BEGIN:VEVENT").is_some() || (after("BEGIN:VCALENDAR").is_some() && text.contains("BEGIN:VEVENT")) {
            return or_text(CalendarEvent, line("SUMMARY"));
        }
        if after("http://").is_some() || after("https://").is_some() {
            return (Url, text.to_string());
        }
        (Text, text.to_string())
    }
}

#[cfg(all(test, feature = "barcode-reader"))]
mod tests {
    use super::*;
    use crate::barcodes::BuiltinBarcodes;

    fn code(format: &str, text: &str, module: usize, height: usize) -> (usize, usize, Vec<bool>) {
        let (cols, modules) = match BuiltinBarcodes.encode(format, text, &BarcodeOptions::default()).unwrap() {
            BarcodeImage::Linear { modules, .. } => (modules.len(), modules),
            BarcodeImage::Matrix { width, modules } => (width, modules),
        };
        let rows = modules.len() / cols;
        let (w, h) = (cols * module, if rows == 1 { height } else { rows * module });
        let at = |x: usize, y: usize| modules[(if rows == 1 { 0 } else { y / module }) * cols + x / module];
        (w, h, (0..w * h).map(|i| at(i % w, i / w)).collect())
    }

    /// Uma folha com os códigos em cima dela.
    fn sheet(width: usize, height: usize, codes: &[(usize, usize, (usize, usize, Vec<bool>))], ink: u8, paper: u8) -> aylis_core::Image {
        let mut rgba: Vec<u8> = [paper, paper, paper, 255].repeat(width * height);
        for (x, y, (w, h, dark)) in codes {
            for i in (0..w * h).filter(|i| dark[*i]) {
                let at = ((y + i / w) * width + x + i % w) * 4;
                rgba[at..at + 3].fill(ink);
            }
        }
        aylis_core::Image::rgba(width as u32, height as u32, rgba)
    }

    fn scan(image: aylis_core::Image, formats: BarcodeFormats) -> Vec<ScannedBarcode> {
        let job = MlJob::new(|_| {}, |_, _| Err(String::new()));
        match run(MlRequest::Barcodes { image, formats }, &job) {
            Ok(MlAnswer::Barcodes(found)) => found,
            other => panic!("{:?}", other.err()),
        }
    }

    #[test]
    fn it_reads_what_the_barcode_component_draws() {
        for (name, format, text) in [
            ("qr", BarcodeFormat::Qr, "Olá, coração €"),
            ("code128", BarcodeFormat::Code128, "NF-2026/001"),
            ("ean13", BarcodeFormat::Ean13, "7891000100103"),
            ("ean8", BarcodeFormat::Ean8, "96385074"),
            ("code39", BarcodeFormat::Code39, "PEDIDO 42"),
            ("itf", BarcodeFormat::Itf, "12345678901231"),
        ] {
            for (ink, paper) in [(0, 255), (230, 20)] {
                let found = scan(sheet(700, 400, &[(80, 90, code(name, text, 2, 120))], ink, paper), BarcodeFormats::default());
                assert_eq!(found.len(), 1, "{name} {ink}: {found:?}");
                assert_eq!((found[0].text.as_str(), found[0].format), (text, format));
                assert!(found[0].x >= 70.0 && found[0].y >= 80.0 && found[0].width > 20.0, "{:?}", found[0]);
            }
        }
    }

    /// Um QR Code e dois códigos de linhas na mesma folha, e só os formatos pedidos.
    #[test]
    fn several_codes_on_one_sheet() {
        let page = || sheet(1000, 700, &[(60, 60, code("qr", "https://aylis.dev", 5, 0)), (420, 80, code("ean13", "7891000100103", 3, 140)), (300, 480, code("code128", "LOTE-9", 3, 120))], 0, 255);
        let mut texts: Vec<String> = scan(page(), BarcodeFormats::default()).into_iter().map(|b| b.text).collect();
        texts.sort();
        assert_eq!(texts, ["7891000100103", "LOTE-9", "https://aylis.dev"]);
        let only = scan(page(), BarcodeFormat::Ean13.into());
        assert_eq!(only.len(), 1, "{only:?}");
        assert!(only[0].height > 60.0, "a altura das barras, e não só da linha lida: {:?}", only[0]);
    }

    /// Uma foto grande com o código pequeno, e uma sem código nenhum.
    #[test]
    fn a_large_photo_and_an_empty_one() {
        let found = scan(sheet(4000, 3000, &[(1900, 1400, code("qr", "pequeno", 2, 0))], 0, 255), BarcodeFormats::default());
        assert_eq!(found.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["pequeno"]);
        assert!((1880.0..2000.0).contains(&found[0].x), "nos pixels da foto: {:?}", found[0]);
        assert!(scan(sheet(640, 480, &[], 0, 255), BarcodeFormats::default()).is_empty());
        assert!(scan(sheet(3, 2, &[], 0, 255), BarcodeFormats::default()).is_empty());
    }

    #[test]
    fn the_content_says_what_it_is() {
        use BarcodeContent::*;
        for (text, kind, shown) in [
            (r"WIFI:T:WPA;S:Casa\;2;P:segredo;;", Wifi, "Casa;2"),
            ("mailto:ana@loja.com?subject=oi", Email, "ana@loja.com"),
            ("MATMSG:TO:ana@loja.com;SUB:x;;", Email, "ana@loja.com"),
            ("TEL:+5581999990000", Phone, "+5581999990000"),
            ("smsto:123:oi", Sms, "123"),
            ("geo:-8.05,-34.9?z=3", Geo, "-8.05,-34.9"),
            ("BEGIN:VCARD\nVERSION:3.0\nFN:Ana Lima\nEND:VCARD", Contact, "Ana Lima"),
            ("BEGIN:VEVENT\nSUMMARY:Reunião\nEND:VEVENT", CalendarEvent, "Reunião"),
            ("https://aylis.dev", Url, "https://aylis.dev"),
            ("çé: olá", Text, "çé: olá"),
        ] {
            assert_eq!(reader::content(text, BarcodeFormat::Qr), (kind, shown.to_string()), "{text}");
        }
        assert_eq!(reader::content("9788535914849", BarcodeFormat::Ean13).0, Isbn);
        assert_eq!(reader::content("7891000100103", BarcodeFormat::Ean13).0, Product);
    }
}
