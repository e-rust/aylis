//! O ML Kit no iPhone, pelo runtime do Objective-C: as bibliotecas do Google são ligadas ao app
//! pelo `aylis-tool`, só as dos itens que os forms usam. A resposta sai no mesmo JSON do Android.
//!
//! Nada aqui liga um símbolo delas pelo nome (as classes vêm pelo [`AnyClass::get`], e as constantes
//! de texto, pelo valor): o app sem um item não deixa de ligar.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, mpsc};
use std::time::Duration;

use aylis_core::image::{ImageSource, checked_size};
use aylis_core::messages::{t, tf};
use aylis_core::providers::*;
use aylis_core::{Image, PropEnum};
use block2::RcBlock;
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send, msg_send_id};
use objc2_foundation::{CGFloat, CGPoint, CGRect, CGSize, NSRange, NSString};
use serde_json::{Value, json};

use super::OcrScript;
use super::wire::{self, Reply, Wire};

type Object = Retained<AnyObject>;

/// Uma struct opaca do sistema: o objc2 confere a codificação dos argumentos em debug.
macro_rules! opaque {
    ($name:ident, $code:literal) => {
        #[repr(C)]
        struct $name {
            _private: [u8; 0],
        }
        // SAFETY: o Objective-C codifica o ponteiro para a struct opaca com este nome, e o tipo
        // nunca é lido daqui.
        unsafe impl RefEncode for $name {
            const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct($code, &[]));
        }
    };
}

opaque!(CGImage, "CGImage");
opaque!(CVBuffer, "__CVBuffer");

/// `kCGImageAlphaPremultipliedLast` e `kCGImageAlphaNoneSkipLast`.
const PREMULTIPLIED_LAST: u32 = 1;
const NONE_SKIP_LAST: u32 = 5;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits: usize, row: usize, space: *mut c_void, info: u32) -> *mut c_void;
    fn CGBitmapContextCreateImage(context: *mut c_void) -> *mut CGImage;
    fn CGContextRelease(context: *mut c_void);
    fn CGContextTranslateCTM(context: *mut c_void, x: CGFloat, y: CGFloat);
    fn CGContextScaleCTM(context: *mut c_void, x: CGFloat, y: CGFloat);
    fn CGImageRelease(image: *mut CGImage);
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVPixelBufferLockBaseAddress(buffer: *mut CVBuffer, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: *mut CVBuffer, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: *mut CVBuffer) -> *const u8;
    fn CVPixelBufferGetBytesPerRow(buffer: *mut CVBuffer) -> usize;
    fn CVPixelBufferGetWidth(buffer: *mut CVBuffer) -> usize;
    fn CVPixelBufferGetHeight(buffer: *mut CVBuffer) -> usize;
}

#[link(name = "UIKit", kind = "framework")]
unsafe extern "C" {
    fn UIGraphicsPushContext(context: *mut c_void);
    fn UIGraphicsPopContext();
}

// ---------------------------------------------------------------------------
// O Objective-C

/// Um objeto que passa de uma thread a outra.
struct Sent<T>(T);
// SAFETY: só vão nele objetos que o ML Kit entrega prontos (os resultados, que não mudam) ou que
// ficam atrás de um `Mutex` (os detectores, usados por uma thread de cada vez); a contagem de
// referências do Objective-C é atômica.
unsafe impl<T> Send for Sent<T> {}

/// Uma classe do ML Kit; sem ela, o item não foi ligado ao app.
fn ml_class(name: &str) -> Result<&'static AnyClass, String> {
    AnyClass::get(name).ok_or_else(|| t("o ML Kit não está neste app: publique com o componente num form do projeto"))
}

fn text(value: &str) -> Retained<NSString> {
    NSString::from_str(value)
}

/// Uma propriedade que é objeto.
macro_rules! get {
    ($object:expr, $name:ident) => {{
        // SAFETY: a propriedade existe e é um objeto (ou nil), pelos cabeçalhos do ML Kit.
        #[allow(unused_unsafe)]
        let value: Option<Object> = unsafe { msg_send_id![&*$object, $name] };
        value
    }};
}

/// Uma propriedade de texto ("" sem ela).
macro_rules! get_text {
    ($object:expr, $name:ident) => {{
        // SAFETY: a propriedade existe e é um NSString (ou nil), pelos cabeçalhos do ML Kit.
        #[allow(unused_unsafe)]
        let value: Option<Retained<NSString>> = unsafe { msg_send_id![&*$object, $name] };
        value.map(|v| v.to_string()).unwrap_or_default()
    }};
}

/// Uma propriedade que é número, booleano ou struct.
macro_rules! get_plain {
    ($object:expr, $name:ident: $ty:ty) => {{
        // SAFETY: a propriedade existe com este tipo, pelos cabeçalhos do ML Kit.
        let value: $ty = unsafe { msg_send![&*$object, $name] };
        value
    }};
}

/// Os itens de um NSArray (nenhum, sem ele).
fn items(array: Option<Object>) -> Vec<Object> {
    let Some(array) = array else { return Vec::new() };
    let count = get_plain!(array, count: usize);
    // SAFETY: os índices vão até `count`.
    (0..count).map(|i| unsafe { msg_send_id![&*array, objectAtIndex: i] }).collect()
}

/// Um NSMutableArray com `list`.
fn array(list: &[Object]) -> Object {
    // SAFETY: `array` e `addObject:` do NSMutableArray.
    unsafe {
        let out: Object = msg_send_id![class!(NSMutableArray), array];
        for item in list {
            let _: () = msg_send![&*out, addObject: &**item];
        }
        out
    }
}

fn failure(error: Option<Object>) -> String {
    error.map_or_else(|| t("o ML Kit não respondeu"), |e| get_text!(e, localizedDescription))
}

/// Um pedido que responde num bloco `(resultado, erro)`: espera por ele, ou pelo cancelamento.
fn wait(job: &MlJob, start: impl FnOnce(&block2::Block<dyn Fn(*mut AnyObject, *mut AnyObject)>)) -> Result<Option<Object>, String> {
    let (sender, answer) = mpsc::channel();
    let block = RcBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
        // SAFETY: os dois são objetos vivos (ou nil) durante o bloco; o `retain` os guarda.
        let pair = unsafe { (Retained::retain(result), Retained::retain(error)) };
        let _ = sender.send(Sent(pair));
    });
    start(&block);
    let Sent((result, error)) = receive(job, &answer)?;
    match (result, error) {
        (None, Some(error)) => Err(failure(Some(error))),
        (result, _) => Ok(result),
    }
}

