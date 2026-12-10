### Os picos

`peaks` é a lista dos picos (0 a 1, separados por `;`), que vem do JSON, do protocolo ou do
código (`set_peaks`, `set_samples` no Rust). Sem picos, o designer mostra uma onda de exemplo e
o app em execução não desenha nada.

### Arrastar e teclado

`on_change` sai durante o arraste, a cada posição nova; `on_seek` sai uma vez, ao soltar (ou
no clique), e só se a posição mudou. Um arraste cancelado volta à posição de antes.

Com foco, ← e → andam 5 s (10 s com Shift), Home e End vão às pontas.
