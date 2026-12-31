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

### Os formatos

O `codec` diz o que chega: `h264`, `h265`, `av1` ou `other`.

- **`av1`:** cada pacote é um quadro inteiro, com o tamanho em cada bloco (os OBUs), como no MP4. No Windows,
  pede a extensão de vídeo AV1 da loja da Microsoft; no iPhone e no Mac, pede um provedor.
- **A cor inteira (4:4:4):** em H.264 e H.265, os decodificadores do Windows e do Android não a fazem; o
  FFmpeg faz.
- **`other`:** um formato que só o seu provedor conhece. Os pacotes vão para ele como chegaram, e quem diz o
  quadro-chave é o app, no `push_keyed` (ou no método `write_keyed`).

```rust
sink.push_keyed(&pacote, tempo_em_segundos, quadro_chave);
```

### Quem decodifica

Sem `provider`, é o próprio sistema (na placa de vídeo, quando dá). Com um `FfmpegPacketDecoder` no
`provider`, é o FFmpeg instalado no computador. O Aylis não leva o FFmpeg junto: o app instala as
bibliotecas (da 4.4 à 8) e, se elas não estiverem no lugar de sempre, diz a pasta em `library_path`.
Confira a licença do FFmpeg que você distribui.

No Windows, o FFmpeg também usa a placa de vídeo, conforme o `decoder`. Se ela não servir para o vídeo,
ele recomeça no processador sem perder quadros, e o `is_hardware` diz quem está decodificando. Nos outros
sistemas, o FFmpeg usa só o processador.

No Linux, o sistema pede os pacotes `gstreamer1.0-plugins-bad` e `gstreamer1.0-libav`; sem eles, o
`on_error` diz o que falta.
