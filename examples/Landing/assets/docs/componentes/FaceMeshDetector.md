# FaceMeshDetector

A malha do rosto: 468 pontos com profundidade e os triângulos, para efeitos e medidas. O ML Kit só tem no Android, para rostos a até uns 2 metros.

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
| `on_detected` | a análise da imagem terminou, com as malhas dos rostos | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `FaceMeshDetector1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FaceMeshDetector", "name": "FaceMeshDetector1", "on_detected": "face_mesh_detector1_detected" }
```

E o handler, um método do form (`self.FaceMeshDetector1` já é um `FaceMeshDetector`):

```rust
impl FrmPrincipal {
    pub fn face_mesh_detector1_detected(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("FaceMeshDetector1: on_detected");
    }
}
```
