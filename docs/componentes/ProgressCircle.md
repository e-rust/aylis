### `min` e `max`

Como no ProgressBar, o anel vai de `min` (vazio) a `max` (cheio), de fábrica de 0 a 100. O
número do meio é a porcentagem. O `value` gravado é guardado como foi pedido e cortado só na
leitura e na pintura: gravar o `value` antes do `max` dá o mesmo que depois.
