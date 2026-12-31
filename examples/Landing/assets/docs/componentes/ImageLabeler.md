# ImageLabeler

Diz o que aparece numa imagem (mais de 400 categorias, em inglês), ou as categorias de um modelo do app.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `model` | Modelo | texto | Um modelo do app em TensorFlow Lite (`assets/flores.tflite`); vazio, o padrão. |
| `min_confidence` | Confiança mínima | número | A menor confiança que entra no resultado. |
| `max_results` | Máximo de resultados | inteiro | Quantas categorias, no máximo (0: todas). |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_labeled` | a análise da imagem terminou, com o que há nela | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `ImageLabeler1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ImageLabeler", "name": "ImageLabeler1", "on_labeled": "image_labeler1_labeled" }
```

E o handler, um método do form (`self.ImageLabeler1` já é um `ImageLabeler`):

```rust
impl FrmPrincipal {
    pub fn image_labeler1_labeled(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("ImageLabeler1: on_labeled");
    }
}
```
