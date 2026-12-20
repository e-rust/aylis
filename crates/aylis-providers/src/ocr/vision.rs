//! O OCR do macOS pelo Vision (`VNRecognizeTextRequest`, macOS 10.15+), o padrão do
//! `TextRecognizer` no macOS: não pede permissão ao usuário e roda em qualquer thread (aqui, a
//! do `Ui::background`). A imagem vira um `CGImage` opaco (o transparente sobre branco, como no
//! Windows) e o Vision é chamado pelo runtime do Objective-C (objc2 0.5, o mesmo do
//! `aylis-platform-winit`), sem as crates geradas do Vision.
//!
//! Limitação: o arquivo codificado (PNG, JPEG...) é lido pelo ImageIO sem aplicar a orientação
//! do EXIF (o Windows aplica); a foto de celular virada é lida como está gravada.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use aylis_core::Image;
use aylis_core::image::{ImageSource, checked_size};
use aylis_core::messages::{t, tf};
use aylis_core::providers::{OcrLine, OcrResult, OcrWord};
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{CGFloat, CGPoint, CGRect, CGSize, NSRange, NSString};

type Object = *mut AnyObject;

/// O `CGImage` opaco do Core Graphics. Só existe para o `initWithCGImage:options:` ter a
/// codificação certa (`^{CGImage=}`): o objc2 confere a assinatura em debug.
#[repr(C)]
pub struct CGImage {
    _private: [u8; 0],
}

const CG_IMAGE: Encoding = Encoding::Struct("CGImage", &[]);

// SAFETY: o `CGImageRef` é um ponteiro para a struct opaca `CGImage`, que o Objective-C codifica
// como `^{CGImage=}`; o tipo nunca é lido do lado do Rust.
unsafe impl RefEncode for CGImage {
    const ENCODING_REF: Encoding = Encoding::Pointer(&CG_IMAGE);
}

/// `kCGImageAlphaNoneSkipLast`: RGBX, o quarto byte ignorado. A imagem já chega opaca (o
/// transparente sobre branco), e o Core Graphics não aceita alfa sem pré-multiplicar
/// (`kCGImageAlphaLast`) num contexto de bitmap; com o alfa ignorado, um formato serve aos dois.
const NONE_SKIP_LAST: u32 = 5;
/// `VNRequestTextRecognitionLevelAccurate`.
const ACCURATE: isize = 0;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>,
    ) -> *mut c_void;
    fn CGDataProviderRelease(provider: *mut c_void);
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
        provider: *mut c_void,
        decode: *const CGFloat,
        should_interpolate: bool,
        intent: i32,
    ) -> *mut CGImage;
    fn CGImageRelease(image: *mut CGImage);
    fn CGImageGetWidth(image: *mut CGImage) -> usize;
    fn CGImageGetHeight(image: *mut CGImage) -> usize;
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits_per_component: usize, bytes_per_row: usize, space: *mut c_void, bitmap_info: u32) -> *mut c_void;
    fn CGContextRelease(context: *mut c_void);
    fn CGContextSetRGBFillColor(context: *mut c_void, red: CGFloat, green: CGFloat, blue: CGFloat, alpha: CGFloat);
    fn CGContextFillRect(context: *mut c_void, rect: CGRect);
    fn CGContextDrawImage(context: *mut c_void, rect: CGRect, image: *mut CGImage);
}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    fn CGImageSourceCreateWithData(data: *mut c_void, options: *const c_void) -> *mut c_void;
    fn CGImageSourceCreateImageAtIndex(source: *mut c_void, index: usize, options: *const c_void) -> *mut CGImage;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreate(allocator: *const c_void, bytes: *const u8, length: isize) -> *mut c_void;
    fn CFRelease(object: *mut c_void);
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
}

// Só liga o framework: as classes vêm pelo runtime (`AnyClass::get`).
#[link(name = "Vision", kind = "framework")]
unsafe extern "C" {}

