### O seletor, o teclado e o `#hex`

- O clique no campo abre o `ColorPicker` embaixo dele. Sem lugar embaixo, abre em cima; sem lugar
  inteiro em nenhum dos lados, fica do lado com mais lugar, deslizado para dentro da janela
  (cobrindo o campo). Na horizontal, também fica dentro da janela.
- Fecha ao clicar de novo no campo, ao clicar fora (no fundo do form, num rótulo) e ao sair do
  campo.
- **Teclado:** Enter, Espaço, F4 e Alt+↓ abrem; Enter e Alt+↑ fecham com a cor escolhida; Esc
  fecha e volta à cor de quando o seletor abriu.
- **Digitar a cor:** o `#hex` do campo é editável. Digite ou cole `#RRGGBB`, `#RGB` e, com
  `alpha`, `#RRGGBBAA` (o `#` é opcional). O valor vale ao teclar Enter, ao abrir o seletor e ao
  sair do campo; um texto que não é cor não muda nada e volta ao valor de antes.
- O `on_change` só vem quando a cor muda, com o `#hex` (o Esc que volta à cor de antes também
  avisa, com a cor de volta).
