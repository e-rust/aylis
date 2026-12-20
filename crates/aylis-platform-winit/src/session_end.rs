//! O fim da sessão do Windows (desligar, reiniciar, sair da conta): o `on_session_ending` e o
//! `on_session_end` do `ApplicationEvents` ([`aylis_core::Ui::session_ending`],
//! [`aylis_core::Ui::session_end`]).
//!
//! O Windows manda o `WM_QUERYENDSESSION` a cada janela e espera a resposta dentro da mensagem;
//! depois, o `WM_ENDSESSION` (com `wParam` verdadeiro, a sessão acaba de fato: uns 5 s e o
//! processo é encerrado). As duas chegam ao `win32::subclass`, que não tem o `Ui`: o pedido fica
//! anotado aqui e o laço do winit é acordado na hora, de dentro da mensagem (o acorde postado é
//! tirado da fila e despachado: o winit chama o `user_event` do app, que tem o `Ui`, responde e
//! volta). Se o winit estiver no meio de outro evento do app (um laço modal dentro de um
//! handler), ele guarda o acorde para depois e a pergunta fica sem resposta: vale como aceita.
//!
//! Por isso existe o gancho sem `Ui` ([`crate::set_session_end_hook`]): chamado direto de dentro
//! do `WM_ENDSESSION`, antes de tentar o `on_session_end`, ocupado o laço ou não. É onde o app
//! fecha o que não pode se perder (o arquivo de uma gravação); o evento fica para o resto.
//!
//! A recusa vira o `FALSE` da mensagem e a frase do `ShutdownBlockReasonCreate` (a tela do
//! Windows que lista os apps que seguram o desligamento); o usuário ainda pode forçar. A mesma
//! resposta vale para todas as janelas do app na mesma pergunta (o handler roda uma vez).

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;

/// O que o `user_event` do app deve fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// O `WM_QUERYENDSESSION`: o `on_session_ending`, que pode recusar.
    Ending,
    /// O `WM_ENDSESSION` com a sessão acabando: o `on_session_end`.
    End,
}

/// Quanto tempo a resposta vale para as outras janelas do app (o Windows pergunta a uma de cada
/// vez, logo em seguida).
const SAME_QUERY: Duration = Duration::from_secs(3);

thread_local! {
    static REQUEST: Cell<Option<Request>> = const { Cell::new(None) };
    static ANSWER: RefCell<Option<Result<(), String>>> = const { RefCell::new(None) };
    /// A última resposta ao `WM_QUERYENDSESSION` e quando.
    static LAST: RefCell<Option<(Instant, Result<(), String>)>> = const { RefCell::new(None) };
    /// O `on_session_end` já rodou (uma vez só, mesmo com várias janelas).
    static ENDED: Cell<bool> = const { Cell::new(false) };
    /// As janelas com a frase de recusa na tela do Windows.
    static BLOCKED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

/// O `WM_QUERYENDSESSION` da janela `hwnd`: `true` deixa a sessão acabar.
pub(crate) fn query(hwnd: HWND) -> bool {
    let recent = LAST.with(|l| l.borrow().as_ref().filter(|(at, _)| at.elapsed() < SAME_QUERY).map(|(_, r)| r.clone()));
    let answer = recent.unwrap_or_else(|| {
        let answer = ask(Request::Ending).unwrap_or(Ok(()));
        LAST.with(|l| *l.borrow_mut() = Some((Instant::now(), answer.clone())));
        answer
    });
    match answer {
        Ok(()) => {
            unblock_all();
            true
        }
        Err(reason) => {
            block(hwnd, &reason);
            false
        }
    }
}

/// O `WM_ENDSESSION`: `ending` (o `wParam`) diz se a sessão acaba de fato; falso, alguém
/// cancelou (outro app recusou, o usuário voltou), e a frase de recusa sai.
pub(crate) fn end(ending: bool) {
    LAST.with(|l| *l.borrow_mut() = None);
    if !ending {
        unblock_all();
        return;
    }
    if !ENDED.replace(true) {
        run_hook();
        let _ = ask(Request::End);
    }
}

/// O gancho do app, registrado em qualquer thread.
static HOOK: std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>> = std::sync::Mutex::new(None);

/// Guarda o gancho (o último registrado vale).
pub(crate) fn set_hook(hook: Box<dyn FnOnce() + Send>) {
    if let Ok(mut slot) = HOOK.lock() {
        *slot = Some(hook);
    }
}

/// Roda o gancho, uma vez; um pânico dele não impede o `on_session_end`.
fn run_hook() {
    let hook = HOOK.lock().ok().and_then(|mut slot| slot.take());
    if let Some(hook) = hook {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(hook)).is_err() {
            aylis_core::stderr_line!("aylis: o gancho do fim da sessão entrou em pânico");
        }
    }
}