/// O mesmo, com um bloco que só tem o erro.
fn wait_done(job: &MlJob, start: impl FnOnce(&block2::Block<dyn Fn(*mut AnyObject)>)) -> Result<(), String> {
    let (sender, answer) = mpsc::channel();
    let block = RcBlock::new(move |error: *mut AnyObject| {
        // SAFETY: como em `wait`.
        let _ = sender.send(Sent(unsafe { Retained::retain(error) }));
    });
    start(&block);
    let Sent(error) = receive(job, &answer)?;
    error.map_or(Ok(()), |e| Err(failure(Some(e))))
}

fn receive<T>(job: &MlJob, answer: &mpsc::Receiver<T>) -> Result<T, String> {
    loop {
        match answer.recv_timeout(Duration::from_millis(250)) {
            Ok(value) => return Ok(value),
            Err(mpsc::RecvTimeoutError::Timeout) if !job.cancelled() => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return Err(t("cancelado")),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(failure(None)),
        }
    }
}

// ---------------------------------------------------------------------------
// As imagens

/// Uma imagem em pé, em RGBA, e a UIImage dela.
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    image: Object,
}

/// Um CGContext de RGBA sobre `pixels`, liberado no fim.
fn with_context<R>(pixels: &mut [u8], width: usize, height: usize, info: u32, f: impl FnOnce(*mut c_void) -> R) -> Result<R, String> {
    // SAFETY: `pixels` tem `width * height * 4` bytes (quem chama confere) e vive mais que o
    // contexto, liberado aqui.
    unsafe {
        let space = CGColorSpaceCreateDeviceRGB();
        let context = CGBitmapContextCreate(pixels.as_mut_ptr().cast(), width, height, 8, width * 4, space, info);
        CGColorSpaceRelease(space);
        if context.is_null() {
            return Err(t("imagem sem pixels"));
        }
        let out = f(context);
        CGContextRelease(context);
        Ok(out)
    }
}

/// Os pixels de um arquivo (PNG, JPEG, HEIC...), já virados como o EXIF manda.
fn decoded(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    // SAFETY: o NSData copia `bytes`; `imageWithData:` devolve nil se não os entende.
    let image: Option<Object> = unsafe {
        let data: Object = msg_send_id![class!(NSData), dataWithBytes: bytes.as_ptr().cast::<c_void>(), length: bytes.len()];
        msg_send_id![class!(UIImage), imageWithData: &*data]
    };
    let image = image.ok_or_else(|| t("imagem sem pixels"))?;
    let size = get_plain!(image, size: CGSize);
    let (width, height) = (size.width as u32, size.height as u32);
    let mut pixels = vec![255; checked_size(width, height)?];
    let (width, height) = (width as usize, height as usize);
    with_context(&mut pixels, width, height, NONE_SKIP_LAST, |context| {
        // SAFETY: o UIKit desenha no contexto do topo da pilha desta thread, posto e tirado aqui; a
        // origem dele é em cima, e a do Core Graphics, embaixo.
        unsafe {
            CGContextTranslateCTM(context, 0.0, height as CGFloat);
            CGContextScaleCTM(context, 1.0, -1.0);
            UIGraphicsPushContext(context);
            let rect = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size };
            let _: () = msg_send![&*image, drawInRect: rect];
            UIGraphicsPopContext();
        }
    })?;
    pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    Ok((width, height, pixels))
}

fn picture(image: &Image) -> Result<Picture, String> {
    let (width, height, pixels) = match image.source() {
        ImageSource::Encoded(bytes) => decoded(bytes)?,
        source => {
            let (width, height, pixels) = source.to_rgba8().ok_or_else(|| t("imagem sem pixels"))?;
            if pixels.len() != checked_size(width, height)? {
                return Err(t("imagem sem pixels"));
            }
            (width as usize, height as usize, pixels.into_owned())
        }
    };
    // O transparente fica branco: o preto por baixo esconderia um código ou um texto preto.
    let mut flat = pixels.clone();
    for p in flat.chunks_exact_mut(4) {
        let alpha = u32::from(p[3]);
        p[..3].iter_mut().for_each(|c| *c = ((u32::from(*c) * alpha + 255 * (255 - alpha)) / 255) as u8);
        p[3] = 255;
    }
    let image = with_context(&mut flat, width, height, PREMULTIPLIED_LAST, |context| {
        // SAFETY: o contexto está vivo; a CGImage copia os pixels dele e é liberada aqui, com a
        // UIImage já dona da parte dela.
        unsafe {
            let cg = CGBitmapContextCreateImage(context);
            let image: Option<Object> = if cg.is_null() { None } else { msg_send_id![class!(UIImage), imageWithCGImage: cg] };
            CGImageRelease(cg);
            image
        }
    })?;
    Ok(Picture { width, height, pixels, image: image.ok_or_else(|| t("imagem sem pixels"))? })
}

// ---------------------------------------------------------------------------
// Os detectores

/// Os detectores guardados: criar um lê o modelo, e o `tracking` segue entre um pedido e outro.
type Clients = HashMap<&'static str, (String, Arc<Mutex<Sent<Object>>>)>;
static CLIENTS: LazyLock<Mutex<Clients>> = LazyLock::new(Mutex::default);

/// O detector de `wire`, novo se as opções mudaram.
fn client(wire: &Wire, make: impl FnOnce(&Value) -> Result<Object, String>) -> Result<Arc<Mutex<Sent<Object>>>, String> {
    let options = wire.json.to_string();
    let mut clients = CLIENTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((old, client)) = clients.get(wire.item)
        && *old == options
    {
        return Ok(client.clone());
    }
    let made = Arc::new(Mutex::new(Sent(make(&wire.json)?)));
    clients.insert(wire.item, (options, made.clone()));
    Ok(made)
}

