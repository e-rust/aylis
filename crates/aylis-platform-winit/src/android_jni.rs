//! Android pelo JNI: o teclado virtual completo (a `dev.aylis.AylisActivity` que a
//! publicação põe no APK), a área de transferência, o "voltar" no form principal e a
//! reabertura da Activity num processo novo.
//!
//! O teclado manda edições ("apaga N antes do cursor, M depois, insere") na thread de
//! interface do Java; elas entram numa fila e acordam o laço de eventos do aylis, que as
//! aplica no controle com foco.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;
use jni::{JNIEnv, JavaVM, NativeMethod};
use winit::event_loop::EventLoopProxy;
use winit::platform::android::activity::AndroidApp;

/// Uma mudança pedida pelo teclado do sistema.
pub(crate) enum Edit {
    Text { before: usize, after: usize, text: String },
    /// Código de tecla do Android (`KeyEvent.KEYCODE_*`) e os modificadores (`getMetaState()`).
    Key(i32, i32),
    /// O teclado mudou a seleção: do começo ao fim, em UTF-16, no texto do [`sync_input`].
    Select(i32, i32),
    /// Uma imagem do teclado (a figurinha, o GIF), já gravada no cache do app: o caminho.
    Image(String),
    /// O gerenciador de senhas preencheu o campo (o número do [`aylis_core::autofill`]).
    Fill(i32, String),
    /// O gesto ou o botão Voltar do Android 13 em diante.
    Back,
}

struct State {
    vm: JavaVM,
    activity: GlobalRef,
    /// A Activity é a `AylisActivity` (o teclado completo está disponível).
    aylis_activity: bool,
}

static STATE: OnceLock<State> = OnceLock::new();
static QUEUE: Mutex<VecDeque<Edit>> = Mutex::new(VecDeque::new());
/// Eventos dos WebViews: (id do controle, 0 carregou / 1 navega / 2 mensagem, texto).
static WEB_EVENTS: Mutex<Vec<(u64, i32, String)>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<EventLoopProxy<()>>> = Mutex::new(None);

/// Guarda a VM e a Activity e registra as funções nativas da `AylisActivity`, se for ela.
pub(crate) fn init(app: &AndroidApp, proxy: EventLoopProxy<()>) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(proxy);
    }
    if STATE.get().is_some() {
        return;
    }
    let Ok(vm) = (unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }) else { return };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let Ok(activity) = env.new_global_ref(&activity) else { return };
    let aylis_activity = register(&mut env, activity.as_obj()).is_ok();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    drop(env);
    let _ = STATE.set(State { vm, activity, aylis_activity });
}

fn register(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<()> {
    let loader = env.call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
    let name = env.new_string("dev.aylis.AylisActivity")?;
    let class: JClass = env.call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[(&name).into()])?.l()?.into();
    if !env.is_instance_of(activity, &class)? {
        return Err(jni::errors::Error::JavaException);
    }
    env.register_native_methods(
        &class,
        &[
            NativeMethod { name: "nativeEdit".into(), sig: "(IILjava/lang/String;)V".into(), fn_ptr: native_edit as *mut _ },
            NativeMethod { name: "nativeKey".into(), sig: "(II)V".into(), fn_ptr: native_key as *mut _ },
            NativeMethod { name: "nativeSelect".into(), sig: "(II)V".into(), fn_ptr: native_select as *mut _ },
            NativeMethod { name: "nativeKeyboardImage".into(), sig: "(Ljava/lang/String;)V".into(), fn_ptr: native_keyboard_image as *mut _ },
            NativeMethod { name: "nativeAutofill".into(), sig: "(ILjava/lang/String;)V".into(), fn_ptr: native_autofill as *mut _ },
            NativeMethod { name: "nativeBack".into(), sig: "()V".into(), fn_ptr: native_back as *mut _ },
            NativeMethod { name: "nativeWebEvent".into(), sig: "(JILjava/lang/String;)V".into(), fn_ptr: native_web_event as *mut _ },
            NativeMethod {
                name: "nativeNotification".into(),
                sig: "(JLjava/lang/String;ILjava/lang/String;Ljava/lang/String;)V".into(),
                fn_ptr: native_notification as *mut _,
            },
        ]
        .into_iter()
        .chain(super::android_device::natives())
        .chain(super::android_media::natives())
        .chain(super::textassist_android::natives())
        .collect::<Vec<_>>(),
    )?;
    // O link ou o compartilhar que abriu o app esperava os nativos.
    let _ = env.call_method(activity, "deliverPending", "()V", &[]);
    Ok(())
}

