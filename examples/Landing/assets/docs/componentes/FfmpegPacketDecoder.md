# FfmpegPacketDecoder

O provedor FFmpeg do `VideoPacketDecoder`: ligue-o no `provider` dele. Não visual.

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `library_path` | Pasta das bibliotecas | texto | A pasta das bibliotecas (`avcodec`, `avutil`). Vazio: a do `AYLIS_FFMPEG_DIR`, a do executável e as do sistema. Vale antes do primeiro uso no processo. |

## Em código

No form, o `FfmpegPacketDecoder1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FfmpegPacketDecoder", "name": "FfmpegPacketDecoder1" }
```

E o handler, um método do form (`self.FfmpegPacketDecoder1` já é um `FfmpegPacketDecoder`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.FfmpegPacketDecoder1.library_path(ui);
        self.FfmpegPacketDecoder1.set_library_path(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
