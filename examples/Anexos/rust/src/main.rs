//! Anexos: o ponto de entrada do serviço. Gerado pela IDE do Aylis (pode editar).

/// Pelo Executar da IDE (ou no terminal), roda como console: Ctrl+C para (o `on_stop`).
/// Com `--install` registra o serviço no sistema e com `--uninstall` tira; o sistema o
/// inicia com `--service`.
fn main() -> Result<(), aylis::Error> {
    aylis::service::run(anexos::app)
}