fn push(edit: Edit) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push_back(edit);
    }
    wake();
}

fn wake() {
    if let Ok(w) = WAKE.lock() {
        if let Some(p) = w.as_ref() {
            let _ = p.send_event(());
        }
    }
}

extern "system" fn native_edit(mut env: JNIEnv, _class: JClass, before: jint, after: jint, text: JString) {
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    push(Edit::Text { before: before.max(0) as usize, after: after.max(0) as usize, text });
}

extern "system" fn native_select(_env: JNIEnv, _class: JClass, start: jint, end: jint) {
    push(Edit::Select(start, end));
}

extern "system" fn native_key(_env: JNIEnv, _class: JClass, code: jint, meta: jint) {
    push(Edit::Key(code, meta));
}

extern "system" fn native_keyboard_image(mut env: JNIEnv, _class: JClass, path: JString) {
    if let Ok(path) = env.get_string(&path) {
        push(Edit::Image(path.into()));
    }
}

extern "system" fn native_autofill(mut env: JNIEnv, _class: JClass, number: jint, text: JString) {
    if let Ok(text) = env.get_string(&text) {
        push(Edit::Fill(number, text.into()));
    }
}

extern "system" fn native_back(_env: JNIEnv, _class: JClass) {
    push(Edit::Back);
}

extern "system" fn native_web_event(mut env: JNIEnv, _class: JClass, id: jni::sys::jlong, kind: jint, text: JString) {
    let text: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    if let Ok(mut q) = WEB_EVENTS.lock() {
        q.push((id as u64, kind, text));
    }
    wake();
}

/// Entrega os toques nas notificações à thread da interface (definido pelo serviço).
static NOTIFY_POSTER: OnceLock<aylis_core::Poster> = OnceLock::new();

/// O toque numa notificação: o componente (o número e o caminho), o botão (vazio: o corpo), o
/// id e a `tag` do app. Vai para o [`aylis_core::Ui::fire_notification`].
extern "system" fn native_notification(mut env: JNIEnv, _class: JClass, component: jni::sys::jlong, action: JString, id: jint, tag: JString, path: JString) {
    let mut text = |s: &JString| -> String { env.get_string(s).map(Into::into).unwrap_or_default() };
    let tap = aylis_core::platform::NotificationActivation {
        id: id as u32,
        tag: text(&tag),
        action: text(&action),
        inputs: Vec::new(),
        component: text(&path),
        component_id: component as u64,
        background: false,
    };
    let Some(poster) = NOTIFY_POSTER.get() else { return };
    poster.post(move |ui| {
        ui.fire_notification(&tap, false);
    });
}

/// Um `String[]` do Java.
pub(crate) fn string_array<'a, 's>(env: &mut JNIEnv<'a>, items: impl ExactSizeIterator<Item = &'s str>) -> jni::errors::Result<jni::objects::JObjectArray<'a>> {
    let array = env.new_object_array(items.len() as i32, "java/lang/String", JObject::null())?;
    for (i, s) in items.enumerate() {
        let js = env.new_string(s)?;
        env.set_object_array_element(&array, i as i32, &js)?;
    }
    Ok(array)
}

/// As notificações do Android (`NotificationManager`, pela `AylisActivity`): canal,
/// prioridade, imagem, botões, progresso; o toque volta como `on_click`/`on_action`.
pub(crate) struct Notifications;

impl Notifications {
    pub(crate) fn new(poster: aylis_core::Poster) -> Self {
        let _ = NOTIFY_POSTER.set(poster);
        Self
    }
}