/// Um objeto do Core Graphics/Core Foundation liberado ao sair do escopo.
struct Owned<T>(*mut T, unsafe extern "C" fn(*mut T));

impl<T> Owned<T> {
    fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: o ponteiro veio de uma função `Create`/`Copy` (dono +1) e é liberado uma
            // vez só, pela função de liberar do próprio tipo.
            unsafe { (self.1)(self.0) }
        }
    }
}

// ---------------------------------------------------------------------------
// A imagem

/// Sobre fundo branco: o transparente vira branco (o texto preto sobre fundo transparente de
/// um PNG ficaria preto sobre preto). `premultiplied`: as cores já vêm multiplicadas pelo alfa.
fn flatten(rgba: &mut [u8], premultiplied: bool) {
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 255 {
            continue;
        }
        for c in &mut p[..3] {
            let color = if premultiplied { *c as u32 } else { *c as u32 * a / 255 };
            *c = (color + 255 - a).min(255) as u8;
        }
        p[3] = 255;
    }
}

/// O arquivo de imagem (PNG, JPEG, HEIC, TIFF...) pelo ImageIO, desenhado sobre branco num
/// bitmap RGBX.
fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let unreadable = || t("OCR do macOS: formato de imagem não reconhecido");
    let length = isize::try_from(bytes.len()).map_err(|_| unreadable())?;
    // SAFETY: o CFDataCreate copia `length` bytes de `bytes`, que vive durante a chamada.
    let data = Owned(unsafe { CFDataCreate(null(), bytes.as_ptr(), length) }, CFRelease);
    if data.is_null() {
        return Err(unreadable());
    }
    // SAFETY: `data` é um CFData vivo; o CGImageSource o retém pelo tempo que precisar.
    let source = Owned(unsafe { CGImageSourceCreateWithData(data.0, null()) }, CFRelease);
    if source.is_null() {
        return Err(unreadable());
    }
    // SAFETY: `source` é um CGImageSource vivo; o índice fora do arquivo devolve nulo.
    let image = Owned(unsafe { CGImageSourceCreateImageAtIndex(source.0, 0, null()) }, CGImageRelease);
    if image.is_null() {
        return Err(unreadable());
    }
    // SAFETY: `image` é um CGImage vivo.
    let (width, height) = unsafe { (CGImageGetWidth(image.0), CGImageGetHeight(image.0)) };
    let (width, height) = (u32::try_from(width).map_err(|_| unreadable())?, u32::try_from(height).map_err(|_| unreadable())?);
    let mut pixels = vec![0u8; checked_size(width, height)?];
    // SAFETY: sem argumentos; o nulo é tratado pelo CGBitmapContextCreate (que falha).
    let space = Owned(unsafe { CGColorSpaceCreateDeviceRGB() }, CGColorSpaceRelease);
    // SAFETY: `pixels` tem `width * height * 4` bytes (o `checked_size`), linhas de `width * 4`,
    // e vive mais que o contexto (liberado no fim do bloco, antes de `pixels` sair).
    let context = Owned(
        unsafe { CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width as usize, height as usize, 8, width as usize * 4, space.0, NONE_SKIP_LAST) },
        CGContextRelease,
    );
    if context.is_null() {
        return Err(t("OCR do macOS: não foi possível montar a imagem para o Vision"));
    }
    let rect = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: width as CGFloat, height: height as CGFloat } };
    // SAFETY: `context` e `image` estão vivos; o desenho escreve só dentro de `pixels`.
    unsafe {
        CGContextSetRGBFillColor(context.0, 1.0, 1.0, 1.0, 1.0);
        CGContextFillRect(context.0, rect);
        CGContextDrawImage(context.0, rect, image.0);
    }
    drop(context);
    Ok((width, height, pixels))
}

