//! O OCR pelo Tesseract (`libtesseract`, a API em C), carregado na hora (`dlopen`): o app não
//! depende dele para abrir, e sem ele o pedido volta com o erro que diz o que instalar. As
//! línguas são os `traineddata` instalados (`tesseract-ocr-por`, `tesseract-ocr-eng`...). A
//! imagem codificada (PNG, JPEG...) é lida pela Leptonica, que vem com o Tesseract.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::OnceLock;

use aylis_core::providers::{OcrLine, OcrResult, OcrWord};
use aylis_core::{Image, ImageSource};

/// As línguas do Tesseract pelos códigos BCP-47 (a parte antes do `-`, ou o código inteiro
/// quando a escrita muda: `zh-CN` × `zh-TW`).
const LANGUAGES: &[(&str, &str)] = &[
    ("pt", "por"),
    ("en", "eng"),
    ("es", "spa"),
    ("fr", "fra"),
    ("de", "deu"),
    ("it", "ita"),
    ("ru", "rus"),
    ("zh-CN", "chi_sim"),
    ("zh-Hans", "chi_sim"),
    ("zh-TW", "chi_tra"),
    ("zh-Hant", "chi_tra"),
    ("zh", "chi_sim"),
    ("ja", "jpn"),
    ("ko", "kor"),
    ("ar", "ara"),
    ("hi", "hin"),
    ("bn", "ben"),
    ("id", "ind"),
    ("nl", "nld"),
    ("pl", "pol"),
    ("tr", "tur"),
    ("uk", "ukr"),
];

/// O código do Tesseract de uma língua BCP-47 (`pt-BR` → `por`).
pub(crate) fn tesseract_code(language: &str) -> Option<&'static str> {
    let language = language.trim().replace('_', "-");
    let base = language.split('-').next().unwrap_or("");
    LANGUAGES.iter().find(|(bcp, _)| bcp.eq_ignore_ascii_case(&language)).or_else(|| LANGUAGES.iter().find(|(bcp, _)| bcp.eq_ignore_ascii_case(base))).map(|(_, code)| *code)
}

/// O código BCP-47 de uma língua do Tesseract (`por` → `pt`), para a lista de línguas.
pub(crate) fn bcp47_of(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|(_, c)| *c == code).map(|(bcp, _)| *bcp)
}

/// A língua do usuário (`LANG`/`LC_ALL`/`LC_MESSAGES`, `pt_BR.UTF-8` → `pt-BR`).
fn user_language() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
        .map(|v| v.split('.').next().unwrap_or("").replace('_', "-"))
        .unwrap_or_default()
}

/// As línguas pedidas ao Tesseract (`por+eng`): a pedida, ou a do usuário mais o inglês, só as
/// instaladas. `None`: nenhuma instalada serve.
pub(crate) fn tesseract_languages(language: &str, installed: &[String]) -> Option<String> {
    let has = |code: &str| installed.iter().any(|i| i == code);
    if !language.trim().is_empty() {
        return tesseract_code(language).filter(|c| has(c)).map(str::to_string);
    }
    let mut out: Vec<&str> = Vec::new();
    if let Some(code) = tesseract_code(&user_language()).filter(|c| has(c)) {
        out.push(code);
    }
    if has("eng") && !out.contains(&"eng") {
        out.push("eng");
    }
    if out.is_empty() {
        out.extend(installed.iter().map(String::as_str).find(|c| *c != "osd"));
    }
    (!out.is_empty()).then(|| out.join("+"))
}

type Api = *mut c_void;

