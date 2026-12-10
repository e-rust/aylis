### Teclado e clique

Com o foco no mapa, as setas andam (64 pontos; com Ctrl, um quarto do mapa) e + e - aproximam e
afastam, cada passo com um `on_move`. O duplo clique aproxima (com Shift, afasta) e não dispara
o `on_map_click`.

### Sem rede

Um bloco que falhou é pedido de novo quando o mapa se move ou quando outro bloco chega (a rede
voltou). Enquanto isso, o fundo é a cor `surface_2` do tema.
