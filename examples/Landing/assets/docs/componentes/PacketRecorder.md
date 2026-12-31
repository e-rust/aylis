# PacketRecorder

Grava o que já chega comprimido (uma câmera, a tela remota) num MP4 ou num MKV, sem recodificar. Não visual.

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `container` | Formato do arquivo | um de: `mp4`, `mkv` | O arquivo: `mp4` (abre em todo lugar; a queda no meio perde a gravação) ou `mkv` (o que já foi gravado sobrevive; a feature `media-mkv`, que a IDE liga sozinha). |
| `record_video` | Gravar vídeo | lógico | Grava o vídeo. |
| `video_codec` | Codec do vídeo | um de: `h264`, `h265`, `av1`, `other` | O formato em que o vídeo chega (`h264` ou `h265`). |
| `video_parameters` | Parâmetros do vídeo | texto | Os parâmetros do vídeo (VPS, SPS, PPS) que chegaram à parte, em base64: Annex-B, `avcC` ou `hvcC`. Vazio: os de dentro do primeiro quadro-chave. |
| `record_audio` | Gravar o som | lógico | Grava o som. |
| `audio_codec` | Codec do som | um de: `aac`, `pcm`, `alaw`, `ulaw` | O formato em que o som chega: `aac`, `pcm`, `alaw` ou `ulaw`. |
| `audio_rate` | Taxa do som | inteiro | A taxa do som que chega, em Hz. |
| `audio_channels` | Canais do som | inteiro | Os canais do som que chega. |
| `audio_config` | Configuração do som | texto | O `AudioSpecificConfig` do AAC, em base64 (vazio: AAC-LC na taxa e nos canais acima). |

## Em código

No form, o `PacketRecorder1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PacketRecorder", "name": "PacketRecorder1" }
```

E o handler, um método do form (`self.PacketRecorder1` já é um `PacketRecorder`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.PacketRecorder1.record_video(ui);
        self.PacketRecorder1.set_record_video(ui, !atual);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o PacketRecorder

### Gravar sem recodificar

O vídeo H.264 ou H.265 e o som AAC que já chegam comprimidos vão direto para o arquivo: gasta pouco
processador e não perde qualidade. O arquivo é escrito aos poucos, sem guardar a gravação na memória.

```rust
PacketRecorder::start(ui, self.gravador.id, Path::new("reuniao.mp4"))?;
let sink = PacketRecorder::sink(ui, self.gravador.id).expect("o gravador");
// Na thread que recebe os pacotes:
sink.write_video(&pacote, tempo_em_segundos)?;
// No fim, a duração gravada:
let segundos = PacketRecorder::stop(ui, self.gravador.id)?;
```

A gravação começa no primeiro quadro-chave.

### MP4 ou MKV

| `container` | Vantagem | Cuidado |
|---|---|---|
| `mp4` | Abre em todo lugar | Uma queda no meio da gravação perde o arquivo |
| `mkv` | O que já foi gravado sobrevive a uma queda | Menos programas abrem |

O som pode ser AAC, PCM ou G.711 (`alaw`, `ulaw`), conforme o `audio_codec`.
