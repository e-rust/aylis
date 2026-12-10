### Abrir e tocar

`file` abre o vídeo e `on_ready` avisa quando a duração e o tamanho já valem. O erro ao abrir
chega no `on_error` e aparece no próprio controle. `on_end` chega no fim mesmo com o player
escondido.

### Teclado

Com `keyboard_controls` ligado, o player recebe foco: Espaço toca e pausa, ← e → andam 5 s
(10 s com Shift), Home e End vão às pontas. Desligado (o padrão), as teclas ficam para o app.

### Com outros componentes

A `Playlist`, o `MediaInfo` e a `MediaSession` aceitam o `VideoPlayer` como player, igual ao
`MediaPlayer`.
