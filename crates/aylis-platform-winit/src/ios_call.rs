//! iOS: a chamada do app integrada ao sistema, pelo CallKit (o `SystemCall`), e o push de chamada
//! do PushKit, que mostra a do `SystemCall` ou acorda o app pelo `WakeAppAction` por cima da tela
//! bloqueada, com o app fechado.
//!
//! O CallKit avisa cada pedido (atender, encerrar, espera, dígito) por uma `CXAction`, também os
//! que o próprio app fez pelo `CXCallController`: os do app não voltam como evento
//! ([`Call::asked`]). O push de chamada obriga o app a mostrar uma chamada na hora (sem isso, o
//! iOS encerra o app e deixa de entregar): as regras dos `PushTrigger` ficam gravadas nas
//! preferências, e a mensagem que não casa com nenhuma mostra uma chamada que acaba logo.
//!
//! Tudo na thread principal (a da tela): a fila dos dois delegados é a dela.

use std::cell::RefCell;

use aylis_core::platform::{
    ActionEvent, CallAudioRoute, CallEndReason, PushEvent, SystemCallAccount, SystemCallEvent, SystemCallEventKind, SystemCallInfo, SystemCallService, push_event,
};
use block2::{Block, RcBlock};
use objc2::declare::ClassBuilder;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{class, msg_send, msg_send_id, sel};
use objc2_foundation::NSString;

use crate::call_rules::{RuledCall, WakeButtons, call_for, wants_calls};

type Object = *mut AnyObject;
const NIL: Object = std::ptr::null_mut();

#[link(name = "CallKit", kind = "framework")]
unsafe extern "C" {}
#[link(name = "PushKit", kind = "framework")]
unsafe extern "C" {
    static PKPushTypeVoIP: Object;
}
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVAudioSessionCategoryPlayAndRecord: Object;
    static AVAudioSessionModeVoiceChat: Object;
    static AVAudioSessionModeVideoChat: Object;
    static AVAudioSessionRouteChangeNotification: Object;
    static AVAudioSessionPortBuiltInSpeaker: Object;
    static AVAudioSessionPortBuiltInReceiver: Object;
    static AVAudioSessionPortBuiltInMic: Object;
    static AVAudioSessionPortBluetoothHFP: Object;
    static AVAudioSessionPortBluetoothA2DP: Object;
    static AVAudioSessionPortBluetoothLE: Object;
    static AVAudioSessionPortCarAudio: Object;
    static AVAudioSessionPortHeadphones: Object;
    static AVAudioSessionPortHeadsetMic: Object;
}
unsafe extern "C" {
    static _dispatch_main_q: std::ffi::c_void;
}

/// As preferências do app: as regras do push e a conta, para valerem com o app fechado.
const KEY_RULES: &str = "aylis.call.rules";
const KEY_LABEL: &str = "aylis.call.label";
const KEY_VIDEO: &str = "aylis.call.video";
const KEY_TIMEOUT: &str = "aylis.call.timeout";

/// `AVAudioSessionPortOverrideSpeaker` (`'spkr'`).
const OVERRIDE_SPEAKER: usize = 0x7370_6b72;
/// `AVAudioSessionCategoryOptionAllowBluetooth`.
const ALLOW_BLUETOOTH: usize = 0x4;

/// O que o app pediu ao sistema e ainda não voltou: o aviso dele não é do usuário.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    answer: bool,
    end: bool,
    hold: bool,
}

struct Call {
    id: String,
    /// O `NSUUID` da chamada, em texto maiúsculo (como o sistema devolve).
    uuid: String,
    owner: String,
    /// A chamada de um `WakeAppAction`, com os dados da mensagem.
    wake: Option<(WakeButtons, String)>,
    outgoing: bool,
    video: bool,
    active: bool,
    held: bool,
    asked: Asked,
}

#[derive(Default)]
struct State {
    calls: Vec<Call>,
    events: Vec<SystemCallEvent>,
    provider: Option<Retained<AnyObject>>,
    controller: Option<Retained<AnyObject>>,
    delegate: Option<Retained<AnyObject>>,
    registry: Option<Retained<AnyObject>>,
    route: Option<(CallAudioRoute, Vec<CallAudioRoute>)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// O estado, por um instante: nunca durante uma chamada ao sistema, que pode voltar pelos
/// delegados.
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

fn string(value: Object) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: os chamadores passam um `NSString` vivo; o texto é copiado antes de voltar.
    unsafe {
        let utf8: *const std::ffi::c_char = msg_send![value, UTF8String];
        if utf8.is_null() { String::new() } else { std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned() }
    }
}

fn error_text(error: Object) -> String {
    // SAFETY: um `NSError` vivo durante o aviso.
    if error.is_null() { String::new() } else { string(unsafe { msg_send![error, localizedDescription] }) }
}