/// As funções da `libtesseract` e da Leptonica.
struct Lib {
    create: unsafe extern "C" fn() -> Api,
    delete: unsafe extern "C" fn(Api),
    init3: unsafe extern "C" fn(Api, *const c_char, *const c_char) -> c_int,
    set_image: unsafe extern "C" fn(Api, *const u8, c_int, c_int, c_int, c_int),
    set_image2: unsafe extern "C" fn(Api, *mut c_void),
    recognize: unsafe extern "C" fn(Api, *mut c_void) -> c_int,
    get_iterator: unsafe extern "C" fn(Api) -> *mut c_void,
    result_delete: unsafe extern "C" fn(*mut c_void),
    result_next: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    result_text: unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_char,
    result_page: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    page_box: unsafe extern "C" fn(*mut c_void, c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_int) -> c_int,
    page_at_final: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
    delete_text: unsafe extern "C" fn(*mut c_char),
    languages: unsafe extern "C" fn(Api) -> *mut *mut c_char,
    delete_array: unsafe extern "C" fn(*mut *mut c_char),
    end: unsafe extern "C" fn(Api),
    pix_read_mem: Option<unsafe extern "C" fn(*const u8, usize) -> *mut c_void>,
    pix_destroy: Option<unsafe extern "C" fn(*mut *mut c_void)>,
}

// SAFETY: são ponteiros de funções de bibliotecas carregadas e nunca descarregadas.
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

const RIL_TEXTLINE: c_int = 2;
const RIL_WORD: c_int = 3;

fn open(names: &[&str]) -> Option<*mut c_void> {
    names.iter().find_map(|name| {
        let name = CString::new(*name).ok()?;
        // SAFETY: carrega uma biblioteca do sistema pelo nome; nulo é conferido.
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        (!handle.is_null()).then_some(handle)
    })
}

fn symbol(handle: *mut c_void, name: &CStr) -> Option<*mut c_void> {
    // SAFETY: procura um nome numa biblioteca aberta; nulo é conferido.
    let f = unsafe { libc::dlsym(handle, name.as_ptr()) };
    (!f.is_null()).then_some(f)
}

fn lib() -> Result<&'static Lib, String> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let tess = open(&["libtesseract.so.5", "libtesseract.so.4", "libtesseract.so"])?;
        let lept = open(&["libleptonica.so.6", "liblept.so.5", "libleptonica.so", "liblept.so"]);
        macro_rules! f {
            ($h:expr, $name:literal) => {
                // SAFETY: o símbolo é da API em C do Tesseract (ou da Leptonica), com a assinatura
                // do campo de destino.
                unsafe { std::mem::transmute::<*mut c_void, _>(symbol($h, $name)?) }
            };
        }
        let pix = |name: &CStr| lept.and_then(|h| symbol(h, name));
        Some(Lib {
            create: f!(tess, c"TessBaseAPICreate"),
            delete: f!(tess, c"TessBaseAPIDelete"),
            init3: f!(tess, c"TessBaseAPIInit3"),
            set_image: f!(tess, c"TessBaseAPISetImage"),
            set_image2: f!(tess, c"TessBaseAPISetImage2"),
            recognize: f!(tess, c"TessBaseAPIRecognize"),
            get_iterator: f!(tess, c"TessBaseAPIGetIterator"),
            result_delete: f!(tess, c"TessResultIteratorDelete"),
            result_next: f!(tess, c"TessResultIteratorNext"),
            result_text: f!(tess, c"TessResultIteratorGetUTF8Text"),
            result_page: f!(tess, c"TessResultIteratorGetPageIterator"),
            page_box: f!(tess, c"TessPageIteratorBoundingBox"),
            page_at_final: f!(tess, c"TessPageIteratorIsAtFinalElement"),
            delete_text: f!(tess, c"TessDeleteText"),
            languages: f!(tess, c"TessBaseAPIGetAvailableLanguagesAsVector"),
            delete_array: f!(tess, c"TessDeleteTextArray"),
            end: f!(tess, c"TessBaseAPIEnd"),
            // SAFETY: as funções da Leptonica com a assinatura dos campos.
            pix_read_mem: pix(c"pixReadMem").map(|f| unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const u8, usize) -> *mut c_void>(f) }),
            pix_destroy: pix(c"pixDestroy").map(|f| unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut *mut c_void)>(f) }),
        })
    })
    .as_ref()
    .ok_or_else(|| aylis_core::messages::t("sem o Tesseract: instale o pacote tesseract-ocr e o da língua (tesseract-ocr-por)"))
}

