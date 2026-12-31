# FaceDetector

Acha rostos: a posição, a inclinação da cabeça e, se pedido, os pontos, os contornos, o sorriso e os olhos abertos. Não diz de quem é o rosto.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `mode` | Modo | um de: `fast`, `accurate` | Rápido (ao vivo) ou preciso (uma foto). |
| `landmarks` | Pontos do rosto | lógico | Os olhos, o nariz, as orelhas, as bochechas e a boca. |
| `contours` | Contornos do rosto | lógico | O contorno do rosto e das partes dele (só no maior rosto da imagem). |
| `classify` | Classificar | lógico | A chance de sorriso e de cada olho aberto. |
| `tracking` | Acompanhar | lógico | O mesmo número para o mesmo rosto de um quadro para o outro. |
| `min_size` | Tamanho mínimo | número | O menor rosto procurado, em fração da largura da imagem. |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_detected` | a análise da imagem terminou, com os rostos achados | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `FaceDetector1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FaceDetector", "name": "FaceDetector1", "on_detected": "face_detector1_detected" }
```

E o handler, um método do form (`self.FaceDetector1` já é um `FaceDetector`):

```rust
impl FrmPrincipal {
    pub fn face_detector1_detected(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("FaceDetector1: on_detected");
    }
}
```
