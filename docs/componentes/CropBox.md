### A seleção

`sel_x`, `sel_y`, `sel_width` e `sel_height` são ajustados à imagem também quando vêm do
código: o lado fica entre o `min_size` e a imagem, e a seleção se afasta da borda em vez de
encolher. `on_change` só sai quando a seleção muda, e um clique sem arraste não muda nada.

### Teclado

Com foco, as setas movem a seleção pelo `snap` (10 vezes com Ctrl), Shift + setas mudam o
tamanho e Esc, no meio de um arraste, volta a seleção ao que era.