/// Uma instância da API (liberada ao sair).
struct Engine {
    lib: &'static Lib,
    api: Api,
}

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: a instância foi criada pelo `TessBaseAPICreate` e é liberada uma vez.
        unsafe {
            (self.lib.end)(self.api);
            (self.lib.delete)(self.api);
        }
    }
}

impl Engine {
    fn new(languages: Option<&str>) -> Result<Self, String> {
        let lib = lib()?;
        // SAFETY: cria a instância; nulo é conferido.
        let api = unsafe { (lib.create)() };
        if api.is_null() {
            return Err("Tesseract: sem memória".into());
        }
        let engine = Self { lib, api };
        let languages = CString::new(languages.unwrap_or("eng")).map_err(|e| e.to_string())?;
        // SAFETY: a instância é válida; o caminho nulo usa o `TESSDATA_PREFIX` ou o padrão.
        if unsafe { (lib.init3)(api, std::ptr::null(), languages.as_ptr()) } != 0 {
            return Err(format!("Tesseract: {}", aylis_core::messages::tf("a língua {0} não está instalada", &[&languages.to_string_lossy()])));
        }
        Ok(engine)
    }

    /// As línguas instaladas (os `traineddata`).
    fn installed(&self) -> Vec<String> {
        let mut out = Vec::new();
        // SAFETY: a lista termina em nulo e é liberada pela função dela.
        unsafe {
            let list = (self.lib.languages)(self.api);
            if list.is_null() {
                return out;
            }
            let mut at = list;
            while !(*at).is_null() {
                out.push(CStr::from_ptr(*at).to_string_lossy().into_owned());
                at = at.add(1);
            }
            (self.lib.delete_array)(list);
        }
        out
    }
}

/// As línguas instaladas, em BCP-47 (sem o `osd`, que não é língua).
pub fn languages() -> Vec<String> {
    let Ok(engine) = Engine::new(None) else { return Vec::new() };
    engine.installed().iter().filter_map(|c| bcp47_of(c)).map(str::to_string).collect()
}

/// O texto de uma posição do iterador.
///
/// # Safety
/// `iterator` é um iterador de resultado vivo.
unsafe fn text_at(lib: &Lib, iterator: *mut c_void, level: c_int) -> String {
    // SAFETY: o texto vem do Tesseract e é liberado pela função dele.
    unsafe {
        let text = (lib.result_text)(iterator, level);
        if text.is_null() {
            return String::new();
        }
        let out = CStr::from_ptr(text).to_string_lossy().trim().to_string();
        (lib.delete_text)(text);
        out
    }
}

/// O retângulo de uma posição do iterador.
///
/// # Safety
/// `page` é o iterador de página de um iterador de resultado vivo.
unsafe fn box_at(lib: &Lib, page: *mut c_void, level: c_int) -> Option<(f32, f32, f32, f32)> {
    let (mut l, mut t, mut r, mut b) = (0, 0, 0, 0);
    // SAFETY: os quatro ponteiros são locais.
    (unsafe { (lib.page_box)(page, level, &mut l, &mut t, &mut r, &mut b) } != 0).then(|| (l as f32, t as f32, (r - l) as f32, (b - t) as f32))
}

