### O que sai no arquivo

O `separator` aceita `\t` digitado (no Object Inspector ou no JSON) como a tabulação. Um número
com o separador dentro sai entre aspas (`1,5` com `separator` = `,` e a vírgula decimal ligada
vira `"1,5"`), e NaN e infinito saem como célula vazia.

Com `escape_formulas` (ligado por padrão), o texto que começa com `=`, `+`, `-` ou `@` ganha um
`'` na frente: a planilha mostra o texto em vez de executar uma fórmula vinda dos dados (a
injeção de CSV). Desligue para exportar o texto exatamente como está, quando o arquivo não vai
para uma planilha.