fn saved(key: &str) -> String {
    // SAFETY: as preferências do app; `stringForKey:` devolve um `NSString` ou nulo.
    unsafe {
        let defaults: Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
        string(msg_send![defaults, stringForKey: &*ns(key)])
    }
}

fn save(key: &str, value: &str) {
    // SAFETY: as preferências do app, com um `NSString` que elas copiam.
    unsafe {
        let defaults: Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let _: () = msg_send![defaults, setObject: &*ns(value), forKey: &*ns(key)];
    }
}

/// O `NSUUID` do texto (nulo se não for um).
fn uuid_object(uuid: &str) -> Option<Retained<AnyObject>> {
    // SAFETY: `initWithUUIDString:` devolve nulo quando o texto não é um UUID.
    unsafe { msg_send_id![msg_send_id![class!(NSUUID), alloc], initWithUUIDString: &*ns(uuid)] }
}

/// O UUID de uma chamada: o id do app, quando já é um, ou um novo.
fn uuid_for(id: &str) -> String {
    // SAFETY: os objetos são do `autorelease` do laço ou nossos, e o texto é copiado.
    unsafe {
        match uuid_object(id) {
            Some(uuid) => string(msg_send![&*uuid, UUIDString]),
            None => {
                let new: Object = msg_send![class!(NSUUID), UUID];
                string(msg_send![new, UUIDString])
            }
        }
    }
}

/// Guarda um evento da chamada para o componente dela: a do `SystemCall` fica na fila do
/// `poll`; a do `WakeAppAction` vai pelo push, como as ações.
fn emit(uuid: &str, kind: SystemCallEventKind) {
    let wake = with(|s| {
        let call = s.calls.iter().find(|c| c.uuid == uuid)?;
        match &call.wake {
            Some((buttons, data)) => Some((call.owner.clone(), buttons.clone(), data.clone())),
            None => {
                s.events.push(SystemCallEvent { owner: call.owner.clone(), call_id: call.id.clone(), kind: kind.clone() });
                None
            }
        }
    });
    let Some((component, buttons, data)) = wake else { return };
    let action = |kind: &str, detail: &str| {
        push_event(PushEvent::Action(ActionEvent { kind: kind.into(), component: component.clone(), detail: detail.into(), data: data.clone(), text: String::new() }));
    };
    match kind {
        SystemCallEventKind::Answer => {
            action("open", "");
            if let Some(id) = &buttons.answer {
                action("button", id);
            }
        }
        SystemCallEventKind::Reject => action("button", buttons.reject.as_deref().unwrap_or("reject")),
        SystemCallEventKind::End(CallEndReason::Missed) => action("timeout", ""),
        _ => {}
    }
}

/// Há chamada, ou evento dela por entregar: o app aberto pelo push roda sem janela (a tela
/// bloqueada não o põe na frente) até a chamada acabar.
pub(crate) fn busy() -> bool {
    with(|s| !s.calls.is_empty() || !s.events.is_empty())
}

fn forget(uuid: &str) {
    with(|s| s.calls.retain(|c| c.uuid != uuid));
}

// ---------------------------------------------------------------------------
// O delegado: o CallKit, o PushKit, a rota do som e o prazo do toque

/// O UUID da chamada de uma `CXCallAction`.
fn call_of(action: Object) -> String {
    // SAFETY: a ação vem do sistema, viva durante o aviso.
    unsafe {
        let uuid: Object = msg_send![action, callUUID];
        if uuid.is_null() { String::new() } else { string(msg_send![uuid, UUIDString]) }
    }
}

fn fulfill(action: Object) {
    // SAFETY: a ação vem do sistema, viva durante o aviso; cada uma é respondida uma vez.
    let _: () = unsafe { msg_send![action, fulfill] };
}

extern "C" fn did_reset(_: &AnyObject, _: Sel, _provider: Object) {
    let all: Vec<String> = with(|s| s.calls.iter().map(|c| c.uuid.clone()).collect());
    for uuid in all {
        emit(&uuid, SystemCallEventKind::End(CallEndReason::Error));
        forget(&uuid);
    }
}

extern "C" fn perform_start(_: &AnyObject, _: Sel, provider: Object, action: Object) {
    let uuid = call_of(action);
    let video = with(|s| s.calls.iter().find(|c| c.uuid == uuid).is_some_and(|c| c.video));
    configure_audio(video);
    fulfill(action);
    // SAFETY: o provedor e o UUID vêm do sistema, vivos durante o aviso; sem data, vale agora.
    unsafe {
        let id: Object = msg_send![action, callUUID];
        let _: () = msg_send![provider, reportOutgoingCallWithUUID: id, startedConnectingAtDate: NIL];
    }
}

extern "C" fn perform_answer(_: &AnyObject, _: Sel, _provider: Object, action: Object) {
    let uuid = call_of(action);
    let known = with(|s| {
        s.calls.iter_mut().find(|c| c.uuid == uuid).map(|c| {
            c.active = true;
            (c.video, std::mem::take(&mut c.asked.answer))
        })
    });
    // O som entra na categoria de chamada antes de o sistema ligar a sessão.
    configure_audio(known.is_some_and(|(video, _)| video));
    if known.is_some_and(|(_, asked)| !asked) {
        emit(&uuid, SystemCallEventKind::Answer);
    }
    fulfill(action);
}