/// `[[classe alloc] init]`.
fn new(class: &str) -> Result<Object, String> {
    let class = ml_class(class)?;
    // SAFETY: a classe tem o `init` sem argumentos, pelos cabeçalhos do ML Kit.
    Ok(unsafe { msg_send_id![class, new] })
}

/// O objeto que `resultsInImage:error:` devolve para a imagem de `wire`.
fn results(wire: &Wire, picture: &Picture, make: impl FnOnce(&Value) -> Result<Object, String>) -> Result<Object, String> {
    let class = ml_class("MLKVisionImage")?;
    let client = client(wire, make)?;
    let client = client.lock().unwrap_or_else(PoisonError::into_inner);
    let mut error: *mut AnyObject = null_mut();
    // SAFETY: a assinatura é a mesma em todos os detectores; o erro volta sem dono (autorelease) e é
    // guardado pelo `retain`.
    unsafe {
        let image: Allocated<AnyObject> = msg_send_id![class, alloc];
        let image: Object = msg_send_id![image, initWithImage: &*picture.image];
        let found: Option<Object> = msg_send_id![&*client.0, resultsInImage: &*image, error: &mut error];
        found.ok_or_else(|| failure(Retained::retain(error)))
    }
}

/// `[detector fábrica:opções]`.
macro_rules! detector {
    ($class:literal, $factory:ident, $options:expr) => {{
        let class = ml_class($class)?;
        let options = $options;
        // SAFETY: a fábrica existe, com este argumento, pelos cabeçalhos do ML Kit.
        let made: Object = unsafe { msg_send_id![class, $factory: &*options] };
        Ok(made)
    }};
}

macro_rules! set {
    ($object:expr, $setter:ident: $value:expr) => {{
        // SAFETY: a propriedade existe com o tipo do valor, pelos cabeçalhos do ML Kit.
        let _: () = unsafe { msg_send![&*$object, $setter: $value] };
    }};
}

/// As opções de um modelo `.tflite` do app.
fn custom(class: &str, path: &str) -> Result<Object, String> {
    let (class, local) = (ml_class(class)?, ml_class("MLKLocalModel")?);
    // SAFETY: os dois `init` existem, pelos cabeçalhos do ML Kit.
    unsafe {
        let model: Allocated<AnyObject> = msg_send_id![local, alloc];
        let model: Object = msg_send_id![model, initWithPath: &*text(path)];
        let options: Allocated<AnyObject> = msg_send_id![class, alloc];
        Ok(msg_send_id![options, initWithLocalModel: &*model])
    }
}

fn number(value: f64) -> Object {
    // SAFETY: `numberWithDouble:` do NSNumber.
    unsafe { msg_send_id![class!(NSNumber), numberWithDouble: value] }
}

/// `LeftEyeInner` → `left_eye_inner`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn point(p: CGPoint) -> Value {
    json!({ "x": p.x, "y": p.y })
}

/// O MLKVisionPoint.
fn vision_point(p: &AnyObject) -> CGPoint {
    CGPoint { x: get_plain!(p, x: CGFloat), y: get_plain!(p, y: CGFloat) }
}

fn with_rect(mut value: Value, rect: CGRect) -> Value {
    for (name, v) in [("x", rect.origin.x), ("y", rect.origin.y), ("width", rect.size.width), ("height", rect.size.height)] {
        value[name] = json!(v);
    }
    value
}

const FORMATS: [&str; 13] = ["code128", "code39", "code93", "codabar", "data_matrix", "ean13", "ean8", "itf", "qr", "upc_a", "upc_e", "pdf417", "aztec"];
const KINDS: [&str; 13] = ["text", "contact", "email", "isbn", "phone", "product", "sms", "text", "url", "wifi", "geo", "calendar_event", "driver_license"];

fn barcodes(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let found = results(wire, picture, |r| {
        let wanted = r["formats"].as_array().cloned().unwrap_or_default();
        let mask = wanted.iter().filter_map(|f| FORMATS.iter().position(|n| f == n)).fold(0isize, |m, i| m | 1 << i);
        let class = ml_class("MLKBarcodeScannerOptions")?;
        // SAFETY: o `init` existe, pelos cabeçalhos do ML Kit (0xFFFF: todos os formatos).
        let options: Object = unsafe {
            let options: Allocated<AnyObject> = msg_send_id![class, alloc];
            msg_send_id![options, initWithFormats: if mask == 0 { 0xffff } else { mask }]
        };
        detector!("MLKBarcodeScanner", barcodeScannerWithOptions, options)
    })?;
    let one = |b: Object| {
        let format = get_plain!(b, format: isize);
        let corners: Vec<Value> = items(get!(b, cornerPoints)).iter().map(|v| point(get_plain!(v, CGPointValue: CGPoint))).collect();
        let value = json!({
            "format": FORMATS.iter().enumerate().find(|(i, _)| format == 1 << i).map_or("", |(_, n)| n),
            "kind": usize::try_from(get_plain!(b, valueType: isize)).ok().and_then(|i| KINDS.get(i)).unwrap_or(&"text"),
            "text": get_text!(b, rawValue),
            "display_text": get_text!(b, displayValue),
            "corners": corners,
        });
        with_rect(value, get_plain!(b, frame: CGRect))
    };
    Ok(json!({ "items": items(Some(found)).into_iter().map(one).collect::<Vec<_>>() }))
}

