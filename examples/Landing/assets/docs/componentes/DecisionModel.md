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
| `on_decided` | a decisão ficou pronta | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `DecisionModel1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DecisionModel", "name": "DecisionModel1", "on_decided": "decision_model1_decided" }
```

E o handler, um método do form (`self.DecisionModel1` já é um `DecisionModel`):

```rust
impl FrmPrincipal {
    pub fn decision_model1_decided(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("DecisionModel1: on_decided");
    }
}
```