extern "C" fn perform_end(_: &AnyObject, _: Sel, _provider: Object, action: Object) {
    let uuid = call_of(action);
    if let Some((asked, ringing)) = with(|s| s.calls.iter().find(|c| c.uuid == uuid).map(|c| (c.asked.end, !c.active && !c.outgoing)))
        && !asked
    {
        emit(&uuid, if ringing { SystemCallEventKind::Reject } else { SystemCallEventKind::End(CallEndReason::Local) });
    }
    forget(&uuid);
    fulfill(action);
}

extern "C" fn perform_hold(_: &AnyObject, _: Sel, _provider: Object, action: Object) {
    let uuid = call_of(action);
    // SAFETY: a ação vem do sistema, viva durante o aviso.
    let held: bool = unsafe { msg_send![action, isOnHold] };
    let asked = with(|s| {
        s.calls.iter_mut().find(|c| c.uuid == uuid).map(|c| {
            c.held = held;
            std::mem::take(&mut c.asked.hold)
        })
    });
    if asked == Some(false) {
        emit(&uuid, SystemCallEventKind::Hold(held));
    }
    fulfill(action);
}

extern "C" fn perform_dtmf(_: &AnyObject, _: Sel, _provider: Object, action: Object) {
    let uuid = call_of(action);
    // SAFETY: a ação vem do sistema, viva durante o aviso.
    let digits = string(unsafe { msg_send![action, digits] });
    for digit in digits.chars() {
        emit(&uuid, SystemCallEventKind::Dtmf(digit));
    }
    fulfill(action);
}

extern "C" fn audio_changed(_: &AnyObject, _: Sel, _provider: Object, _session: Object) {
    report_route();
}

/// O aviso da rota chega numa thread do sistema: a conta é feita na principal.
extern "C" fn route_changed(this: &AnyObject, _: Sel, _notification: Object) {
    // SAFETY: o delegado fica vivo para sempre, e o método existe nele.
    unsafe {
        let _: () = msg_send![this, performSelectorOnMainThread: sel!(aylisReportRoute:), withObject: NIL, waitUntilDone: false];
    }
}

extern "C" fn report_route_method(_: &AnyObject, _: Sel, _unused: Object) {
    report_route();
}

/// Passou o prazo do toque sem resposta: a chamada vira perdida.
extern "C" fn ring_timeout(_: &AnyObject, _: Sel, uuid: Object) {
    let uuid = string(uuid);
    if with(|s| s.calls.iter().any(|c| c.uuid == uuid && !c.active && !c.outgoing)) {
        report_ended(&uuid, CallEndReason::Missed);
        emit(&uuid, SystemCallEventKind::End(CallEndReason::Missed));
        forget(&uuid);
    }
}

/// O endereço deste aparelho para o push de chamada (é outro, além do token comum).
extern "C" fn did_update_credentials(_: &AnyObject, _: Sel, _registry: Object, credentials: Object, _kind: Object) {
    // SAFETY: as credenciais vêm do sistema; os bytes do `NSData` são lidos antes de voltar.
    let token = unsafe {
        let data: Object = msg_send![credentials, token];
        let len: usize = if data.is_null() { 0 } else { msg_send![data, length] };
        let bytes: *const u8 = if len == 0 { std::ptr::null() } else { msg_send![data, bytes] };
        if bytes.is_null() { String::new() } else { std::slice::from_raw_parts(bytes, len).iter().map(|b| format!("{b:02x}")).collect::<String>() }
    };
    push_event(PushEvent::CallToken(token));
}

extern "C" fn did_invalidate(_: &AnyObject, _: Sel, _registry: Object, _kind: Object) {
    push_event(PushEvent::CallToken(String::new()));
}

/// O push de chamada: o sistema exige a chamada na tela antes de o aviso acabar.
extern "C" fn did_receive_push(_: &AnyObject, _: Sel, _registry: Object, payload: Object, _kind: Object, done: *const Block<dyn Fn()>) {
    // SAFETY: o conteúdo vem do sistema, vivo durante o aviso.
    let data = unsafe {
        let info: Object = msg_send![payload, dictionaryPayload];
        crate::apple_push::data_json(info)
    };
    match call_for(&saved(KEY_RULES), &data) {
        Some(ruled) => {
            push_event(PushEvent::Action(ActionEvent { kind: "trigger".into(), component: ruled.trigger.clone(), detail: String::new(), data: data.clone(), text: String::new() }));
            let RuledCall { component, wake, call, timeout, .. } = ruled;
            let _ = incoming(&component, &call, wake.map(|b| (b, data)), timeout);
        }
        // Nenhuma regra a quer, mas o sistema exige uma: aparece e acaba na hora.
        None => {
            let uuid = uuid_for("");
            let call = SystemCallInfo { call_id: uuid.clone(), caller_name: account().label, ..Default::default() };
            let _ = incoming("", &call, None, Some(0.0));
            report_ended(&uuid, CallEndReason::Error);
            forget(&uuid);
        }
    }
    if !done.is_null() {
        // SAFETY: o bloco do sistema, vivo durante o aviso e chamado uma vez.
        unsafe { (*done).call(()) };
    }
}