impl aylis_core::platform::NotificationService for Notifications {
    fn notify(&mut self, n: &aylis_core::platform::SystemNotification) -> Result<(), String> {
        use aylis_core::platform::NotificationPriority;
        let importance = match n.priority {
            NotificationPriority::Low => 2,
            NotificationPriority::Default => 3,
            NotificationPriority::High => 4,
        };
        // Sem os bytes, a imagem pode ser um arquivo do aparelho.
        let png = if n.image_png.is_empty() && !n.image.is_empty() { std::fs::read(&n.image).unwrap_or_default() } else { n.image_png.clone() };
        let progress = n.progress.map_or(-1, |p| (p.clamp(0.0, 1.0) * 1000.0) as i32);
        let channel = if n.channel.is_empty() { "geral" } else { n.channel.as_str() };
        let channel_name = if n.channel_name.is_empty() { channel } else { n.channel_name.as_str() };
        with_env(|env, a| {
            let ids = string_array(env, n.actions.iter().map(|(id, _)| id.as_str()))?;
            let titles = string_array(env, n.actions.iter().map(|(_, t)| t.as_str()))?;
            let (ch, chn, title, text) = (env.new_string(channel)?, env.new_string(channel_name)?, env.new_string(&n.title)?, env.new_string(&n.body)?);
            let png = env.byte_array_from_slice(&png)?;
            let (tag, path) = (env.new_string(&n.tag)?, env.new_string(&n.component_path)?);
            env.call_method(
                a,
                "showNotification",
                "(ILjava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;[BZ[Ljava/lang/String;[Ljava/lang/String;ZIJZLjava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Int(n.id as i32),
                    (&ch).into(),
                    (&chn).into(),
                    JValue::Int(importance),
                    (&title).into(),
                    (&text).into(),
                    (&png).into(),
                    JValue::Bool(n.big_image.into()),
                    (&ids).into(),
                    (&titles).into(),
                    JValue::Bool(n.ongoing.into()),
                    JValue::Int(progress),
                    JValue::Long(n.component.map_or(0, |c| c.to_u64() as i64)),
                    JValue::Bool(n.full_screen.into()),
                    (&tag).into(),
                    (&path).into(),
                ],
            )
            .map(|_| ())
        })
        .ok_or_else(|| "notificação: a AylisActivity não respondeu".to_string())
    }

    fn cancel(&mut self, id: u32) -> Result<(), String> {
        with_env(|env, a| env.call_method(a, "cancelNotification", "(I)V", &[JValue::Int(id as i32)]).map(|_| ())).ok_or_else(|| "notificação: a AylisActivity não respondeu".to_string())
    }

    fn cancel_all(&mut self) -> Result<(), String> {
        with_env(|env, a| env.call_method(a, "cancelAllNotifications", "()V", &[]).map(|_| ())).ok_or_else(|| "notificação: a AylisActivity não respondeu".to_string())
    }
}