/// O pedido anotado para o `user_event` (tirado ao ler).
pub(crate) fn take_request() -> Option<Request> {
    REQUEST.take()
}

/// A resposta do app ao pedido.
pub(crate) fn answer(result: Result<(), String>) {
    ANSWER.with(|a| *a.borrow_mut() = Some(result));
}

/// Anota o pedido, faz o laço do winit atender agora e devolve a resposta (`None`: o winit
/// estava ocupado e guardou o acorde para depois).
fn ask(request: Request) -> Option<Result<(), String>> {
    REQUEST.set(Some(request));
    ANSWER.with(|a| a.borrow_mut().take());
    crate::win32::dispatch_wake_now();
    REQUEST.set(None);
    ANSWER.with(|a| a.borrow_mut().take())
}

/// A frase da recusa na tela do Windows (uma linha, sem controles).
fn block(hwnd: HWND, reason: &str) {
    use windows::Win32::System::Shutdown::ShutdownBlockReasonCreate;
    let reason: String = reason.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    // SAFETY: a janela é do app, na thread dela; o texto vive até o fim da chamada.
    if unsafe { ShutdownBlockReasonCreate(hwnd, &windows::core::HSTRING::from(reason.trim())) }.is_ok() {
        BLOCKED.with(|b| {
            let mut b = b.borrow_mut();
            if !b.contains(&(hwnd.0 as isize)) {
                b.push(hwnd.0 as isize);
            }
        });
    }
}

/// Tira as frases de recusa (a pergunta seguinte aceitou, ou o fim foi cancelado).
fn unblock_all() {
    use windows::Win32::System::Shutdown::ShutdownBlockReasonDestroy;
    for hwnd in BLOCKED.with(|b| std::mem::take(&mut *b.borrow_mut())) {
        // SAFETY: a janela é do app; se já foi destruída, a chamada só falha.
        let _ = unsafe { ShutdownBlockReasonDestroy(HWND(hwnd as *mut _)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Relatado por um app: com a tela num laço modal, o `on_session_end` não rodava e o arquivo
    /// de uma gravação ficava sem fechamento. O gancho roda direto no `WM_ENDSESSION` (aqui sem
    /// laço do winit, o caso "ocupado": o pedido fica sem resposta), uma vez só; o fim cancelado
    /// não o chama, e o pânico dele não derruba nada.
    #[test]
    fn the_hook_runs_once_inside_the_end_message_even_with_the_loop_busy() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        crate::set_session_end_hook(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        end(false);
        assert_eq!(calls.load(Ordering::SeqCst), 0, "o fim cancelado não fecha nada");
        end(true);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        end(true);
        assert_eq!(calls.load(Ordering::SeqCst), 1, "uma vez só, mesmo com várias janelas");
        // Numa thread nova (o `ENDED` é da thread da tela), um gancho que entra em pânico.
        std::thread::spawn(|| {
            crate::set_session_end_hook(|| panic!("o gancho falhou"));
            end(true);
        })
        .join()
        .expect("o pânico do gancho não passa adiante");
    }
}
