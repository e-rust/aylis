//! O ML Kit no Android: cada pedido vai ao Java do pacote `dev.aylis.ml` (posto no app pelo
//! `aylis-tool`, só com os itens que os forms usam) e volta em JSON.

use aylis_core::image::{ImageSource, checked_size};
use aylis_core::messages::t;
use aylis_core::providers::*;
use aylis_core::{Image, PropEnum};
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use serde_json::{Value, json};

use super::OcrScript;
use super::wire::{self, Reply, Wire};

fn vm() -> Result<JavaVM, String> {
    // SAFETY: a VM do processo, mantida pelo android-activity enquanto o app roda.
    unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) }.map_err(|e| e.to_string())
}

/// O erro do JNI; com exceção do Java pendente, a mensagem dela.
fn failure(env: &mut JNIEnv<'_>, e: jni::errors::Error) -> String {
    let Ok(thrown) = env.exception_occurred() else { return e.to_string() };
    let _ = env.exception_clear();
    if thrown.is_null() {
        return e.to_string();
    }
    let text = env.call_method(&thrown, "toString", "()Ljava/lang/String;", &[]).and_then(|v| v.l()).and_then(|s| env.get_string(&JString::from(s)).map(String::from));
    text.unwrap_or_else(|_| {
        let _ = env.exception_clear();
        e.to_string()
    })
}

/// Uma classe do app, pelo class loader dele (o `FindClass` de uma thread nativa só vê as do
/// sistema).
fn app_class<'a>(env: &mut JNIEnv<'a>, name: &str) -> jni::errors::Result<JClass<'a>> {
    // SAFETY: o contexto do processo, uma referência global mantida pelo android-activity.
    let app = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
    let loader = env.call_method(&app, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
    let name = env.new_string(name)?;
    Ok(JClass::from(env.call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[(&name).into()])?.l()?))
}

/// Os bytes da imagem para o Java: o arquivo (lado 0) ou o RGBA.
fn bytes_of(image: &Image) -> Result<(u32, u32, std::borrow::Cow<'_, [u8]>), String> {
    let source = image.source();
    if let ImageSource::Encoded(bytes) = source {
        return Ok((0, 0, bytes.as_slice().into()));
    }
    let (width, height, pixels) = source.to_rgba8().ok_or_else(|| t("imagem sem pixels"))?;
    if pixels.len() != checked_size(width, height)? {
        return Err(t("imagem sem pixels"));
    }
    Ok((width, height, pixels))
}

/// O provedor: roda `request` e espera a resposta (na thread do pedido).
pub fn run(request: MlRequest, job: &MlJob) -> Result<MlAnswer, String> {
    let reply = Reply::of(&request);
    let vm = vm()?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let cache = cache_dir(&mut env).map_err(|e| failure(&mut env, e))?;
    let wire = wire::encode(request, |m| wire::model_path(&cache, m))?;
    let (value, blob) = call(&mut env, &wire, job)?;
    wire::decode(reply, &value, blob)
}

fn cache_dir(env: &mut JNIEnv<'_>) -> jni::errors::Result<std::path::PathBuf> {
    env.with_local_frame(8, |env| {
        // SAFETY: veja `app_class`.
        let app = unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) };
        let dir = env.call_method(&app, "getCacheDir", "()Ljava/io/File;", &[])?.l()?;
        let path = JString::from(env.call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?.l()?);
        Ok(String::from(env.get_string(&path)?).into())
    })
}