/// Os pixels RGBA opacos da imagem.
fn rgba_of(image: &Image) -> Result<(u32, u32, Vec<u8>), String> {
    let source = image.source();
    if let ImageSource::Encoded(bytes) = source {
        return decode(bytes);
    }
    // O BGRA do `Image` vem opaco ou já pré-multiplicado; os outros, sem pré-multiplicar.
    let premultiplied = matches!(source, ImageSource::Bgra { .. });
    let (width, height, rgba) = source.to_rgba8().ok_or_else(|| t("OCR do macOS: imagem sem pixels"))?;
    let mut pixels = rgba.into_owned();
    let expected = checked_size(width, height)?;
    if pixels.len() != expected {
        return Err(tf("OCR do macOS: a imagem {0} × {1} não tem {2} bytes", &[&width, &height, &expected]));
    }
    flatten(&mut pixels, premultiplied);
    Ok((width, height, pixels))
}

/// Devolve os pixels quando o Core Graphics larga o provedor: o `CGImage` pode viver mais que a
/// chamada, retido pelo Vision.
unsafe extern "C" fn release_pixels(info: *mut c_void, _data: *const c_void, _size: usize) {
    // SAFETY: `info` é o `Box<Vec<u8>>` que o `cg_image` entregou ao provedor, e o Core Graphics
    // chama isto uma vez só, quando o provedor é destruído.
    drop(unsafe { Box::from_raw(info.cast::<Vec<u8>>()) });
}

/// O `CGImage` RGBX dos pixels (que passam a ser do Core Graphics).
fn cg_image(width: u32, height: u32, pixels: Vec<u8>) -> Result<Owned<CGImage>, String> {
    let failed = || t("OCR do macOS: não foi possível montar a imagem para o Vision");
    let size = pixels.len();
    let boxed = Box::into_raw(Box::new(pixels));
    let release: unsafe extern "C" fn(*mut c_void, *const c_void, usize) = release_pixels;
    // SAFETY: `boxed` é um `Vec<u8>` de `size` bytes que só o `release_pixels` libera; os bytes
    // não mudam de lugar enquanto o provedor existe (o `Vec` não é mais mexido).
    let provider = Owned(unsafe { CGDataProviderCreateWithData(boxed.cast(), (*boxed).as_ptr().cast(), size, Some(release)) }, CGDataProviderRelease);
    if provider.is_null() {
        // Sem provedor não se sabe se o callback foi chamado: os pixels ficam perdidos (raro,
        // só sem memória) em vez de arriscar liberar duas vezes.
        return Err(failed());
    }
    // SAFETY: sem argumentos; o nulo faz o CGImageCreate falhar, tratado abaixo.
    let space = Owned(unsafe { CGColorSpaceCreateDeviceRGB() }, CGColorSpaceRelease);
    // SAFETY: o provedor tem `height` linhas de `width * 4` bytes, 8 bits por componente; o
    // CGImage retém o provedor e o espaço de cor, liberados aqui ao sair.
    let image = Owned(
        unsafe { CGImageCreate(width as usize, height as usize, 8, 32, width as usize * 4, space.0, NONE_SKIP_LAST, provider.0, null(), false, 0) },
        CGImageRelease,
    );
    if image.is_null() {
        return Err(failed());
    }
    Ok(image)
}

// ---------------------------------------------------------------------------
// O Vision

fn class_named(name: &str) -> Result<&'static AnyClass, String> {
    AnyClass::get(name).ok_or_else(|| tf("OCR do macOS: o Vision não tem a classe {0} (precisa do macOS 10.15 ou mais novo)", &[&name]))
}

/// `[[class alloc] init]`, com o `Retained` liberando no fim.
fn new_object(class: &AnyClass) -> Option<Retained<AnyObject>> {
    // SAFETY: `alloc` e `init` sem argumentos, que devolvem um objeto (ou nulo); o `init`
    // devolve +1, que o `Retained::from_raw` assume.
    unsafe {
        let allocated: Object = msg_send![class, alloc];
        if allocated.is_null() {
            return None;
        }
        let object: Object = msg_send![allocated, init];
        Retained::from_raw(object)
    }
}