/// O delegado de tudo, um só, vivo para sempre (os donos não o retêm).
fn delegate() -> Option<Retained<AnyObject>> {
    if let Some(d) = with(|s| s.delegate.clone()) {
        return Some(d);
    }
    let class = AnyClass::get("AylisCallDelegate").or_else(|| {
        let mut b = ClassBuilder::new("AylisCallDelegate", class!(NSObject))?;
        // SAFETY: cada função tem a assinatura do método que o protocolo pede (`CXProviderDelegate`,
        // `PKPushRegistryDelegate`), e as três nossas, a que quem chama usa.
        unsafe {
            b.add_method(sel!(providerDidReset:), did_reset as extern "C" fn(_, _, _));
            b.add_method(sel!(provider:performStartCallAction:), perform_start as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:performAnswerCallAction:), perform_answer as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:performEndCallAction:), perform_end as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:performSetHeldCallAction:), perform_hold as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:performPlayDTMFCallAction:), perform_dtmf as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:didActivateAudioSession:), audio_changed as extern "C" fn(_, _, _, _));
            b.add_method(sel!(provider:didDeactivateAudioSession:), audio_changed as extern "C" fn(_, _, _, _));
            b.add_method(sel!(aylisRouteChanged:), route_changed as extern "C" fn(_, _, _));
            b.add_method(sel!(aylisReportRoute:), report_route_method as extern "C" fn(_, _, _));
            b.add_method(sel!(aylisRingTimeout:), ring_timeout as extern "C" fn(_, _, _));
            b.add_method(sel!(pushRegistry:didUpdatePushCredentials:forType:), did_update_credentials as extern "C" fn(_, _, _, _, _));
            b.add_method(sel!(pushRegistry:didInvalidatePushTokenForType:), did_invalidate as extern "C" fn(_, _, _, _));
            b.add_method(sel!(pushRegistry:didReceiveIncomingPushWithPayload:forType:withCompletionHandler:), did_receive_push as extern "C" fn(_, _, _, _, _, _));
        }
        Some(b.register())
    })?;
    // SAFETY: a classe é a nossa; o observador fica registrado enquanto o app viver, como o objeto.
    let object: Option<Retained<AnyObject>> = unsafe { msg_send_id![class, new] };
    let object = object?;
    unsafe {
        let center: Object = msg_send![class!(NSNotificationCenter), defaultCenter];
        let _: () = msg_send![center, addObserver: &*object, selector: sel!(aylisRouteChanged:), name: AVAudioSessionRouteChangeNotification, object: NIL];
    }
    with(|s| s.delegate = Some(object.clone()));
    Some(object)
}

// ---------------------------------------------------------------------------
// O provedor de chamadas

/// A conta gravada (a do último `configure`): vale também antes de o app ter form.
fn account() -> SystemCallAccount {
    SystemCallAccount {
        label: saved(KEY_LABEL),
        supports_video: saved(KEY_VIDEO) != "0",
        ring_timeout: saved(KEY_TIMEOUT).parse().unwrap_or(45),
    }
}

/// O `CXProviderConfiguration` da conta gravada.
fn configuration() -> Option<Retained<AnyObject>> {
    let account = account();
    // SAFETY: os objetos são nossos ou do `autorelease` do laço. O `initWithLocalizedName:` é o que
    // deixa escolher o nome; os tipos de endereço são 1 (outro) e 2 (telefone).
    unsafe {
        let config: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(CXProviderConfiguration), alloc], initWithLocalizedName: &*ns(&account.label)];
        let config = config?;
        let _: () = msg_send![&*config, setSupportsVideo: account.supports_video];
        let _: () = msg_send![&*config, setMaximumCallsPerCallGroup: 1usize];
        let kinds: Object = msg_send![class!(NSMutableSet), set];
        for kind in [1isize, 2] {
            let kind: Object = msg_send![class!(NSNumber), numberWithInteger: kind];
            let _: () = msg_send![kinds, addObject: kind];
        }
        let _: () = msg_send![&*config, setSupportedHandleTypes: kinds];
        Some(config)
    }
}

