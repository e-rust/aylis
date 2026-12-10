### Tocar a lista

Ligue o `player` num `MediaPlayer` ou num `VideoPlayer` e ponha os arquivos em `items`.
`play_index(i)` começa, `next` e `previous` andam (o `previous` volta ao começo da faixa
depois de 3 s), e o `on_track_change` avisa a faixa nova (-1 no fim). Com `gapless` (ligado)
e um `MediaPlayer`, a próxima faixa é aberta antes do fim da atual e emendada sem silêncio.

`repeat` = `one` repete a faixa; `all` volta ao começo da lista. O `shuffle` sorteia uma ordem
que passa por todas antes de repetir, e sorteia de novo a cada volta.

### Nas pontas

- Sem `player`, `play_index`, `next` e `previous` devolvem erro e o `index` não muda.
- `next` na última faixa, sem `repeat`, para o player e põe o `index` em -1.
- Um arquivo que não abre dá um `on_error` e a lista passa para a faixa seguinte.
- Mudar o `index` pelo código toca a faixa se o player estiver tocando; parado, só a abre.
  `index` = -1 para.