fn responds(object: &AnyObject, selector: Sel) -> bool {
    // SAFETY: `respondsToSelector:` é do NSObject: recebe um SEL e devolve BOOL.
    unsafe { msg_send![object, respondsToSelector: selector] }
}

/// O texto de um NSString (vazio se nulo).
fn string(value: Object) -> String {
    // SAFETY: quem chama passa um NSString vivo (retido pelo pool em volta) ou nulo.
    unsafe { value.cast::<NSString>().as_ref() }.map(|s| s.to_string()).unwrap_or_default()
}

/// O tamanho de um NSArray, pelo Core Foundation: o array que o Vision devolve é do Swift
/// (`__SwiftDeferredNSArray`), que declara o `count` com sinal (`q`), e o `msg_send!` em
/// depuração recusa a assinatura diferente da do NSArray (`Q`). O CF vale para qualquer NSArray.
fn count(array: Object) -> usize {
    if array.is_null() {
        return 0;
    }
    // SAFETY: `array` é um NSArray vivo (ponte gratuita com o CFArray).
    usize::try_from(unsafe { CFArrayGetCount(array.cast_const().cast()) }).unwrap_or(0)
}

fn item(array: Object, index: usize) -> Object {
    // SAFETY: `array` é um NSArray vivo e `index < count(array)` (quem chama confere); o valor
    // é um objeto do array, retido por ele.
    unsafe { CFArrayGetValueAtIndex(array.cast_const().cast(), index as isize) }.cast_mut().cast()
}

/// Os textos de um NSArray de NSString.
fn strings(array: Object) -> Vec<String> {
    (0..count(array)).map(|i| string(item(array, i))).collect()
}

/// Um NSArray (autorelease) com os textos.
fn ns_array(texts: &[String]) -> Object {
    // SAFETY: `+[NSMutableArray array]` devolve um array vazio (autorelease, retido pelo pool);
    // `addObject:` recebe um objeto não nulo (o NSString, que o array retém).
    unsafe {
        let array: Object = msg_send![class!(NSMutableArray), array];
        for text in texts {
            let _: () = msg_send![array, addObject: &*NSString::from_str(text)];
        }
        array
    }
}

fn error_text(error: Object) -> String {
    if error.is_null() {
        return t("erro desconhecido");
    }
    // SAFETY: `error` é o NSError que o Vision escreveu (autorelease); devolve NSString.
    string(unsafe { msg_send![error, localizedDescription] })
}

/// As línguas que o pedido reconhece (BCP-47, como `pt-BR`), na precisão máxima.
fn supported(request: &AnyObject) -> Vec<String> {
    let mut error: Object = null_mut();
    let list: Object = if responds(request, sel!(supportedRecognitionLanguagesAndReturnError:)) {
        // SAFETY: macOS 12+: método do pedido, recebe `NSError **` e devolve NSArray<NSString>.
        unsafe { msg_send![request, supportedRecognitionLanguagesAndReturnError: &mut error as *mut Object] }
    } else {
        // macOS 10.15 e 11: o método de classe (já obsoleto), na revisão 1.
        let class = request.class();
        // SAFETY: recebe o nível (NSInteger), a revisão (NSUInteger) e `NSError **`, e devolve
        // NSArray<NSString>.
        unsafe { msg_send![class, supportedRecognitionLanguagesForTextRecognitionLevel: ACCURATE, revision: 1usize, error: &mut error as *mut Object] }
    };
    strings(list)
}