fn call(env: &mut JNIEnv<'_>, wire: &Wire, job: &MlJob) -> Result<(Value, Vec<u8>), String> {
    let class = app_class(env, "dev.aylis.ml.Call").map_err(|_| {
        let _ = env.exception_clear();
        t("o ML Kit não está neste app: publique com o componente num form do projeto")
    })?;
    let call = open(env, &class, wire).map_err(|e| failure(env, e))?;
    for image in &wire.images {
        let (width, height, bytes) = bytes_of(image)?;
        env.with_local_frame(8, |env| {
            let array = env.byte_array_from_slice(&bytes)?;
            env.call_method(&call, "image", "([BII)V", &[(&array).into(), JValue::Int(width as i32), JValue::Int(height as i32)]).map(|_| ())
        })
        .map_err(|e| failure(env, e))?;
    }
    env.call_method(&call, "start", "()V", &[]).map_err(|e| failure(env, e))?;
    let stopped = call.clone();
    job.on_stop(move |cancelled| stop(&stopped, cancelled));
    loop {
        let line = env.with_local_frame(8, |env| {
            let line = JString::from(env.call_method(&call, "next", "()Ljava/lang/String;", &[])?.l()?);
            env.get_string(&line).map(String::from)
        });
        let line = line.map_err(|e: jni::errors::Error| failure(env, e))?;
        let value: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(message) = value["error"].as_str() {
            return Err(wire::message(message));
        }
        if let Some(result) = value.get("result") {
            let blob = env.with_local_frame(4, |env| {
                let blob = JByteArray::from(env.call_method(&call, "takeBlob", "()[B", &[])?.l()?);
                if blob.is_null() { Ok(Vec::new()) } else { env.convert_byte_array(&blob) }
            });
            return Ok((result.clone(), blob.map_err(|e| failure(env, e))?));
        }
        if let Some(text) = value["partial"].as_str() {
            job.partial(MlPartial::Text(text.to_string()));
        } else if let Some(text) = value["sentence"].as_str() {
            job.partial(MlPartial::Sentence(text.to_string()));
        } else if let Some(level) = value["level"].as_f64() {
            job.partial(MlPartial::Level(level));
        } else if let Some(p) = value["progress"].as_array() {
            let at = |i: usize| p.get(i).and_then(Value::as_i64).unwrap_or(0);
            job.partial(MlPartial::Progress { done: at(0), total: at(1) });
        } else if let Some(name) = value["call"].as_str() {
            // O agente espera a resposta do app na thread dele; este pedido, aqui.
            let answer = match job.call(name, value["arguments"].as_str().unwrap_or("{}")) {
                Ok(text) => json!({ "result": serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text)) }),
                Err(e) => json!({ "error": e }),
            };
            env.with_local_frame(4, |env| {
                let text = env.new_string(answer.to_string())?;
                env.call_method(&call, "answer", "(Ljava/lang/String;)V", &[(&text).into()]).map(|_| ())
            })
            .map_err(|e| failure(env, e))?;
        }
    }
}

fn open(env: &mut JNIEnv<'_>, class: &JClass<'_>, wire: &Wire) -> jni::errors::Result<GlobalRef> {
    let activity_class = app_class(env, "dev.aylis.AylisActivity")?;
    let activity = env.get_static_field(&activity_class, "current", "Ldev/aylis/AylisActivity;")?.l()?;
    let item = env.new_string(wire.item)?;
    let json = env.new_string(wire.json.to_string())?;
    let signature = "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;)Ldev/aylis/ml/Call;";
    let call = env.call_static_method(class, "open", signature, &[(&activity).into(), (&item).into(), (&json).into()])?.l()?;
    env.new_global_ref(call)
}

/// Cancela o pedido, ou só para de ouvir (`finish`), de qualquer thread.
fn stop(call: &GlobalRef, cancel: bool) {
    let Ok(vm) = vm() else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    if env.call_method(call, if cancel { "cancel" } else { "finish" }, "()V", &[]).is_err() {
        let _ = env.exception_clear();
    }
}

/// O texto de `image` (o `MlKitOcr`).
pub fn read_text(image: &Image, script: OcrScript) -> Result<OcrResult, String> {
    let vm = vm()?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let wire = Wire { item: "Text", json: json!({ "script": script.name() }), images: vec![image.clone()] };
    let (v, _) = call(&mut env, &wire, &MlJob::default())?;
    Ok(wire::ocr(&v))
}