fn provider() -> Option<Retained<AnyObject>> {
    if let Some(p) = with(|s| s.provider.clone()) {
        return Some(p);
    }
    let (delegate, config) = (delegate()?, configuration()?);
    // SAFETY: o provedor é um só no app; sem fila, os avisos vêm na principal.
    let provider: Option<Retained<AnyObject>> = unsafe { msg_send_id![msg_send_id![class!(CXProvider), alloc], initWithConfiguration: &*config] };
    let provider = provider?;
    unsafe {
        let _: () = msg_send![&*provider, setDelegate: &*delegate, queue: NIL];
    }
    with(|s| s.provider = Some(provider.clone()));
    Some(provider)
}

fn no_call() -> String {
    aylis_core::messages::t("não há essa chamada no sistema")
}

fn refused() -> String {
    aylis_core::messages::t("o sistema recusou a chamada (há outra em curso?)")
}

/// O endereço como `CXHandle`: um número de telefone ou outro.
fn handle(address: &str) -> Option<Retained<AnyObject>> {
    let phone = address.chars().any(|c| c.is_ascii_digit()) && address.chars().all(|c| c.is_ascii_digit() || "+-() ".contains(c));
    // SAFETY: o texto é copiado pelo objeto, que é nosso.
    unsafe { msg_send_id![msg_send_id![class!(CXHandle), alloc], initWithType: if phone { 2isize } else { 1isize }, value: &*ns(address)] }
}

/// Mostra uma chamada recebida. O erro do sistema chega depois, como evento.
fn incoming(owner: &str, info: &SystemCallInfo, wake: Option<(WakeButtons, String)>, timeout: Option<f64>) -> Result<(), String> {
    let (provider, delegate) = (provider().ok_or_else(refused)?, delegate().ok_or_else(refused)?);
    let id = info.call_id.trim();
    // A mesma chamada de novo (o push repetido): o mesmo UUID, que o sistema reconhece.
    let known = with(|s| s.calls.iter().find(|c| !id.is_empty() && c.id == id).map(|c| c.uuid.clone()));
    let repeated = known.is_some();
    let uuid = known.unwrap_or_else(|| uuid_for(id));
    if !repeated {
        let call = Call {
            id: if id.is_empty() { uuid.clone() } else { id.to_string() },
            uuid: uuid.clone(),
            owner: owner.to_string(),
            wake,
            outgoing: false,
            video: info.video,
            active: false,
            held: false,
            asked: Asked::default(),
        };
        with(|s| s.calls.push(call));
    }
    let object = uuid_object(&uuid).ok_or_else(refused)?;
    // SAFETY: na thread principal; os objetos são nossos, e o sistema copia o bloco e a atualização.
    unsafe {
        let update: Option<Retained<AnyObject>> = msg_send_id![class!(CXCallUpdate), new];
        let update = update.ok_or_else(refused)?;
        let name = if info.caller_name.trim().is_empty() { info.address.trim() } else { info.caller_name.trim() };
        if let Some(handle) = handle(if info.address.trim().is_empty() { name } else { info.address.trim() }) {
            let _: () = msg_send![&*update, setRemoteHandle: &*handle];
        }
        if !name.is_empty() {
            let _: () = msg_send![&*update, setLocalizedCallerName: &*ns(name)];
        }
        let _: () = msg_send![&*update, setHasVideo: info.video];
        let _: () = msg_send![&*update, setSupportsHolding: true];
        let _: () = msg_send![&*update, setSupportsDTMF: true];
        let _: () = msg_send![&*update, setSupportsGrouping: false];
        let _: () = msg_send![&*update, setSupportsUngrouping: false];
        let failed = uuid.clone();
        // O sistema pode avisar em outra thread: o tratamento volta à principal.
        let done = RcBlock::new(move |error: Object| {
            if !error.is_null() && !repeated {
                let (uuid, message) = (failed.clone(), error_text(error));
                on_main(move || {
                    emit(&uuid, SystemCallEventKind::Error(message));
                    forget(&uuid);
                });
            }
        });
        let _: () = msg_send![&*provider, reportNewIncomingCallWithUUID: &*object, update: &*update, completion: &*done];
        let seconds = timeout.unwrap_or_else(|| f64::from(account().ring_timeout));
        if seconds > 0.0 && !repeated {
            let _: () = msg_send![&*delegate, performSelector: sel!(aylisRingTimeout:), withObject: &*ns(&uuid), afterDelay: seconds];
        }
    }
    Ok(())
}

/// Roda na thread principal, no próximo giro do laço.
fn on_main(f: impl FnOnce() + Send + 'static) {
    let f = std::sync::Mutex::new(Some(f));
    let block = RcBlock::new(move || {
        if let Some(f) = f.lock().unwrap_or_else(|e| e.into_inner()).take() {
            f();
        }
    });
    // SAFETY: a fila principal do sistema, que copia o bloco e o roda uma vez.
    unsafe {
        let queue: Object = msg_send![class!(NSOperationQueue), mainQueue];
        let _: () = msg_send![queue, addOperationWithBlock: &*block];
    }
}

