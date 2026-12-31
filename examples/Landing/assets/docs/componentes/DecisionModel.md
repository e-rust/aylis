# DecisionModel

Decide sobre um texto ou uma imagem: responde às `questions` (sim ou não, uma opção, uma nota) com a confiança de cada resposta. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `questions` | Perguntas | lista de `DecisionQuestion` | As perguntas. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_decided` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `DecisionModel1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DecisionModel", "name": "DecisionModel1", "on_decided": "decision_model1_decided" }
```

E o handler, um método do form (`self.DecisionModel1` já é um `DecisionModel`):

```rust
impl FrmPrincipal {
    pub fn decision_model1_decided(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = &self.DecisionModel1;
    }
}
```