/// Reconhece o texto de `image` na língua `language` (vazio: a do usuário, mais o inglês).
pub fn recognize(image: &Image, language: &str) -> Result<OcrResult, String> {
    let probe = Engine::new(None)?;
    let installed = probe.installed();
    drop(probe);
    let wanted = tesseract_languages(language, &installed).ok_or_else(|| format!("Tesseract: {}", aylis_core::messages::tf("a língua {0} não está instalada", &[&language])))?;
    let engine = Engine::new(Some(&wanted))?;
    let lib = engine.lib;
    // A imagem: os pixels em RGBA, ou o arquivo lido pela Leptonica.
    let mut pix: *mut c_void = std::ptr::null_mut();
    let rgba;
    match image.source() {
        ImageSource::Encoded(bytes) => {
            let (Some(read), Some(_)) = (lib.pix_read_mem, lib.pix_destroy) else { return Err("Tesseract: sem a Leptonica para ler a imagem".into()) };
            // SAFETY: os bytes vivem durante a leitura; a imagem criada é liberada abaixo.
            pix = unsafe { read(bytes.as_ptr(), bytes.len()) };
            if pix.is_null() {
                return Err("Tesseract: a imagem não pôde ser lida".into());
            }
            // SAFETY: a imagem é válida e fica com a instância até o reconhecimento.
            unsafe { (lib.set_image2)(engine.api, pix) };
        }
        source => {
            let (width, height, pixels) = source.to_rgba8().ok_or("Tesseract: imagem sem pixels")?;
            if pixels.len() != width as usize * height as usize * 4 {
                return Err(format!("Tesseract: a imagem {width} × {height} não tem os bytes dela"));
            }
            rgba = pixels.into_owned();
            // SAFETY: `rgba` vive até o fim da função (o reconhecimento é antes); 4 bytes por pixel.
            unsafe { (lib.set_image)(engine.api, rgba.as_ptr(), width as c_int, height as c_int, 4, width as c_int * 4) };
        }
    }
    let result = (|| {
        // SAFETY: a instância tem a imagem; o iterador é liberado no fim.
        unsafe {
            if (lib.recognize)(engine.api, std::ptr::null_mut()) != 0 {
                return Err("Tesseract: o reconhecimento falhou".to_string());
            }
            let iterator = (lib.get_iterator)(engine.api);
            let mut lines: Vec<OcrLine> = Vec::new();
            if !iterator.is_null() {
                let page = (lib.result_page)(iterator);
                // Palavra por palavra; a linha nova começa na primeira palavra dela.
                let mut current: Option<OcrLine> = None;
                loop {
                    let word = text_at(lib, iterator, RIL_WORD);
                    if let Some((x, y, w, h)) = box_at(lib, page, RIL_WORD).filter(|_| !word.is_empty()) {
                        let line = current.get_or_insert_with(|| {
                            let (lx, ly, lw, lh) = box_at(lib, page, RIL_TEXTLINE).unwrap_or((x, y, w, h));
                            OcrLine { text: String::new(), x: lx, y: ly, width: lw, height: lh, words: Vec::new() }
                        });
                        line.words.push(OcrWord { text: word, x, y, width: w, height: h });
                    }
                    let last_in_line = (lib.page_at_final)(page, RIL_TEXTLINE, RIL_WORD) != 0;
                    if last_in_line {
                        if let Some(mut line) = current.take() {
                            line.text = line.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                            lines.push(line);
                        }
                    }
                    if (lib.result_next)(iterator, RIL_WORD) == 0 {
                        break;
                    }
                }
                if let Some(mut line) = current.take() {
                    line.text = line.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                    lines.push(line);
                }
                (lib.result_delete)(iterator);
            }
            let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            Ok(OcrResult { text, lines })
        }
    })();
    if !pix.is_null() {
        if let Some(destroy) = lib.pix_destroy {
            // SAFETY: a imagem foi criada pelo `pixReadMem` e é liberada uma vez.
            unsafe { destroy(&mut pix) };
        }
    }
    drop(engine);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_languages_map_between_bcp47_and_tesseract() {
        assert_eq!(tesseract_code("pt-BR"), Some("por"));
        assert_eq!(tesseract_code("pt_BR"), Some("por"));
        assert_eq!(tesseract_code("zh-TW"), Some("chi_tra"));
        assert_eq!(tesseract_code("zh"), Some("chi_sim"));
        assert_eq!(tesseract_code("xx"), None);
        assert_eq!(bcp47_of("eng"), Some("en"));
        let installed: Vec<String> = ["eng", "osd", "por"].iter().map(|s| s.to_string()).collect();
        assert_eq!(tesseract_languages("pt-BR", &installed).as_deref(), Some("por"));
        assert_eq!(tesseract_languages("ja", &installed), None);
        // Sem língua: a do usuário (quando instalada) mais o inglês.
        let only_osd = vec!["osd".to_string()];
        assert_eq!(tesseract_languages("", &only_osd), None);
    }
}
