//! Reconhece, no que um programa escreve no erro padrão, a queda dele (o pânico, a exceção sem
//! tratamento). O erro padrão também leva o que não é erro (um `eprintln!`, o log de uma
//! biblioteca), e quem mostra a saída só destaca o que esta regra aponta.

/// `text` é uma linha de erro de verdade? `above`: a linha de cima, se ela já era de erro (a
/// mensagem do pânico do Rust e da exceção do Free Pascal vem embaixo do cabeçalho).
pub fn is_crash_line(text: &str, above: Option<&str>) -> bool {
    let text = text.trim_start();
    above.is_some_and(|a| a.trim_end().ends_with(':') && is_header(a.trim_start())) || opens_crash(text) || names_exception(text)
}

/// O cabeçalho que tem a mensagem na linha seguinte.
fn is_header(text: &str) -> bool {
    (text.starts_with("thread '") && text.contains(" panicked at ")) || text.starts_with("An unhandled exception occurred")
}

/// A linha que abre a queda: Rust, Go, Python, Java, .NET, Node, C++ e Free Pascal, e o que
/// começa com "error:" (o `main` do Rust que devolve `Err`) ou "erro:".
fn opens_crash(text: &str) -> bool {
    const STARTS: [&str; 9] = [
        "panic: ",
        "fatal error: ",
        "Traceback (most recent call last)",
        "Exception in thread ",
        "Unhandled exception",
        "Uncaught ",
        "terminate called ",
        "Runtime error ",
        "Segmentation fault",
    ];
    let lower = text.to_lowercase();
    is_header(text) || STARTS.iter().any(|s| text.starts_with(s)) || ["error:", "error[", "erro:"].iter().any(|s| lower.starts_with(s))
}

/// `ValueError: ...`, `System.IO.IOException: ...`, `EConvertError: ...`: o nome de uma exceção
/// (com maiúscula, para não pegar um `onError: ...`) seguido da mensagem.
fn names_exception(text: &str) -> bool {
    text.split_once(':').is_some_and(|(name, _)| {
        name.starts_with(char::is_uppercase) && (name.ends_with("Error") || name.ends_with("Exception")) && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_crash_of_the_program_is_an_error() {
        for plain in [
            "conectado em 127.0.0.1:7000",
            "[2026-12-15T10:00:00Z INFO  hyper] listening",
            "tentativas sem erro: 3",
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
            "onError: registrado",
        ] {
            assert!(!is_crash_line(plain, None), "{plain}");
        }
        for crash in [
            "thread 'main' (1234) panicked at src/main.rs:3:5:",
            "Error: \"sem o arquivo\"",
            "panic: runtime error: index out of range",
            "Traceback (most recent call last):",
            "ValueError: invalid literal",
            "Exception in thread \"main\" java.lang.NullPointerException",
            "Unhandled exception. System.IO.IOException: disco cheio",
            "TypeError: x is not a function",
            "terminate called after throwing an instance of 'std::runtime_error'",
            "An unhandled exception occurred at $0000000100001A2B:",
            "EConvertError: \"a\" is an invalid integer",
        ] {
            assert!(is_crash_line(crash, None), "{crash}");
        }
    }

    /// A mensagem do pânico vem na linha de baixo; a nota depois dela já não é erro, e um erro de
    /// outra origem que termina em dois-pontos não puxa a linha seguinte.
    #[test]
    fn the_message_below_the_header_belongs_to_the_crash() {
        assert!(is_crash_line("saldo negativo", Some("thread 'main' (1234) panicked at src/main.rs:3:5:")));
        assert!(!is_crash_line("note: run with `RUST_BACKTRACE=1`", Some("saldo negativo")));
        assert!(!is_crash_line("conectado", Some("✖ erro em a.rs:")));
    }
}