/// A língua do Vision para `language`: a mesma (sem diferença de maiúsculas nem de `_`/`-`) ou
/// a primeira com a mesma língua base (`pt` → `pt-BR`, `zh-CN` → `zh-Hans`).
fn matching(language: &str, supported: &[String]) -> Option<String> {
    let normal = |s: &str| s.trim().replace('_', "-").to_ascii_lowercase();
    let wanted = normal(language);
    if wanted.is_empty() {
        return None;
    }
    let base = wanted.split('-').next().unwrap_or_default().to_string();
    supported
        .iter()
        .find(|s| normal(s) == wanted)
        .or_else(|| supported.iter().find(|s| normal(s).split('-').next() == Some(base.as_str())))
        .cloned()
}

/// As línguas preferidas do usuário (`NSLocale.preferredLanguages`).
fn preferred_languages() -> Vec<String> {
    // SAFETY: método de classe sem argumentos que devolve NSArray<NSString> (autorelease).
    strings(unsafe { msg_send![class!(NSLocale), preferredLanguages] })
}

/// As línguas que vão no pedido: a pedida, se o Vision tem; senão (vazia ou sem OCR no Vision),
/// as preferidas do sistema que o Vision tem. Vazio: o padrão do Vision (inglês, ou a detecção
/// automática no macOS 13+). Diferente do Windows, a língua que falta não é erro: o Vision lê o
/// alfabeto latino de qualquer língua, e recusar seria pior que ler sem a correção da língua.
fn languages_for(language: &str, supported: &[String]) -> Vec<String> {
    if let Some(found) = matching(language, supported) {
        return vec![found];
    }
    let mut out = Vec::new();
    for preferred in preferred_languages() {
        if let Some(found) = matching(&preferred, supported)
            && !out.contains(&found)
        {
            out.push(found);
        }
    }
    out
}

/// As línguas que o Vision reconhece.
pub fn languages() -> Vec<String> {
    autoreleasepool(|_| {
        let Ok(class) = class_named("VNRecognizeTextRequest") else { return Vec::new() };
        new_object(class).map(|request| supported(&request)).unwrap_or_default()
    })
}

/// Reconhece o texto de `image` na língua `language` (vazio: as do sistema).
pub fn recognize(image: &Image, language: &str) -> Result<OcrResult, String> {
    let (width, height, pixels) = rgba_of(image)?;
    let cg = cg_image(width, height, pixels)?;
    autoreleasepool(|_| run(&cg, width, height, language))
}