/// Os eventos dos WebViews desde a última vez. (As funções do WebView só são usadas com o
/// recurso `webview`; sem ele, ficam sem uso — daí o `allow`.)
#[cfg_attr(not(android_webview), allow(dead_code))]
pub(crate) fn take_web_events() -> Vec<(u64, i32, String)> {
    WEB_EVENTS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

/// A Activity é a `AylisActivity` (com os serviços em Java dela).
pub(crate) fn has_aylis_activity() -> bool {
    STATE.get().is_some_and(|s| s.aylis_activity)
}

/// O WebView está disponível (a Activity é a `AylisActivity`).
pub(crate) fn has_webview() -> bool {
    STATE.get().is_some_and(|s| s.aylis_activity)
}

#[cfg_attr(not(android_webview), allow(dead_code))]
pub(crate) fn web_create(id: u64, scripts: bool) {
    with_env(|env, a| env.call_method(a, "webCreate", "(JZ)V", &[JValue::Long(id as i64), JValue::Bool(u8::from(scripts))]).map(|_| ()));
}

#[cfg_attr(not(android_webview), allow(dead_code))]
pub(crate) fn web_load(id: u64, url: &str, html: &str) {
    with_env(|env, a| {
        let (u, h) = (env.new_string(url)?, env.new_string(html)?);
        env.call_method(a, "webLoad", "(JLjava/lang/String;Ljava/lang/String;)V", &[JValue::Long(id as i64), (&u).into(), (&h).into()]).map(|_| ())
    });
}

/// Posição e tamanho em pixels da janela, e as partes que aparecem (`x, y, largura, altura`
/// em sequência, em pixels da janela; `None`: inteira; vazio: nada aparece).
#[cfg_attr(not(android_webview), allow(dead_code))]
pub(crate) fn web_bounds(id: u64, x: i32, y: i32, width: i32, height: i32, visible: bool, parts: Option<&[i32]>, touchable: bool) {
    with_env(|env, a| {
        let parts = match parts {
            Some(p) => {
                let array = env.new_int_array(p.len() as i32)?;
                env.set_int_array_region(&array, 0, p)?;
                JObject::from(array)
            }
            None => JObject::null(),
        };
        env.call_method(
            a,
            "webBounds",
            "(JIIIIZ[IZ)V",
            &[
                JValue::Long(id as i64),
                JValue::Int(x),
                JValue::Int(y),
                JValue::Int(width),
                JValue::Int(height),
                JValue::Bool(visible.into()),
                (&parts).into(),
                JValue::Bool(touchable.into()),
            ],
        )
        .map(|_| ())
    });
}

/// 0 JavaScript, 1 voltar, 2 avançar, 3 recarregar, 4 fechar.
#[cfg_attr(not(android_webview), allow(dead_code))]
pub(crate) fn web_command(id: u64, cmd: i32, text: &str) {
    with_env(|env, a| {
        let t = env.new_string(text)?;
        env.call_method(a, "webCommand", "(JILjava/lang/String;)V", &[JValue::Long(id as i64), JValue::Int(cmd), (&t).into()]).map(|_| ())
    });
}

/// As edições que chegaram desde a última vez.
pub(crate) fn take() -> Vec<Edit> {
    let edits: Vec<Edit> = QUEUE.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
    let counted = edits.iter().filter(|e| matches!(e, Edit::Text { .. } | Edit::Select(..)) || matches!(e, Edit::Key(code, _) if *code != RESYNC_KEY)).count();
    TAKEN.fetch_add(counted as i32, std::sync::atomic::Ordering::Relaxed);
    edits
}

pub(crate) fn with_env<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let state = STATE.get()?;
    let mut env = state.vm.attach_current_thread().ok()?;
    let result = f(&mut env, state.activity.as_obj());
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.ok()
}

/// Mostra ou esconde o teclado completo. `false` se a Activity não é a `AylisActivity`
/// (a plataforma usa então o teclado simples do winit). `images`: os tipos de imagem que o campo
/// aceita do teclado.
pub(crate) fn show_keyboard(show: bool, kind: i32, images: &[String]) -> bool {
    if !STATE.get().is_some_and(|s| s.aylis_activity) {
        return false;
    }
    with_env(|env, activity| {
        let images = string_array(env, images.iter().map(String::as_str))?;
        env.call_method(activity, "showKeyboard", "(ZI[Ljava/lang/String;)V", &[JValue::Bool(show.into()), JValue::Int(kind), (&images).into()]).map(|_| ())
    })
    .is_some()
}

/// A tecla que não é tecla: a `AylisActivity` não aplicou a seleção mandada, porque o teclado já
/// tinha escrito mais (`nativeKey` com este código).
pub(crate) const RESYNC_KEY: i32 = -1;

/// Quantas edições do teclado já saíram da fila: a seleção mandada vale para esse ponto, e a
/// `AylisActivity` a recusa se já houver outra ([`RESYNC_KEY`]).
static TAKEN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// O texto em volta do cursor e a seleção do campo com foco, para o teclado do sistema.
pub(crate) fn sync_input(text: &str, start: i32, end: i32) {
    if !STATE.get().is_some_and(|s| s.aylis_activity) {
        return;
    }
    let taken = TAKEN.load(std::sync::atomic::Ordering::Relaxed);
    with_env(|env, a| {
        let text = env.new_string(text)?;
        env.call_method(a, "syncInput", "(ILjava/lang/String;II)V", &[JValue::Int(taken), (&text).into(), JValue::Int(start), JValue::Int(end)]).map(|_| ())
    });
}

