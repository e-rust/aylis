# SubjectSegmenter

Separa do fundo o que está em destaque na imagem (pessoas, bichos, objetos): o recorte fica em `cutout`. O ML Kit só tem no Android, e o Google Play Services baixa o modelo.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_segmented` | os assuntos foram separados do fundo, com as máscaras | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SubjectSegmenter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SubjectSegmenter", "name": "SubjectSegmenter1", "on_segmented": "subject_segmenter1_segmented" }
```

E o handler, um método do form (`self.SubjectSegmenter1` já é um `SubjectSegmenter`):

```rust
impl FrmPrincipal {
    pub fn subject_segmenter1_segmented(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SubjectSegmenter1: on_segmented");
    }
}
```
