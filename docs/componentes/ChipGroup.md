### O teclado

As setas andam pelos chips e Home e End vão às pontas; o anel do foco mostra o chip do teclado.
Com uma escolha só, a seta já escolhe (como os rádios); com `multiple`, só leva o anel, e
Espaço ou Enter alternam o chip. Sem `wrap`, a linha rola até o chip do teclado aparecer.

### Os itens e o `selected`

Um texto repetido nos `items` vira um chip só: o `selected` guarda os textos, e dois chips
iguais marcariam juntos. O `selected` aceita um texto que não está nos `items` e o lê de volta
como foi gravado, sem marcar nada: o app que troca os `items` depois não perde a escolha.

Com `wrap` e `auto_size`, a altura cresce até caber a última linha de chips.