/// O gerenciador de senhas do Android: os campos vão para a `InputView`, a vista que tem o foco e o
/// teclado (é nela que a sugestão aparece na faixa do teclado, do Android 11 em diante).
pub(crate) struct Autofill;

impl aylis_core::autofill::AutofillService for Autofill {
    fn update(&mut self, state: &aylis_core::autofill::AutofillState) {
        let scale = crate::window_input::autofill_scale();
        let px = |v: f32| (f64::from(v) * scale).round() as i32;
        let data: Vec<i32> = state
            .fields
            .iter()
            .flat_map(|f| [f.number, f.content as i32, i32::from(f.secret), px(f.rect.x), px(f.rect.y), px(f.rect.width), px(f.rect.height)])
            .collect();
        with_env(|env, a| {
            let numbers = env.new_int_array(data.len() as i32)?;
            env.set_int_array_region(&numbers, 0, &data)?;
            let values = string_array(env, state.fields.iter().map(|f| f.text.as_str()))?;
            env.call_method(a, "autofillFields", "([I[Ljava/lang/String;I)V", &[(&numbers).into(), (&values).into(), JValue::Int(state.focused.unwrap_or(-1))]).map(|_| ())
        });
    }

    fn finish(&mut self, save: bool) {
        with_env(|env, a| env.call_method(a, "finishAutofill", "(Z)V", &[JValue::Bool(save.into())]).map(|_| ()));
    }
}

/// As faixas das barras do sistema são do núcleo com a `AylisActivity`: a `NativeActivity` toma
/// a superfície da janela, e a `DecorView` não desenha o fundo delas (o `setStatusBarColor` não
/// aparece); do Android 15 em diante (com o `targetSdk` 35+) o app ainda fica atrás das barras,
/// e a `AylisActivity` devolve o conteúdo à área livre.
pub(crate) fn paints_bar_strips() -> bool {
    STATE.get().is_some_and(|s| s.aylis_activity)
}

/// A espessura da barra de navegação em cada borda (esquerda, cima, direita, baixo), em
/// pixels; zero com ela escondida.
pub(crate) fn navigation_bar_insets() -> Option<[i32; 4]> {
    with_env(|env, activity| {
        let array = jni::objects::JIntArray::from(env.call_method(activity, "navigationBarInsets", "()[I", &[])?.l()?);
        let mut out = [0i32; 4];
        env.get_int_array_region(&array, 0, &mut out)?;
        Ok(out)
    })
}

/// Pinta a barra de status com `status` e a de navegação com `navigation` (ARGB), os ícones
/// escuros onde `light_*` (fundo claro), e mostra ou esconde cada uma (o `SystemBars`).
pub(crate) fn set_system_bars(status: u32, navigation: u32, light_status: bool, light_navigation: bool, show_status: bool, show_navigation: bool) -> bool {
    if !STATE.get().is_some_and(|s| s.aylis_activity) {
        return false;
    }
    with_env(|env, activity| {
        env.call_method(
            activity,
            "setSystemBars",
            "(IIZZZZ)V",
            &[
                JValue::Int(status as i32),
                JValue::Int(navigation as i32),
                JValue::Bool(light_status.into()),
                JValue::Bool(light_navigation.into()),
                JValue::Bool(show_status.into()),
                JValue::Bool(show_navigation.into()),
            ],
        )
        .map(|_| ())
    })
    .is_some()
}

/// O `FLAG_SECURE` da janela (o `capture_excluded` do `WindowSettings`), na thread da interface do
/// Java.
pub(crate) fn set_secure(on: bool) -> bool {
    if !STATE.get().is_some_and(|s| s.aylis_activity) {
        return false;
    }
    with_env(|env, activity| env.call_method(activity, "setSecure", "(Z)V", &[JValue::Bool(on.into())]).map(|_| ())).is_some()
}

/// Pede a orientação da tela (`ActivityInfo.SCREEN_ORIENTATION_*`: -1 gira com o aparelho, 0
/// deitado, 1 em pé, 6 e 7 deitado e em pé nos dois sentidos). Método da própria `Activity`:
/// vale também sem a `AylisActivity`, e por cima do `screenOrientation` do manifesto.
pub(crate) fn set_requested_orientation(code: i32) -> bool {
    with_env(|env, activity| env.call_method(activity, "setRequestedOrientation", "(I)V", &[JValue::Int(code)]).map(|_| ())).is_some()
}

