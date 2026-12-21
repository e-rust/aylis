# Testes do projeto

A ferramenta `test` do MCP da IDE roda os testes do projeto e devolve o resultado de cada um: os
que passaram, os que falharam (com a mensagem) e os pulados. Os testes ficam na pasta do código
(`<projeto>/rust`): os `tests/*.rs` e os `#[test]` do código, rodados com
`cargo test --no-fail-fast`.

## Exemplo

A Calculadora (`examples/Calculadora`) tem os testes do motor em `rust/tests/motor.rs`.