fn faces(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let found = results(wire, picture, |r| {
        let options = new("MLKFaceDetectorOptions")?;
        // 1: desligado (ou rápido); 2: ligado (ou preciso).
        let mode = |name: &str| if r[name] == true { 2isize } else { 1 };
        set!(options, setPerformanceMode: mode("accurate"));
        set!(options, setLandmarkMode: mode("landmarks"));
        set!(options, setContourMode: mode("contours"));
        set!(options, setClassificationMode: mode("classify"));
        set!(options, setMinFaceSize: r["min_size"].as_f64().unwrap_or(0.1));
        set!(options, setTrackingEnabled: r["tracking"] == true);
        detector!("MLKFaceDetector", faceDetectorWithOptions, options)
    })?;
    let one = |f: Object| {
        let landmarks: Vec<Value> = items(get!(f, landmarks))
            .iter()
            .filter_map(|l| {
                let mut p = point(vision_point(&*get!(l, position)?));
                p["part"] = snake(&get_text!(l, type)).into();
                Some(p)
            })
            .collect();
        let contours: Vec<Value> = items(get!(f, contours))
            .iter()
            .map(|c| json!({ "outline": snake(&get_text!(c, type)), "points": items(get!(c, points)).iter().map(|p| point(vision_point(p))).collect::<Vec<_>>() }))
            .collect();
        let chance = |has: bool, value: CGFloat| if has { value } else { -1.0 };
        let value = json!({
            "tracking_id": if get_plain!(f, hasTrackingID: bool) { get_plain!(f, trackingID: isize) } else { -1 },
            "pitch": get_plain!(f, headEulerAngleX: CGFloat),
            "yaw": get_plain!(f, headEulerAngleY: CGFloat),
            "roll": get_plain!(f, headEulerAngleZ: CGFloat),
            "smile": chance(get_plain!(f, hasSmilingProbability: bool), get_plain!(f, smilingProbability: CGFloat)),
            "left_eye_open": chance(get_plain!(f, hasLeftEyeOpenProbability: bool), get_plain!(f, leftEyeOpenProbability: CGFloat)),
            "right_eye_open": chance(get_plain!(f, hasRightEyeOpenProbability: bool), get_plain!(f, rightEyeOpenProbability: CGFloat)),
            "landmarks": landmarks,
            "contours": contours,
        });
        with_rect(value, get_plain!(f, frame: CGRect))
    };
    Ok(json!({ "items": items(Some(found)).into_iter().map(one).collect::<Vec<_>>() }))
}

/// O MLKImageLabel e o MLKObjectLabel.
fn label(l: &Object) -> Value {
    json!({ "text": get_text!(l, text), "confidence": get_plain!(l, confidence: f32), "index": get_plain!(l, index: isize) })
}

fn labels(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let max = wire.json["max_results"].as_i64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
    let found = results(wire, picture, |r| {
        let model = r["model"].as_str().unwrap_or_default();
        let options = if model.is_empty() { new("MLKImageLabelerOptions")? } else { custom("MLKCustomImageLabelerOptions", model)? };
        set!(options, setConfidenceThreshold: &*number(r["min_confidence"].as_f64().unwrap_or(0.5)));
        if let Some(max) = max.filter(|_| !model.is_empty()) {
            set!(options, setMaxResultCount: max as isize);
        }
        detector!("MLKImageLabeler", imageLabelerWithOptions, options)
    })?;
    Ok(json!({ "items": items(Some(found)).iter().take(max.unwrap_or(usize::MAX)).map(label).collect::<Vec<_>>() }))
}

fn objects(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let found = results(wire, picture, |r| {
        let model = r["model"].as_str().unwrap_or_default();
        let options = if model.is_empty() { new("MLKObjectDetectorOptions")? } else { custom("MLKCustomObjectDetectorOptions", model)? };
        set!(options, setDetectorMode: isize::from(r["tracking"] == true));
        set!(options, setShouldEnableMultipleObjects: r["multiple"] == true);
        set!(options, setShouldEnableClassification: r["classify"] == true);
        if !model.is_empty() {
            set!(options, setClassificationConfidenceThreshold: &*number(r["min_confidence"].as_f64().unwrap_or(0.5)));
            if let Some(max) = r["max_results"].as_i64().filter(|n| *n > 0) {
                set!(options, setMaxPerObjectLabelCount: max as isize);
            }
        }
        detector!("MLKObjectDetector", objectDetectorWithOptions, options)
    })?;
    let one = |o: Object| {
        let id = get!(o, trackingID).map_or(-1, |n| get_plain!(n, integerValue: isize));
        with_rect(json!({ "tracking_id": id, "labels": items(get!(o, labels)).iter().map(label).collect::<Vec<_>>() }), get_plain!(o, frame: CGRect))
    };
    Ok(json!({ "items": items(Some(found)).into_iter().map(one).collect::<Vec<_>>() }))
}

fn pose(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let found = results(wire, picture, |r| {
        let options = new(if r["accurate"] == true { "MLKAccuratePoseDetectorOptions" } else { "MLKPoseDetectorOptions" })?;
        set!(options, setDetectorMode: isize::from(r["tracking"] == true));
        detector!("MLKPoseDetector", poseDetectorWithOptions, options)
    })?;
    let part = |name: String| match name.as_str() {
        "LeftToe" => "left_foot_index".to_string(),
        "RightToe" => "right_foot_index".to_string(),
        other => snake(other.trim_end_matches("Finger")),
    };
    // O ML Kit acha uma pessoa só.
    let landmarks = items(Some(found)).first().map(|p| items(get!(p, landmarks))).unwrap_or_default();
    let one = |l: &Object| {
        let position = get!(l, position)?;
        let mut value = point(vision_point(&position));
        value["z"] = json!(get_plain!(position, z: CGFloat));
        value["part"] = part(get_text!(l, type)).into();
        value["confidence"] = json!(get_plain!(l, inFrameLikelihood: f32));
        Some(value)
    };
    Ok(json!({ "items": landmarks.iter().filter_map(one).collect::<Vec<_>>() }))
}

