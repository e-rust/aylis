//! As preferências da área de trabalho pelo portal (`org.freedesktop.portal.Settings`), com prazo.
//!
//! São lidas ao abrir o app, antes da janela. O D-Bus espera o serviço subir, o que pode levar
//! minutos quando o portal trava (visto no Ubuntu 26.04, com ele preso ao iniciar): sem o prazo, a
//! janela não aparecia.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

/// Quanto a abertura do app espera pelo portal. Um portal que ainda não subiu leva menos de 1 s.
const LIMIT: Duration = Duration::from_secs(2);

/// O portal passou do prazo e ainda não respondeu: a próxima leitura não espera de novo.
static SILENT: AtomicBool = AtomicBool::new(false);

/// Lê do portal numa thread e espera até o prazo. `None`: não informou ou não respondeu a tempo; a
/// resposta que chega depois vai para o `late`, naquela thread.
pub(crate) fn read<T: Send + 'static>(work: impl FnOnce(&Connection) -> Option<T> + Send + 'static, late: impl FnOnce(T) + Send + 'static) -> Option<T> {
    in_time(&SILENT, LIMIT, move || Connection::session().ok().and_then(|c| work(&c)), late)
}

fn in_time<T: Send + 'static>(silent: &'static AtomicBool, limit: Duration, work: impl FnOnce() -> Option<T> + Send + 'static, late: impl FnOnce(T) + Send + 'static) -> Option<T> {
    let limit = if silent.load(Ordering::SeqCst) { Duration::ZERO } else { limit };
    let (sender, answer) = channel();
    let thread = std::thread::Builder::new().name("aylis-portal".into()).spawn(move || {
        let value = work();
        silent.store(false, Ordering::SeqCst);
        // Quem esperava já desistiu.
        if let Err(unsent) = sender.send(value)
            && let Some(value) = unsent.0
        {
            late(value);
        }
    });
    if thread.is_err() {
        return None;
    }
    match answer.recv_timeout(limit) {
        Ok(value) => value,
        Err(_) => {
            silent.store(true, Ordering::SeqCst);
            // Respondeu entre o prazo e aqui: não se perde, e o `late` não roda.
            answer.try_recv().ok().flatten()
        }
    }
}

/// O valor de uma preferência.
pub(crate) fn value(conn: &Connection, namespace: &str, key: &str) -> Option<OwnedValue> {
    let call = |method: &str| conn.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Settings"), method, &(namespace, key)).ok();
    // O `ReadOne` (versão 2) devolve o valor; o `Read` antigo, o valor dentro de outro.
    let reply = call("ReadOne").or_else(|| call("Read"))?;
    let mut value: OwnedValue = reply.body().deserialize().ok()?;
    loop {
        let inner = match &*value {
            Value::Value(inner) => inner.try_clone().ok().and_then(|v| OwnedValue::try_from(v).ok()),
            _ => None,
        };
        match inner {
            Some(v) => value = v,
            None => return Some(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_portal_that_does_not_answer_does_not_hold_the_app() {
        static SILENT: AtomicBool = AtomicBool::new(false);
        let began = Instant::now();
        let (release, held) = channel::<()>();
        let (late, arrived) = channel();
        let first = in_time(&SILENT, Duration::from_millis(100), move || held.recv().ok().map(|_| 7), move |v| late.send(v).unwrap());
        assert_eq!(first, None);
        // A segunda leitura não espera o prazo de novo.
        let (_never, held) = channel::<()>();
        assert_eq!(in_time(&SILENT, Duration::from_secs(60), move || held.recv().ok(), |_| ()), None);
        assert!(began.elapsed() < Duration::from_secs(20), "{:?}", began.elapsed());
        // O que chega depois do prazo não se perde.
        release.send(()).unwrap();
        assert_eq!(arrived.recv_timeout(Duration::from_secs(20)), Ok(7));
    }

    #[test]
    fn an_answer_in_time_is_returned() {
        static SILENT: AtomicBool = AtomicBool::new(false);
        assert_eq!(in_time(&SILENT, Duration::from_secs(20), || Some(3), |_| panic!("chegou a tempo")), Some(3));
    }
}
