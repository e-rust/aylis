# TextProofreader

Corrige a gramática e a ortografia de um texto curto digitado ou ditado (inglês, japonês, alemão, francês, italiano, espanhol e coreano). O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `input` | Campo de texto | um de: `keyboard`, `voice` | De onde veio o texto. |
| `language` | Idioma | texto | A língua do texto. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_text` | — | — |  |
| `on_partial` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `TextProofreader1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextProofreader", "name": "TextProofreader1", "on_text": "text_proofreader1_text" }
```

E o handler, um método do form (`self.TextProofreader1` já é um `TextProofreader`):

```rust
impl FrmPrincipal {
    pub fn text_proofreader1_text(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.TextProofreader1.language(ui);
        self.TextProofreader1.set_language(ui, format!("{atual}!"));
    }
}
```