fn selfie(wire: &Wire, picture: Picture) -> Result<(Value, Vec<u8>), String> {
    let mask = results(wire, &picture, |r| {
        let options = new("MLKSelfieSegmenterOptions")?;
        set!(options, setSegmenterMode: isize::from(r["tracking"] == true));
        detector!("MLKSegmenter", segmenterWithOptions, options)
    })?;
    let buffer = get_plain!(mask, buffer: *mut CVBuffer);
    let (width, height) = (picture.width, picture.height);
    let mut blob = picture.pixels;
    // SAFETY: o buffer é da máscara, viva até o fim da função; é travado para leitura, e cada linha é
    // lida dentro de `width` números de 32 bits (o formato da máscara, pela documentação).
    unsafe {
        if buffer.is_null() || CVPixelBufferGetWidth(buffer) != width || CVPixelBufferGetHeight(buffer) != height || CVPixelBufferLockBaseAddress(buffer, 1) != 0 {
            return Err(t("o ML Kit não devolveu a máscara"));
        }
        let (base, row) = (CVPixelBufferGetBaseAddress(buffer), CVPixelBufferGetBytesPerRow(buffer));
        if !base.is_null() && row >= width * 4 {
            for y in 0..height {
                let line = base.add(y * row).cast::<f32>();
                blob.extend((0..width).map(|x| (line.add(x).read_unaligned().clamp(0.0, 1.0) * 255.0).round() as u8));
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, 1);
    }
    Ok((json!({ "width": width, "height": height }), blob))
}

// ---------------------------------------------------------------------------
// Os modelos por língua

fn unknown(language: &str) -> String {
    tf("o ML Kit não tem a língua {0}", &[&language])
}

/// As línguas da tradução (o `MLKTranslateAllLanguages`).
const TRANSLATED: &str = "af ar be bg bn ca cs cy da de el en eo es et fa fi fr ga gl gu he hi hr ht hu id is it ja ka kn ko lt lv mk mr ms mt nl no pl pt ro ru sk sl sq sv sw ta te th tl tr uk ur vi zh";
/// As línguas dos dados de um texto (o `MLKEntityExtractionAllModelIdentifiers`).
const EXTRACTED: [(&str, &str); 15] = [
    ("ar", "arabic"),
    ("zh", "chinese"),
    ("nl", "dutch"),
    ("en", "english"),
    ("fr", "french"),
    ("de", "german"),
    ("it", "italian"),
    ("ja", "japanese"),
    ("ko", "korean"),
    ("pl", "polish"),
    ("pt", "portuguese"),
    ("ru", "russian"),
    ("es", "spanish"),
    ("th", "thai"),
    ("tr", "turkish"),
];

/// A língua sem o país: pt-BR e pt-PT são a mesma.
fn base(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

fn translated(language: &str) -> Result<String, String> {
    let tag = base(language);
    // O código antigo do hebraico e o do norueguês do sistema.
    let tag = match tag.as_str() {
        "iw" => "he".to_string(),
        "nb" | "nn" => "no".to_string(),
        _ => tag,
    };
    if TRANSLATED.split(' ').any(|l| l == tag) { Ok(tag) } else { Err(unknown(language)) }
}

fn extracted(language: &str) -> Result<&'static str, String> {
    let tag = base(language);
    EXTRACTED.iter().find(|(l, _)| *l == tag).map(|(_, id)| *id).ok_or_else(|| unknown(language))
}

/// O identificador da escrita à mão de `language`.
fn ink_identifier(language: &str) -> Result<Object, String> {
    let class = ml_class("MLKDigitalInkRecognitionModelIdentifier")?;
    // SAFETY: o método existe, pelos cabeçalhos do ML Kit; `modelIdentifierForLanguageTag:` devolve
    // nil para a língua que não há.
    let id: Option<Object> = unsafe { msg_send_id![class, modelIdentifierForLanguageTag: &*text(language)] };
    id.ok_or_else(|| unknown(language))
}

fn ink_model(identifier: &AnyObject) -> Result<Object, String> {
    let class = ml_class("MLKDigitalInkRecognitionModel")?;
    // SAFETY: o `init` existe, pelos cabeçalhos do ML Kit.
    unsafe {
        let model: Allocated<AnyObject> = msg_send_id![class, alloc];
        Ok(msg_send_id![model, initWithModelIdentifier: identifier])
    }
}

/// O modelo de `language` do item.
fn remote_model(item: &str, language: &str) -> Result<Object, String> {
    match item {
        "Ink" => ink_model(&*ink_identifier(language)?),
        "Translate" => {
            let class = ml_class("MLKTranslateRemoteModel")?;
            // SAFETY: a fábrica existe, pelo cabeçalho do ML Kit.
            Ok(unsafe { msg_send_id![class, translateRemoteModelWithLanguage: &*text(&translated(language)?)] })
        }
        _ => {
            let class = ml_class("MLKEntityExtractionRemoteModel")?;
            // SAFETY: a fábrica existe, pelo cabeçalho do ML Kit.
            Ok(unsafe { msg_send_id![class, entityExtractorRemoteModelWithIdentifier: &*text(extracted(language)?)] })
        }
    }
}

fn manager() -> Result<Object, String> {
    let class = ml_class("MLKModelManager")?;
    // SAFETY: a fábrica existe, pelos cabeçalhos do ML Kit.
    Ok(unsafe { msg_send_id![class, modelManager] })
}

fn is_there(manager: &AnyObject, model: &AnyObject) -> bool {
    // SAFETY: o método existe, pelos cabeçalhos do ML Kit.
    unsafe { msg_send![manager, isModelDownloaded: model] }
}

/// Avisa quando o observador sai do escopo que ele não ouve mais.
struct Observer(Object, Object);

impl Drop for Observer {
    fn drop(&mut self) {
        // SAFETY: tira do centro o observador que ele mesmo devolveu.
        unsafe {
            let _: () = msg_send![&*self.0, removeObserver: &*self.1];
        }
    }
}

/// Baixa `model`, com o andamento, se ele falta.
fn download(job: &MlJob, model: &AnyObject) -> Result<(), String> {
    let manager = manager()?;
    if is_there(&manager, model) {
        return Ok(());
    }
    let (sender, ended) = mpsc::channel();
    let sender = Mutex::new(sender);
    let wanted = get_text!(model, name);
    let block = RcBlock::new(move |note: *mut AnyObject| {
        // SAFETY: a notificação está viva durante o bloco; o `userInfo` é um dicionário com o modelo
        // e, na falha, o erro.
        let (name, error) = unsafe {
            let Some(note) = Retained::retain(note) else { return };
            let Some(info) = get!(note, userInfo) else { return };
            let model: Option<Object> = msg_send_id![&*info, objectForKey: &*text("MLKModelDownloadUserInfoKeyRemoteModel")];
            let error: Option<Object> = msg_send_id![&*info, objectForKey: &*text("MLKModelDownloadUserInfoKeyError")];
            (model.map(|m| get_text!(m, name)), error)
        };
        if name.as_deref() == Some(&wanted)
            && let Ok(sender) = sender.lock()
        {
            let _ = sender.send(error.map(|e| failure(Some(e))));
        }
    });
    // SAFETY: o centro guarda uma cópia do bloco até o `Observer` sair; sem objeto e sem fila, ele roda
    // na thread de quem avisa.
    let _observers: Vec<Observer> = ["com.google.mlkit.notif.model-download-did-succeed", "com.google.mlkit.notif.model-download-did-fail"]
        .iter()
        .map(|name| unsafe {
            let center: Object = msg_send_id![class!(NSNotificationCenter), defaultCenter];
            let none: *mut AnyObject = null_mut();
            let observer: Object = msg_send_id![&*center, addObserverForName: &*text(name), object: none, queue: none, usingBlock: &*block];
            Observer(center, observer)
        })
        .collect();
    let conditions = new("MLKModelDownloadConditions")?;
    // SAFETY: o método existe, pelos cabeçalhos do ML Kit.
    let progress: Option<Object> = unsafe { msg_send_id![&*manager, downloadModel: model, conditions: &*conditions] };
    loop {
        match ended.recv_timeout(Duration::from_millis(250)) {
            Ok(None) => return Ok(()),
            Ok(Some(error)) => return Err(error),
            Err(_) if job.cancelled() => return Err(t("cancelado")),
            Err(_) => {
                if is_there(&manager, model) {
                    return Ok(());
                }
                if let Some(p) = &progress {
                    job.partial(MlPartial::Progress { done: get_plain!(p, completedUnitCount: i64), total: get_plain!(p, totalUnitCount: i64) });
                }
            }
        }
    }
}

/// O check_model, o download_model, o delete_model e o models.
fn models(job: &MlJob, wire: &Wire) -> Result<Value, String> {
    let manager = manager()?;
    let action = wire.json["model_action"].as_str().unwrap_or_default();
    if action == "list" {
        // SAFETY: as propriedades e o `allModelIdentifiers` existem, pelos cabeçalhos do ML Kit, e são
        // NSSet (com o `allObjects`).
        let mut names: Vec<String> = match wire.item {
            "Ink" => {
                let class = ml_class("MLKDigitalInkRecognitionModelIdentifier")?;
                // SAFETY: o `allModelIdentifiers` existe, pelo cabeçalho do ML Kit.
                let all: Object = unsafe { msg_send_id![class, allModelIdentifiers] };
                let there = |id: &Object| ink_model(id).is_ok_and(|m| is_there(&manager, &m));
                items(get!(all, allObjects)).iter().filter(|id| there(id)).map(|id| get_text!(id, languageTag)).collect()
            }
            "Translate" => items(get!(manager, downloadedTranslateModels).and_then(|s| get!(s, allObjects))).iter().map(|m| get_text!(m, language)).collect(),
            _ => items(get!(manager, downloadedEntityExtractionModels).and_then(|s| get!(s, allObjects)))
                .iter()
                .filter_map(|m| {
                    let id = get_text!(m, modelIdentifier);
                    EXTRACTED.iter().find(|(_, i)| *i == id).map(|(tag, _)| tag.to_string())
                })
                .collect(),
        };
        names.sort();
        return Ok(json!({ "names": names }));
    }
    let name = wire.json["name"].as_str().unwrap_or_default();
    let model = remote_model(wire.item, name)?;
    match action {
        "download" => download(job, &model)?,
        // SAFETY: o método existe, pelos cabeçalhos do ML Kit, e copia o bloco.
        "delete" if is_there(&manager, &model) => {
            wait_done(job, |block| unsafe {
                let _: () = msg_send![&*manager, deleteDownloadedModel: &*model, completion: block];
            })?;
        }
        _ => {}
    }
    Ok(json!({ "name": name, "state": if is_there(&manager, &model) { "available" } else { "downloadable" } }))
}

// ---------------------------------------------------------------------------
// Os textos

fn ink(job: &MlJob, r: &Value) -> Result<Value, String> {
    let language = r["language"].as_str().unwrap_or_default();
    let model = ink_model(&*ink_identifier(language)?)?;
    download(job, &model)?;
    let class = |name: &str| ml_class(name);
    let (point, stroke, ink, options) = (class("MLKStrokePoint")?, class("MLKStroke")?, class("MLKInk")?, class("MLKDigitalInkRecognizerOptions")?);
    let (area, context, recognizer) = (class("MLKWritingArea")?, class("MLKDigitalInkRecognitionContext")?, class("MLKDigitalInkRecognizer")?);
    let float = |v: &Value| v.as_f64().unwrap_or_default() as f32;
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    // SAFETY: os `init` e os métodos existem com estes tipos, pelos cabeçalhos do ML Kit.
    let result = unsafe {
        let strokes: Vec<Object> = list(&r["strokes"])
            .iter()
            .map(|s| {
                let points = list(&s["points"]);
                let timed = points.last().is_some_and(|p| float(&p["t"]) > 0.0);
                let points: Vec<Object> = points
                    .iter()
                    .map(|p| {
                        let new: Allocated<AnyObject> = msg_send_id![point, alloc];
                        let (x, y) = (float(&p["x"]), float(&p["y"]));
                        if timed { msg_send_id![new, initWithX: x, y: y, t: p["t"].as_f64().unwrap_or_default() as std::ffi::c_long] } else { msg_send_id![new, initWithX: x, y: y] }
                    })
                    .collect();
                let new: Allocated<AnyObject> = msg_send_id![stroke, alloc];
                msg_send_id![new, initWithPoints: &*array(&points)]
            })
            .collect();
        let new: Allocated<AnyObject> = msg_send_id![ink, alloc];
        let ink: Object = msg_send_id![new, initWithStrokes: &*array(&strokes)];
        let (width, height) = (float(&r["width"]), float(&r["height"]));
        let area: Option<Object> = (width > 0.0 && height > 0.0).then(|| {
            let new: Allocated<AnyObject> = msg_send_id![area, alloc];
            msg_send_id![new, initWithWidth: width, height: height]
        });
        let new: Allocated<AnyObject> = msg_send_id![context, alloc];
        let context: Object = msg_send_id![new, initWithPreContext: &*text(r["before"].as_str().unwrap_or_default()), writingArea: area.as_deref()];
        let new: Allocated<AnyObject> = msg_send_id![options, alloc];
        let options: Object = msg_send_id![new, initWithModel: &*model];
        let _: () = msg_send![&*options, setMaxResultCount: r["max_results"].as_i64().unwrap_or(5) as i32];
        let recognizer: Object = msg_send_id![recognizer, digitalInkRecognizerWithOptions: &*options];
        wait(job, |block| {
            let _: () = msg_send![&*recognizer, recognizeInk: &*ink, context: &*context, completion: block];
        })?
    };
    let candidate = |c: &Object| json!({ "text": get_text!(c, text), "score": get!(c, score).map_or(0.0, |n| get_plain!(n, doubleValue: f64)) });
    Ok(json!({ "items": items(result.and_then(|r| get!(r, candidates))).iter().map(candidate).collect::<Vec<_>>() }))
}

fn languages(job: &MlJob, value: &str, confidence: f64) -> Result<Vec<Value>, String> {
    let (class, options) = (ml_class("MLKLanguageIdentification")?, ml_class("MLKLanguageIdentificationOptions")?);
    // SAFETY: os métodos existem com estes tipos, pelos cabeçalhos do ML Kit.
    let found = unsafe {
        let new: Allocated<AnyObject> = msg_send_id![options, alloc];
        let options: Object = msg_send_id![new, initWithConfidenceThreshold: confidence as f32];
        let client: Object = msg_send_id![class, languageIdentificationWithOptions: &*options];
        wait(job, |block| {
            let _: () = msg_send![&*client, identifyPossibleLanguagesForText: &*text(value), completion: block];
        })?
    };
    Ok(items(found).iter().map(|l| json!({ "language": get_text!(l, languageTag), "confidence": get_plain!(l, confidence: f32) })).collect())
}

fn translate(job: &MlJob, r: &Value) -> Result<Value, String> {
    let value = r["text"].as_str().unwrap_or_default();
    let mut source = r["source"].as_str().unwrap_or_default().to_string();
    if source.is_empty() {
        source = languages(job, value, 0.5)?.first().and_then(|l| l["language"].as_str()).filter(|l| *l != "und").unwrap_or_default().to_string();
        if source.is_empty() {
            return Err(t("não foi possível descobrir a língua do texto"));
        }
    }
    let (from, to) = (translated(&source)?, translated(r["target"].as_str().unwrap_or_default())?);
    if from == to {
        return Ok(json!({ "text": value, "source": from }));
    }
    // O inglês vem na biblioteca e é o meio do caminho entre as outras.
    for language in [&from, &to] {
        if language != "en" {
            download(job, &*remote_model("Translate", language)?)?;
        }
    }
    let (class, options) = (ml_class("MLKTranslator")?, ml_class("MLKTranslatorOptions")?);
    // SAFETY: os métodos existem com estes tipos, pelos cabeçalhos do ML Kit.
    let result = unsafe {
        let new: Allocated<AnyObject> = msg_send_id![options, alloc];
        let options: Object = msg_send_id![new, initWithSourceLanguage: &*text(&from), targetLanguage: &*text(&to)];
        let client: Object = msg_send_id![class, translatorWithOptions: &*options];
        wait(job, |block| {
            let _: () = msg_send![&*client, translateText: &*text(value), completion: block];
        })?
    };
    Ok(json!({ "text": result.map(|s| get_text!(s, description)).unwrap_or_default(), "source": from }))
}

fn replies(job: &MlJob, r: &Value) -> Result<Value, String> {
    let (class, message) = (ml_class("MLKSmartReply")?, ml_class("MLKTextMessage")?);
    let list = r["messages"].as_array().cloned().unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    // SAFETY: os métodos existem com estes tipos, pelos cabeçalhos do ML Kit (o tempo, em segundos).
    let result = unsafe {
        let messages: Vec<Object> = list
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let time = m["time"].as_f64().filter(|t| *t > 0.0).map_or(now - (list.len() - i) as f64, |t| t / 1000.0);
                let user = m["user"].as_str().filter(|u| !u.is_empty()).unwrap_or("user");
                let new: Allocated<AnyObject> = msg_send_id![message, alloc];
                msg_send_id![new, initWithText: &*text(m["text"].as_str().unwrap_or_default()), timestamp: time, userID: &*text(user), isLocalUser: m["mine"] == true]
            })
            .collect();
        let client: Object = msg_send_id![class, smartReply];
        wait(job, |block| {
            let _: () = msg_send![&*client, suggestRepliesForMessages: &*array(&messages), completion: block];
        })?
    };
    Ok(json!({ "suggestions": items(result.and_then(|r| get!(r, suggestions))).iter().map(|s| get_text!(s, text)).collect::<Vec<_>>() }))
}

