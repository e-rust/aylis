### Mostrar o vídeo que chega por pacotes

É para o app que recebe o vídeo já comprimido, um pacote por vez: a câmera IP, a tela de outro
computador. O `target` é o `VideoPlayer` que mostra.

```rust
let sink = VideoPacketDecoder::sink(ui, self.pdeTela.id).expect("o decodificador");
// Na thread que recebe da rede, sem passar pela tela:
sink.push(&pacote, tempo_em_segundos);
```

Pelo nome (um roteiro de teste, o MCP), o método `write` recebe o pacote em base64.

Se o app ficar para trás, os pacotes que sobram são descartados até o próximo quadro-chave, e o
`on_keyframe_needed` avisa para pedir um à origem. `low_latency` mostra cada quadro assim que ele sai.

### Quem decodifica

Sem `provider`, é o próprio sistema (na placa de vídeo, quando dá). Com um `FfmpegPacketDecoder` no
`provider`, é o FFmpeg instalado no computador, só no processador. O Aylis não leva o FFmpeg junto: o
app instala as bibliotecas (da 4.4 à 8) e, se elas não estiverem no lugar de sempre, diz a pasta em
`library_path`. Confira a licença do FFmpeg que você distribui.

No Linux, o sistema pede os pacotes `gstreamer1.0-plugins-bad` e `gstreamer1.0-libav`; sem eles, o
`on_error` diz o que falta.
