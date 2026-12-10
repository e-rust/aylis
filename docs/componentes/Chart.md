### O teclado

Com o foco no gráfico, ← e → andam pelo ponto destacado (o `highlight_index`, com o
`on_hover`), Home e End vão ao primeiro e ao último, Enter e Espaço clicam no ponto (o
`on_click`, como o clique na coluna), + e - aproximam e afastam (com o `zoom`) e Esc desiste
da faixa (`select_range`) ou do arrasto em curso, com a janela de volta à de antes.

### A legenda

Os itens que não cabem numa linha vão para a seguinte (até metade da altura do gráfico), e os
nomes compridos são cortados na largura dele. Clicar na legenda esconde ou mostra a série e não
dispara o `on_click`.

### O limite do zoom

A roda e as teclas + e - aproximam até uns 10 pontos à vista, seja qual for o tamanho dos dados.