/// O nome de cada dado no ML Kit e no Aylis.
const ENTITIES: [(&str, &str); 11] = [
    ("address", "address"),
    ("datetime", "date_time"),
    ("email", "email"),
    ("flight", "flight_number"),
    ("iban", "iban"),
    ("isbn", "isbn"),
    ("payment_card", "payment_card"),
    ("phone", "phone"),
    ("tracking_number", "tracking_number"),
    ("url", "url"),
    ("money", "money"),
];

/// O valor normalizado de um dado (o mesmo formato do Android); o texto dele, sem isso.
fn entity_value(e: &AnyObject, kind: &str, found: &str) -> Option<String> {
    Some(match kind {
        "date_time" => {
            let d = get!(e, dateTimeEntity)?;
            // Até o dia (4), só a data.
            let format = if get_plain!(d, dateTimeGranularity: isize) <= 4 { "yyyy-MM-dd" } else { "yyyy-MM-dd'T'HH:mm" };
            let date = get!(d, dateTime)?;
            // SAFETY: o NSDateFormatter no formato fixo (`en_US_POSIX`: sem o calendário do usuário).
            unsafe {
                let formatter: Object = msg_send_id![class!(NSDateFormatter), new];
                let locale: Object = msg_send_id![class!(NSLocale), localeWithLocaleIdentifier: &*text("en_US_POSIX")];
                let _: () = msg_send![&*formatter, setLocale: &*locale];
                let _: () = msg_send![&*formatter, setDateFormat: &*text(format)];
                let out: Option<Retained<NSString>> = msg_send_id![&*formatter, stringFromDate: &*date];
                out?.to_string()
            }
        }
        "flight_number" => {
            let f = get!(e, flightNumberEntity)?;
            get_text!(f, airlineCode) + &get_text!(f, flightNumber)
        }
        "iban" => get_text!(get!(e, IBANEntity)?, IBAN),
        "isbn" => get_text!(get!(e, ISBNEntity)?, ISBN),
        "payment_card" => get_text!(get!(e, paymentCardEntity)?, paymentCardNumber),
        "tracking_number" => get_text!(get!(e, trackingNumberEntity)?, parcelTrackingNumber),
        "money" => {
            let m = get!(e, moneyEntity)?;
            format!("{}.{:02} {}", get_plain!(m, integerPart: isize), get_plain!(m, fractionalPart: isize), get_text!(m, unnormalizedCurrency))
        }
        _ => found.to_string(),
    })
}

