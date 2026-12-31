# SelfieSegmenter

Separa as pessoas do fundo: o recorte (com o fundo transparente) fica em `cutout`.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `tracking` | Acompanhar | lógico | Suaviza a máscara de um quadro para o outro. |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_segmented` | a pessoa foi separada do fundo, com a máscara | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SelfieSegmenter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SelfieSegmenter", "name": "SelfieSegmenter1", "on_segmented": "selfie_segmenter1_segmented" }
```

E o handler, um método do form (`self.SelfieSegmenter1` já é um `SelfieSegmenter`):

```rust
impl FrmPrincipal {
    pub fn selfie_segmenter1_segmented(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SelfieSegmenter1: on_segmented");
    }
}
```
