# VideoPacketDecoder

Decodifica o H.264 e o H.265 que o app recebe por pacotes, numa thread própria, e mostra no `VideoPlayer` do `target` (ou entrega os quadros ao `on_frame` do código). Não visual; sem pacotes, nada roda.

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `codec` | Codec | um de: `h264`, `h265` | O formato dos pacotes (`h264` ou `h265`). |
| `decoder` | Decodificador | um de: `auto`, `gpu`, `cpu` | Onde decodificar: `auto` e `gpu` tentam a placa e caem no processador; `cpu`, só ele. |
| `low_latency` | Baixa latência | lógico | Entrega cada quadro o quanto antes (a fonte é ao vivo). Desligado, o decodificador pode guardar alguns. |
| `target` | Alvo | componente | O `VideoPlayer` que mostra os quadros. |
| `provider` | Provedor | componente | O provedor (um `FfmpegPacketDecoder`); vazio: o decodificador do sistema. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_start` | — | — |  |
| `on_keyframe_needed` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `VideoPacketDecoder1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "VideoPacketDecoder", "name": "VideoPacketDecoder1", "on_start": "video_packet_decoder1_start" }
```

E o handler, um método do form (`self.VideoPacketDecoder1` já é um `VideoPacketDecoder`):

```rust
impl FrmPrincipal {
    pub fn video_packet_decoder1_start(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.VideoPacketDecoder1.low_latency(ui);
        self.VideoPacketDecoder1.set_low_latency(ui, !atual);
    }
}
```

## Mais sobre o VideoPacketDecoder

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