/// Diz ao sistema que a chamada acabou sem o usuário encerrar.
fn report_ended(uuid: &str, reason: CallEndReason) {
    // O `CXCallEndedReason`.
    let reason: isize = match reason {
        CallEndReason::Error => 1,
        CallEndReason::Remote | CallEndReason::Local | CallEndReason::Busy => 2,
        CallEndReason::Missed => 3,
        CallEndReason::AnsweredElsewhere => 4,
        CallEndReason::Rejected => 5,
    };
    let (Some(provider), Some(object)) = (provider(), uuid_object(uuid)) else { return };
    // SAFETY: objetos nossos, na thread principal; sem data, vale agora.
    let _: () = unsafe { msg_send![&*provider, reportCallWithUUID: &*object, endedAtDate: NIL, reason: reason] };
}

/// Pede uma ação ao sistema em nome do app. A recusa chega depois, como evento de erro.
fn request(uuid: &str, action: Retained<AnyObject>) -> Result<(), String> {
    // SAFETY: o controlador é nosso, um só; a transação segura a ação, e o sistema copia o bloco.
    unsafe {
        let controller = match with(|s| s.controller.clone()) {
            Some(c) => c,
            None => {
                let new: Option<Retained<AnyObject>> = msg_send_id![class!(CXCallController), new];
                let new = new.ok_or_else(refused)?;
                with(|s| s.controller = Some(new.clone()));
                new
            }
        };
        let transaction: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(CXTransaction), alloc], initWithAction: &*action];
        let transaction = transaction.ok_or_else(refused)?;
        let uuid = uuid.to_string();
        let done = RcBlock::new(move |error: Object| {
            if error.is_null() {
                return;
            }
            let (uuid, message) = (uuid.clone(), error_text(error));
            on_main(move || {
                // O pedido não valeu: o próximo aviso volta a ser do usuário. Só a chamada feita
                // que o sistema não deixou começar acaba aqui.
                let gone = with(|s| {
                    s.calls.iter_mut().find(|c| c.uuid == uuid).map(|c| {
                        let ending = c.asked.end;
                        c.asked = Asked::default();
                        ending || (c.outgoing && !c.active)
                    })
                });
                emit(&uuid, SystemCallEventKind::Error(message));
                if gone == Some(true) {
                    forget(&uuid);
                }
            });
        });
        let _: () = msg_send![&*controller, requestTransaction: &*transaction, completion: &*done];
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// O som

/// A sessão de som na categoria de chamada; o CallKit a liga e desliga.
fn configure_audio(video: bool) {
    // SAFETY: a sessão é uma só, do sistema; o erro é ignorado (ponteiro nulo aceito).
    unsafe {
        let session: Object = msg_send![class!(AVAudioSession), sharedInstance];
        let mode = if video { AVAudioSessionModeVideoChat } else { AVAudioSessionModeVoiceChat };
        let _: bool = msg_send![session, setCategory: AVAudioSessionCategoryPlayAndRecord, mode: mode, options: ALLOW_BLUETOOTH, error: std::ptr::null_mut::<Object>()];
    }
}

/// O tipo de uma porta de som (`AVAudioSessionPortDescription`).
fn port_route(port: Object) -> Option<CallAudioRoute> {
    // SAFETY: a porta vem do sistema, viva durante a chamada; as constantes são `NSString`.
    unsafe {
        let kind: Object = msg_send![port, portType];
        if kind.is_null() {
            return None;
        }
        let is = |names: &[Object]| names.iter().any(|&n| msg_send![kind, isEqualToString: n]);
        if is(&[AVAudioSessionPortBuiltInSpeaker]) {
            Some(CallAudioRoute::Speaker)
        } else if is(&[AVAudioSessionPortBuiltInReceiver, AVAudioSessionPortBuiltInMic]) {
            Some(CallAudioRoute::Earpiece)
        } else if is(&[AVAudioSessionPortBluetoothHFP, AVAudioSessionPortBluetoothA2DP, AVAudioSessionPortBluetoothLE, AVAudioSessionPortCarAudio]) {
            Some(CallAudioRoute::Bluetooth)
        } else if is(&[AVAudioSessionPortHeadphones, AVAudioSessionPortHeadsetMic]) {
            Some(CallAudioRoute::WiredHeadset)
        } else {
            None
        }
    }
}

/// Os itens de um `NSArray`.
fn items(array: Object) -> Vec<Object> {
    // SAFETY: a lista vem do sistema (ou é nula); os itens valem enquanto o laço não girar.
    unsafe {
        let count: usize = if array.is_null() { 0 } else { msg_send![array, count] };
        (0..count).map(|i| msg_send![array, objectAtIndex: i]).collect()
    }
}

