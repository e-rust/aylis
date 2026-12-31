# ObjectDetector

Acha objetos numa imagem e, ao vivo, segue cada um; com um modelo do app, diz o que são.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `model` | Modelo | texto | Um modelo de classificação do app em TensorFlow Lite; vazio, o padrão (moda, comida, casa, lugar e planta). |
| `multiple` | Vários | lógico | Até cinco objetos; desligado, só o mais evidente. |
| `classify` | Classificar | lógico | As categorias de cada objeto. |
| `tracking` | Acompanhar | lógico | O mesmo número para o mesmo objeto de um quadro para o outro. |
| `min_confidence` | Confiança mínima | número | A menor confiança de uma categoria (com um modelo do app). |
| `max_results` | Máximo de resultados | inteiro | Quantas categorias por objeto, no máximo (0: o padrão; com um modelo do app). |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_detected` | a análise da imagem terminou, com os objetos achados | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `ObjectDetector1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ObjectDetector", "name": "ObjectDetector1", "on_detected": "object_detector1_detected" }
```

E o handler, um método do form (`self.ObjectDetector1` já é um `ObjectDetector`):

```rust
impl FrmPrincipal {
    pub fn object_detector1_detected(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("ObjectDetector1: on_detected");
    }
}
```
