# PoseDetector

Acha os 33 pontos do corpo de uma pessoa (ombros, cotovelos, joelhos...), com a profundidade e a confiança de cada um.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `mode` | Modo | um de: `fast`, `accurate` | Rápido (ao vivo) ou preciso (uma foto). |
| `tracking` | Acompanhar | lógico | Segue a mesma pessoa de um quadro para o outro. |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_detected` | a análise da imagem terminou, com a pose do corpo | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `PoseDetector1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PoseDetector", "name": "PoseDetector1", "on_detected": "pose_detector1_detected" }
```

E o handler, um método do form (`self.PoseDetector1` já é um `PoseDetector`):

```rust
impl FrmPrincipal {
    pub fn pose_detector1_detected(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("PoseDetector1: on_detected");
    }
}
```