/// Avisa cada chamada da saída de som atual e das que há, quando mudam.
fn report_route() {
    // SAFETY: a sessão de som do sistema, na thread principal.
    let (outputs, inputs) = unsafe {
        let session: Object = msg_send![class!(AVAudioSession), sharedInstance];
        let route: Object = msg_send![session, currentRoute];
        let outputs: Object = if route.is_null() { NIL } else { msg_send![route, outputs] };
        let inputs: Object = msg_send![session, availableInputs];
        (items(outputs), items(inputs))
    };
    let Some(current) = outputs.into_iter().find_map(port_route) else { return };
    let mut available = vec![CallAudioRoute::Speaker];
    for route in inputs.into_iter().filter_map(port_route).chain([current]) {
        if !available.contains(&route) {
            available.push(route);
        }
    }
    let calls: Vec<String> = with(|s| {
        let now = Some((current, available.clone()));
        if s.calls.is_empty() || s.route == now {
            return Vec::new();
        }
        s.route = now;
        s.calls.iter().map(|c| c.uuid.clone()).collect()
    });
    for uuid in calls {
        emit(&uuid, SystemCallEventKind::AudioRoute { current, available: available.clone() });
    }
}

// ---------------------------------------------------------------------------
// O push de chamada

/// O `Info.plist` tem o modo `voip` (a publicação o põe quando um form usa a chamada): sem ele, o
/// PushKit não entrega nada.
fn voip_allowed() -> bool {
    // SAFETY: o pacote do app; a lista e o texto são conferidos pelo próprio sistema.
    unsafe {
        let bundle: Object = msg_send![class!(NSBundle), mainBundle];
        let modes: Object = msg_send![bundle, objectForInfoDictionaryKey: &*ns("UIBackgroundModes")];
        !modes.is_null() && msg_send![modes, containsObject: &*ns("voip")]
    }
}

/// Registra o push de chamada, uma vez, se alguma regra gravada o usa. Chamado na partida: o push
/// que abriu o app é entregue assim que o registro existe.
pub(crate) fn start_push() {
    if with(|s| s.registry.is_some()) || !wants_calls(&saved(KEY_RULES)) || !voip_allowed() {
        return;
    }
    let Some(delegate) = delegate() else { return };
    // SAFETY: na thread principal, com a fila principal do sistema; o registro fica guardado.
    unsafe {
        let queue = &raw const _dispatch_main_q as Object;
        let registry: Option<Retained<AnyObject>> = msg_send_id![msg_send_id![class!(PKPushRegistry), alloc], initWithQueue: queue];
        let Some(registry) = registry else { return };
        with(|s| s.registry = Some(registry.clone()));
        let _: () = msg_send![&*registry, setDelegate: &*delegate];
        let kinds: Object = msg_send![class!(NSSet), setWithObject: PKPushTypeVoIP];
        let _: () = msg_send![&*registry, setDesiredPushTypes: kinds];
    }
}

/// Grava as regras dos `PushTrigger`, para valerem com o app fechado.
pub(crate) fn set_rules(rules: &str) {
    save(KEY_RULES, rules);
    start_push();
}

/// O `WakeAppAction` parou: a chamada dele sai do sistema.
pub(crate) fn stop_wake(component: &str) {
    let calls: Vec<String> = with(|s| s.calls.iter().filter(|c| c.wake.is_some() && c.owner == component).map(|c| c.uuid.clone()).collect());
    for uuid in calls {
        report_ended(&uuid, CallEndReason::Remote);
        forget(&uuid);
    }
}

// ---------------------------------------------------------------------------
// O serviço

pub(crate) struct IosSystemCall;

impl IosSystemCall {
    /// Uma ação simples (atender, encerrar) da chamada `call_id`.
    fn act(call_id: &str, class: &AnyClass, mark: fn(&mut Asked)) -> Result<(), String> {
        let uuid = mark_asked(call_id, mark)?;
        let object = uuid_object(&uuid).ok_or_else(no_call)?;
        // SAFETY: as ações do CallKit começam pelo UUID da chamada.
        let action: Option<Retained<AnyObject>> = unsafe { msg_send_id![msg_send_id![class, alloc], initWithCallUUID: &*object] };
        request(&uuid, action.ok_or_else(refused)?)
    }
}

/// Marca o que o app pede na chamada e devolve o UUID dela.
fn mark_asked(call_id: &str, mark: fn(&mut Asked)) -> Result<String, String> {
    with(|s| {
        s.calls.iter_mut().find(|c| c.id == call_id).map(|c| {
            mark(&mut c.asked);
            c.uuid.clone()
        })
    })
    .ok_or_else(no_call)
}

impl SystemCallService for IosSystemCall {
    /// Sem o identificador do pacote (um executável solto), o CallKit não existe.
    fn supported(&self) -> bool {
        // SAFETY: o pacote do app, um só, do sistema.
        unsafe {
            let bundle: Object = msg_send![class!(NSBundle), mainBundle];
            let id: Object = msg_send![bundle, bundleIdentifier];
            !id.is_null()
        }
    }

