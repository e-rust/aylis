# TextRewriter

Reescreve um texto curto noutro estilo (mais formal, mais curto, com emoji...). O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `style` | Estilo | um de: `rephrase`, `elaborate`, `emojify`, `shorten`, `friendly`, `professional` | O estilo. |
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

No form, o `TextRewriter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextRewriter", "name": "TextRewriter1", "on_text": "text_rewriter1_text" }
```

E o handler, um método do form (`self.TextRewriter1` já é um `TextRewriter`):

```rust
impl FrmPrincipal {
    pub fn text_rewriter1_text(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.TextRewriter1.language(ui);
        self.TextRewriter1.set_language(ui, format!("{atual}!"));
    }
}
```