fn run(image: &Owned<CGImage>, width: u32, height: u32, language: &str) -> Result<OcrResult, String> {
    let request_class = class_named("VNRecognizeTextRequest")?;
    let request = new_object(request_class).ok_or_else(|| tf("OCR do macOS: não foi possível criar o {0}", &[&"VNRecognizeTextRequest"]))?;
    let chosen = languages_for(language, &supported(&request));
    // SAFETY: as propriedades do VNRecognizeTextRequest com os tipos declarados: o nível
    // (NSInteger), a correção (BOOL) e as línguas (NSArray<NSString>).
    unsafe {
        let _: () = msg_send![&*request, setRecognitionLevel: ACCURATE];
        let _: () = msg_send![&*request, setUsesLanguageCorrection: true];
    }
    if !chosen.is_empty() {
        let list = ns_array(&chosen);
        // SAFETY: veja acima; `list` é um NSArray vivo (no pool).
        let _: () = unsafe { msg_send![&*request, setRecognitionLanguages: list] };
    } else if responds(&request, sel!(setAutomaticallyDetectsLanguage:)) {
        // SAFETY: macOS 13+ (conferido acima): recebe BOOL.
        let _: () = unsafe { msg_send![&*request, setAutomaticallyDetectsLanguage: true] };
    }

    let handler_class = class_named("VNImageRequestHandler")?;
    // SAFETY: `+[NSDictionary dictionary]` devolve um dicionário vazio (autorelease); o
    // `initWithCGImage:options:` recebe o CGImage vivo (que ele retém) e o dicionário, e devolve
    // +1 (ou nulo), que o `Retained` assume.
    let handler = unsafe {
        let options: Object = msg_send![class!(NSDictionary), dictionary];
        let allocated: Object = msg_send![handler_class, alloc];
        if allocated.is_null() {
            None
        } else {
            let object: Object = msg_send![allocated, initWithCGImage: image.0, options: options];
            Retained::from_raw(object)
        }
    }
    .ok_or_else(|| tf("OCR do macOS: não foi possível criar o {0}", &[&"VNImageRequestHandler"]))?;

    let mut error: Object = null_mut();
    // SAFETY: `arrayWithObject:` recebe o pedido vivo; `performRequests:error:` recebe o NSArray
    // e `NSError **`, roda o reconhecimento nesta thread e devolve BOOL.
    let ok: bool = unsafe {
        let requests: Object = msg_send![class!(NSArray), arrayWithObject: &*request];
        msg_send![&*handler, performRequests: requests, error: &mut error as *mut Object]
    };
    if !ok {
        return Err(tf("OCR do macOS: o reconhecimento falhou: {0}", &[&error_text(error)]));
    }

    // SAFETY: `results` devolve NSArray<VNRecognizedTextObservation> (ou nulo).
    let results: Object = unsafe { msg_send![&*request, results] };
    let (w, h) = (width as CGFloat, height as CGFloat);
    let mut lines = Vec::new();
    for i in 0..count(results) {
        let observation = item(results, i);
        // SAFETY: `topCandidates:` recebe NSUInteger e devolve NSArray<VNRecognizedText>.
        let candidates: Object = unsafe { msg_send![observation, topCandidates: 1usize] };
        if count(candidates) == 0 {
            continue;
        }
        let candidate = item(candidates, 0);
        // SAFETY: `string` do VNRecognizedText devolve NSString.
        let text = string(unsafe { msg_send![candidate, string] });
        let words = words_of(candidate, &text, w, h);
        // SAFETY: `boundingBox` (do VNDetectedObjectObservation) devolve CGRect por valor.
        let b: CGRect = unsafe { msg_send![observation, boundingBox] };
        // O retângulo vem normalizado (0 a 1) com a origem embaixo à esquerda: em pixels da
        // imagem, com a origem em cima.
        lines.push(OcrLine {
            text,
            x: (b.origin.x * w) as f32,
            y: ((1.0 - b.origin.y - b.size.height) * h) as f32,
            width: (b.size.width * w) as f32,
            height: (b.size.height * h) as f32,
            words,
        });
    }
    let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
    Ok(OcrResult { text, lines })
}

/// As palavras de `text` (separadas nos espaços), cada uma com o retângulo que o Vision dá para o
/// trecho dela (`boundingBoxForRange:error:`, em unidades UTF-16), em pixels da imagem `w` × `h`.
fn words_of(candidate: Object, text: &str, w: CGFloat, h: CGFloat) -> Vec<OcrWord> {
    let mut words = Vec::new();
    for (start, word) in super::word_ranges(text) {
        let range = NSRange { location: start, length: word.encode_utf16().count() };
        let mut error: Object = null_mut();
        // SAFETY: `boundingBoxForRange:error:` recebe um NSRange dentro do texto do candidato vivo e
        // `NSError **`, e devolve um VNRectangleObservation (autorelease) ou nulo.
        let observation: Object = unsafe { msg_send![candidate, boundingBoxForRange: range, error: &mut error as *mut Object] };
        if observation.is_null() {
            continue;
        }
        // SAFETY: `boundingBox` do VNRectangleObservation devolve CGRect por valor.
        let b: CGRect = unsafe { msg_send![observation, boundingBox] };
        words.push(OcrWord {
            text: word.to_string(),
            x: (b.origin.x * w) as f32,
            y: ((1.0 - b.origin.y - b.size.height) * h) as f32,
            width: (b.size.width * w) as f32,
            height: (b.size.height * h) as f32,
        });
    }
    words
}