    fn configure(&mut self, account: &SystemCallAccount) -> Result<(), String> {
        save(KEY_LABEL, &account.label);
        save(KEY_VIDEO, if account.supports_video { "1" } else { "0" });
        save(KEY_TIMEOUT, &account.ring_timeout.to_string());
        let (provider, config) = (provider().ok_or_else(refused)?, configuration().ok_or_else(refused)?);
        // SAFETY: na thread principal; o provedor copia a configuração.
        let _: () = unsafe { msg_send![&*provider, setConfiguration: &*config] };
        Ok(())
    }

    fn report_incoming(&mut self, owner: &str, call: &SystemCallInfo) -> Result<(), String> {
        incoming(owner, call, None, None)
    }

    fn start_outgoing(&mut self, owner: &str, info: &SystemCallInfo) -> Result<(), String> {
        provider().ok_or_else(refused)?;
        let uuid = uuid_for(&info.call_id);
        let object = uuid_object(&uuid).ok_or_else(refused)?;
        let to = handle(info.address.trim()).ok_or_else(refused)?;
        // SAFETY: a ação é nossa; o sistema copia o endereço.
        let action: Option<Retained<AnyObject>> = unsafe { msg_send_id![msg_send_id![class!(CXStartCallAction), alloc], initWithCallUUID: &*object, handle: &*to] };
        let action = action.ok_or_else(refused)?;
        let _: () = unsafe { msg_send![&*action, setVideo: info.video] };
        with(|s| {
            s.calls.retain(|c| c.id != info.call_id);
            s.calls.push(Call {
                id: info.call_id.clone(),
                uuid: uuid.clone(),
                owner: owner.to_string(),
                wake: None,
                outgoing: true,
                video: info.video,
                active: false,
                held: false,
                asked: Asked::default(),
            });
        });
        request(&uuid, action)
    }

    fn set_active(&mut self, call_id: &str) -> Result<(), String> {
        let (uuid, outgoing, active, held) = with(|s| s.calls.iter().find(|c| c.id == call_id).map(|c| (c.uuid.clone(), c.outgoing, c.active, c.held))).ok_or_else(no_call)?;
        if held {
            return self.set_held(call_id, false);
        }
        if active {
            return Ok(());
        }
        if !outgoing {
            // Atendida na tela do app.
            return Self::act(call_id, class!(CXAnswerCallAction), |a| a.answer = true);
        }
        let (provider, object) = (provider().ok_or_else(refused)?, uuid_object(&uuid).ok_or_else(no_call)?);
        with(|s| s.calls.iter_mut().filter(|c| c.uuid == uuid).for_each(|c| c.active = true));
        // SAFETY: objetos nossos, na thread principal; sem data, vale agora.
        let _: () = unsafe { msg_send![&*provider, reportOutgoingCallWithUUID: &*object, connectedAtDate: NIL] };
        Ok(())
    }

    fn set_held(&mut self, call_id: &str, held: bool) -> Result<(), String> {
        let uuid = mark_asked(call_id, |a| a.hold = true)?;
        let object = uuid_object(&uuid).ok_or_else(no_call)?;
        // SAFETY: a ação é nossa, com o UUID da chamada.
        let action: Option<Retained<AnyObject>> = unsafe { msg_send_id![msg_send_id![class!(CXSetHeldCallAction), alloc], initWithCallUUID: &*object, onHold: held] };
        request(&uuid, action.ok_or_else(refused)?)
    }

    fn end(&mut self, call_id: &str, reason: CallEndReason) -> Result<(), String> {
        if matches!(reason, CallEndReason::Local | CallEndReason::Rejected) {
            return Self::act(call_id, class!(CXEndCallAction), |a| a.end = true);
        }
        let uuid = with(|s| s.calls.iter().find(|c| c.id == call_id).map(|c| c.uuid.clone())).ok_or_else(no_call)?;
        report_ended(&uuid, reason);
        forget(&uuid);
        Ok(())
    }

    fn set_audio_route(&mut self, route: CallAudioRoute) -> Result<(), String> {
        // SAFETY: a sessão de som do sistema, na thread principal; as portas são conferidas.
        let done: bool = unsafe {
            let session: Object = msg_send![class!(AVAudioSession), sharedInstance];
            let error = std::ptr::null_mut::<Object>();
            if route == CallAudioRoute::Speaker {
                msg_send![session, overrideOutputAudioPort: OVERRIDE_SPEAKER, error: error]
            } else {
                // Fora do viva-voz, a saída segue a entrada escolhida.
                let inputs: Object = msg_send![session, availableInputs];
                let Some(port) = items(inputs).into_iter().find(|&p| port_route(p) == Some(route)) else {
                    return Err(aylis_core::messages::t("essa saída de som não está disponível agora"));
                };
                let _: bool = msg_send![session, overrideOutputAudioPort: 0usize, error: error];
                msg_send![session, setPreferredInput: port, error: error]
            }
        };
        if done { Ok(()) } else { Err(aylis_core::messages::t("o sistema não trocou a saída do som")) }
    }

    fn poll(&mut self) -> Vec<SystemCallEvent> {
        with(|s| std::mem::take(&mut s.events))
    }
}
