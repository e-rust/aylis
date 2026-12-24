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
