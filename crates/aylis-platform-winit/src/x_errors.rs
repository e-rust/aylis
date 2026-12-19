//! O tratador de erros do X11 do Aylis: um só no processo, instalado uma vez e encadeado ao que
//! estava antes (normalmente o do winit).
//!
//! O tratador do Xlib vale para o processo inteiro, e o padrão encerra o programa. Antes, o
//! atalho global e a lista de janelas trocavam o tratador por um instante e devolviam o
//! anterior: duas threads trocando ao mesmo tempo podiam deixar o errado no lugar, e os erros
//! da conexão do winit caíam, nesse meio-tempo, no que ignorava. Agora cada erro é separado pela
//! conexão de onde veio: os das conexões do Aylis ([`own`]) ficam anotados para quem fez o
//! pedido ler ([`take`]), e o resto vai ao tratador anterior, sem mudança.
//!
//! Se outra biblioteca trocar o tratador depois, o nosso sai do caminho (o mesmo vale para o do
//! winit; o X11 não tem como evitar): os erros das nossas conexões vão então para o dela.

use std::os::raw::c_int;
use std::sync::{Mutex, OnceLock};

use x11_dl::xlib::{Display, XErrorEvent, Xlib};

type Handler = unsafe extern "C" fn(*mut Display, *mut XErrorEvent) -> c_int;

/// O tratador que estava antes do nosso (o do winit, ou o padrão do Xlib).
static PREVIOUS: OnceLock<Option<Handler>> = OnceLock::new();

/// As conexões do Aylis e o primeiro erro de cada uma desde a última leitura.
static OWN: Mutex<Vec<(usize, Option<u8>)>> = Mutex::new(Vec::new());

/// O que fazer com um erro de uma conexão: anotar (a nossa) ou passar adiante.
#[derive(Debug, PartialEq, Eq)]
enum Route {
    Noted,
    Previous,
}

/// Anota o erro se a conexão é do Aylis (só o primeiro desde a última leitura: é o que diz o
/// que deu errado no pedido).
fn route(own: &mut [(usize, Option<u8>)], display: usize, code: u8) -> Route {
    match own.iter_mut().find(|(d, _)| *d == display) {
        Some((_, first)) => {
            first.get_or_insert(code);
            Route::Noted
        }
        None => Route::Previous,
    }
}

unsafe extern "C" fn handler(display: *mut Display, event: *mut XErrorEvent) -> c_int {
    // SAFETY: o Xlib passa o erro válido.
    let code = unsafe { (*event).error_code };
    // O tratador roda dentro do Xlib: nada aqui chama o Xlib, e o lock é só desta lista.
    let routed = route(&mut OWN.lock().unwrap_or_else(|e| e.into_inner()), display as usize, code);
    if routed == Route::Previous {
        if let Some(Some(previous)) = PREVIOUS.get() {
            // SAFETY: o tratador que o Xlib tinha, com os mesmos argumentos que ele receberia.
            return unsafe { previous(display, event) };
        }
    }
    0
}

/// Marca `display` como conexão do Aylis e instala o tratador (só na primeira vez). Chame logo
/// depois de abrir a conexão.
///
/// # Safety
/// `display` é uma conexão aberta, que fica aberta até o fim do processo.
pub(crate) unsafe fn own(lib: &Xlib, display: *mut Display) {
    {
        let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
        if !own.iter().any(|(d, _)| *d == display as usize) {
            own.push((display as usize, None));
        }
    }
    PREVIOUS.get_or_init(|| {
        // SAFETY: troca o tratador do processo pelo nosso uma vez só; o anterior fica guardado
        // para os erros das outras conexões.
        unsafe { (lib.XSetErrorHandler)(Some(handler)) }
    });
}

/// O primeiro erro de `display` desde a última leitura (e a anotação é apagada). Chame depois
/// de um `XSync`, que espera as respostas do servidor ao pedido.
pub(crate) fn take(display: *mut Display) -> Option<u8> {
    OWN.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|(d, _)| *d == display as usize).and_then(|(_, first)| first.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_errors_of_our_connections_are_noted_and_the_rest_goes_on() {
        let mut own = vec![(10usize, None), (20, None)];
        assert_eq!(route(&mut own, 10, 3), Route::Noted);
        // Só o primeiro: é o que diz o que deu errado no pedido.
        assert_eq!(route(&mut own, 10, 10), Route::Noted);
        assert_eq!(own[0].1, Some(3));
        assert_eq!(own[1].1, None);
        // A conexão do winit (ou de qualquer outro) vai ao tratador anterior, sem anotação.
        assert_eq!(route(&mut own, 30, 3), Route::Previous);
        assert_eq!(own, vec![(10, Some(3)), (20, None)]);
    }
}