fn entities(job: &MlJob, r: &Value) -> Result<Value, String> {
    let value = r["text"].as_str().unwrap_or_default();
    let language = r["language"].as_str().unwrap_or_default();
    download(job, &*remote_model("Entities", language)?)?;
    let (class, options, params) = (ml_class("MLKEntityExtractor")?, ml_class("MLKEntityExtractorOptions")?, new("MLKEntityExtractionParams")?);
    let wanted = r["kinds"].as_array().cloned().unwrap_or_default();
    // SAFETY: os métodos existem com estes tipos, pelos cabeçalhos do ML Kit.
    let result = unsafe {
        if !wanted.is_empty() {
            let kinds: Object = msg_send_id![class!(NSMutableSet), set];
            for (native, _) in ENTITIES.iter().filter(|(_, name)| wanted.iter().any(|w| w == name)) {
                let _: () = msg_send![&*kinds, addObject: &*text(native)];
            }
            let _: () = msg_send![&*params, setTypesFilter: &*kinds];
        }
        let new: Allocated<AnyObject> = msg_send_id![options, alloc];
        let options: Object = msg_send_id![new, initWithModelIdentifier: &*text(extracted(language)?)];
        let client: Object = msg_send_id![class, entityExtractorWithOptions: &*options];
        wait(job, |block| {
            let _: () = msg_send![&*client, annotateText: &*text(value), withParams: &*params, completion: block];
        })?
    };
    // A posição vem em caracteres (o emoji conta um), e não em UTF-16 como o resto do iPhone.
    let mut out = Vec::new();
    for a in items(result) {
        let range = get_plain!(a, range: NSRange);
        let found: String = value.chars().skip(range.location).take(range.length).collect();
        let (start, end) = (range.location, range.location.saturating_add(range.length));
        for e in items(get!(a, entities)) {
            let native = get_text!(e, entityType);
            let Some((_, kind)) = ENTITIES.iter().find(|(n, _)| *n == native) else { continue };
            let normal = entity_value(&e, kind, &found).unwrap_or_else(|| found.clone());
            out.push(json!({ "text": found, "kind": kind, "value": normal, "start": start, "end": end }));
        }
    }
    Ok(json!({ "items": out }))
}