/// "Voltar" no form principal: o app vai para segundo plano, como os apps do Android 12
/// em diante (a Activity continua viva e volta como estava).
pub(crate) fn move_task_to_back() -> bool {
    with_env(|env, activity| env.call_method(activity, "moveTaskToBack", "(Z)Z", &[JValue::Bool(1)])?.z()).unwrap_or(false)
}

/// O primeiro quadro saiu: a tela de abertura do sistema pode sair.
pub(crate) fn first_frame() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        with_env(|env, a| env.call_method(a, "firstFrame", "()V", &[]).map(|_| ()));
    });
}

/// O app pega o próximo Voltar (`true`) ou o deixa com o sistema. Só fala com o Java quando muda.
pub(crate) fn catch_back(inside: bool) {
    static NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if NOW.load(std::sync::atomic::Ordering::Relaxed) != inside
        && with_env(|env, a| env.call_method(a, "catchBack", "(Z)V", &[JValue::Bool(inside.into())]).map(|_| ())).is_some()
    {
        NOW.store(inside, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Pede ao Android a mesma Activity (a mesma intenção) numa tarefa nova; o processo atual
/// sai em seguida e o sistema cria outro para ela.
pub(crate) fn restart_activity(app: &AndroidApp) -> jni::errors::Result<()> {
    // Ponteiros do próprio android-activity, válidos enquanto o `app` existir.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread()?;
    let intent = env.call_method(&activity, "getIntent", "()Landroid/content/Intent;", &[])?.l()?;
    // FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TASK
    env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[(0x1000_0000 | 0x0000_8000).into()])?;
    env.call_method(&activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
    Ok(())
}

/// A área de transferência do Android (`ClipboardManager`).
pub(crate) struct Clipboard;

fn clipboard_manager<'a>(env: &mut JNIEnv<'a>, activity: &JObject) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string("clipboard")?;
    env.call_method(activity, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[(&name).into()])?.l()
}

/// Publica a imagem (com o texto e o HTML do mesmo conteúdo) para os outros apps. `false`: não
/// deu, e só o texto vai.
fn set_clip_image(image: &aylis_core::Image, content: &aylis_core::clipboard::ClipboardContent) -> bool {
    use aylis_core::image::ImageSource;
    // Um arquivo de imagem vai como está; os pixels, em PNG (quem codifica é o Android).
    let (bytes, width, height, extension): (std::borrow::Cow<'_, [u8]>, u32, u32, &str) = match image.source() {
        ImageSource::Encoded(b) => {
            let extension = match b.as_slice() {
                [0x89, b'P', b'N', b'G', ..] => "png",
                [0xFF, 0xD8, ..] => "jpg",
                [b'G', b'I', b'F', ..] => "gif",
                [b'R', b'I', b'F', b'F', ..] => "webp",
                _ => return false,
            };
            (b.as_slice().into(), 0, 0, extension)
        }
        _ => match aylis_core::clipboard::rgba(image) {
            Some((w, h, pixels)) => (pixels, w, h, "png"),
            None => return false,
        },
    };
    with_env(|env, a| {
        let data = env.byte_array_from_slice(&bytes)?;
        let extension = env.new_string(extension)?;
        let text = |t: &Option<String>| -> jni::errors::Result<JObject> { t.as_ref().map_or(Ok(JObject::null()), |t| env.new_string(t).map(JObject::from)) };
        let (plain, html) = (text(&content.text)?, text(&content.html)?);
        env.call_method(
            a,
            "clipImage",
            "([BIILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
            &[(&data).into(), JValue::Int(width as i32), JValue::Int(height as i32), (&extension).into(), (&plain).into(), (&html).into()],
        )?
        .z()
    })
    .unwrap_or(false)
}

impl aylis_core::platform::ClipboardService for Clipboard {
    fn get_text(&mut self) -> Option<String> {
        with_env(|env, activity| {
            let cm = clipboard_manager(env, activity)?;
            let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
            if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? == 0 {
                return Ok(None);
            }
            let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
            // Uma imagem ou um arquivo copiado: o endereço `content://` não é texto de ninguém.
            if env.call_method(&item, "getText", "()Ljava/lang/CharSequence;", &[])?.l()?.is_null() {
                let uri = env.call_method(&item, "getUri", "()Landroid/net/Uri;", &[])?.l()?;
                if !uri.is_null() {
                    let scheme = env.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?.l()?;
                    if !scheme.is_null() && String::from(env.get_string(&JString::from(scheme))?) == "content" {
                        return Ok(None);
                    }
                }
            }
            let text = env.call_method(&item, "coerceToText", "(Landroid/content/Context;)Ljava/lang/CharSequence;", &[activity.into()])?.l()?;
            if text.is_null() {
                return Ok(None);
            }
            let s = env.call_method(&text, "toString", "()Ljava/lang/String;", &[])?.l()?;
            Ok(Some(env.get_string(&JString::from(s))?.into()))
        })
        .flatten()
    }

    fn set_text(&mut self, text: &str) {
        self.set_content(&aylis_core::clipboard::ClipboardContent::text(text));
    }

    /// O texto, com o HTML junto (`newHtmlText`) quando houver, e a imagem por `content://` (o
    /// provedor `Files` da `AylisActivity`). Os formatos do app ficam na cópia do processo.
    fn set_content(&mut self, content: &aylis_core::clipboard::ClipboardContent) {
        if content.image.as_ref().is_some_and(|image| set_clip_image(image, content)) {
            return;
        }
        let text = content.text.as_deref().unwrap_or("");
        with_env(|env, activity| {
            let cm = clipboard_manager(env, activity)?;
            let label = env.new_string("aylis")?;
            let value = env.new_string(text)?;
            let clip = match &content.html {
                Some(html) => {
                    let html = env.new_string(html)?;
                    env.call_static_method(
                        "android/content/ClipData",
                        "newHtmlText",
                        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;Ljava/lang/String;)Landroid/content/ClipData;",
                        &[(&label).into(), (&value).into(), (&html).into()],
                    )?
                }
                None => env.call_static_method(
                    "android/content/ClipData",
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[(&label).into(), (&value).into()],
                )?,
            }
            .l()?;
            env.call_method(&cm, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[(&clip).into()])?;
            Ok(())
        });
    }

    fn get_image(&mut self) -> Option<aylis_core::Image> {
        if !self.has(aylis_core::clipboard::IMAGE) {
            return None;
        }
        let bytes = with_env(|env, a| {
            let bytes = env.call_method(a, "clipReadImage", "()[B", &[])?.l()?;
            if bytes.is_null() { Ok(None) } else { env.convert_byte_array(jni::objects::JByteArray::from(bytes)).map(Some) }
        })
        .flatten()?;
        Some(aylis_core::Image::encoded(bytes))
    }

    /// A imagem, só pela descrição: conferir se há o que colar não baixa a foto.
    fn has(&mut self, format: &str) -> bool {
        match format {
            aylis_core::clipboard::HTML => self.get_html().is_some(),
            aylis_core::clipboard::IMAGE => with_env(|env, a| env.call_method(a, "clipHasImage", "()Z", &[])?.z()).unwrap_or(false),
            _ => false,
        }
    }

    /// A hora da última cópia, de qualquer app (sem o foco, o Android não diz: `None`).
    fn sequence(&mut self) -> Option<u64> {
        with_env(|env, a| env.call_method(a, "clipStamp", "()J", &[])?.j()).filter(|&t| t > 0).map(|t| t as u64)
    }

    fn get_html(&mut self) -> Option<String> {
        with_env(|env, activity| {
            let cm = clipboard_manager(env, activity)?;
            let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
            if clip.is_null() || env.call_method(&clip, "getItemCount", "()I", &[])?.i()? == 0 {
                return Ok(None);
            }
            let item = env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
            let html = env.call_method(&item, "getHtmlText", "()Ljava/lang/String;", &[])?.l()?;
            if html.is_null() {
                return Ok(None);
            }
            Ok(Some(env.get_string(&JString::from(html))?.into()))
        })
        .flatten()
    }
}