fn recognized(wire: &Wire, picture: &Picture) -> Result<Value, String> {
    let script = wire.json["script"].as_str().unwrap_or_default().to_string();
    let found = results(wire, picture, |_| {
        let options = match script.as_str() {
            "chinese" => new("MLKChineseTextRecognizerOptions"),
            "devanagari" => new("MLKDevanagariTextRecognizerOptions"),
            "japanese" => new("MLKJapaneseTextRecognizerOptions"),
            "korean" => new("MLKKoreanTextRecognizerOptions"),
            _ => return detector!("MLKTextRecognizer", textRecognizerWithOptions, new("MLKTextRecognizerOptions")?),
        };
        let options = options.map_err(|_| tf("a escrita {0} não está neste app: ponha um MlKitOcr com ela num form do projeto", &[&script]))?;
        detector!("MLKTextRecognizer", textRecognizerWithOptions, options)
    })?;
    let piece = |p: &Object| with_rect(json!({ "text": get_text!(p, text) }), get_plain!(p, frame: CGRect));
    let mut lines = Vec::new();
    for block in items(get!(found, blocks)) {
        for l in items(get!(block, lines)) {
            let mut line = piece(&l);
            line["words"] = items(get!(l, elements)).iter().map(piece).collect();
            lines.push(line);
        }
    }
    Ok(json!({ "lines": lines }))
}

// ---------------------------------------------------------------------------
// O provedor

fn answer(wire: &Wire, job: &MlJob) -> Result<(Value, Vec<u8>), String> {
    let first = || wire.images.first().ok_or_else(|| t("imagem sem pixels")).and_then(picture);
    let value = match wire.item {
        "Ink" | "Translate" | "Entities" if wire.json.get("model_action").is_some() => models(job, wire)?,
        "Barcodes" => barcodes(wire, &first()?)?,
        "Faces" => faces(wire, &first()?)?,
        "Labels" => labels(wire, &first()?)?,
        "Objects" => objects(wire, &first()?)?,
        "Poses" => pose(wire, &first()?)?,
        "Selfie" => return selfie(wire, first()?),
        "Text" => recognized(wire, &first()?)?,
        "Ink" => ink(job, &wire.json)?,
        "Language" => json!({ "items": languages(job, wire.json["text"].as_str().unwrap_or_default(), wire.json["min_confidence"].as_f64().unwrap_or(0.5))? }),
        "Translate" => translate(job, &wire.json)?,
        "Replies" => replies(job, &wire.json)?,
        "Entities" => entities(job, &wire.json)?,
        _ => return Err(t("o ML Kit do iPhone não tem este recurso: ligue outro em `provider`")),
    };
    Ok((value, Vec::new()))
}

/// O provedor: roda `request` e espera a resposta (na thread do pedido).
pub fn run(request: MlRequest, job: &MlJob) -> Result<MlAnswer, String> {
    let reply = Reply::of(&request);
    let wire = wire::encode(request, |m| wire::model_path(&std::env::temp_dir(), m))?;
    let (value, blob) = autoreleasepool(|_| answer(&wire, job))?;
    wire::decode(reply, &value, blob)
}

/// O texto de `image` (o `MlKitOcr`).
pub fn read_text(image: &Image, script: OcrScript) -> Result<OcrResult, String> {
    let wire = Wire { item: "Text", json: json!({ "script": script.name() }), images: vec![image.clone()] };
    Ok(wire::ocr(&autoreleasepool(|_| answer(&wire, &MlJob::default()))?.0))
}
