# TextSummarizer

Resume um artigo ou uma conversa em um a três tópicos (inglês, japonês e coreano). O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `input` | Campo de texto | um de: `article`, `conversation` | O que se resume. |
| `length` | Comprimento | um de: `one_bullet`, `two_bullets`, `three_bullets` | Quantos tópicos. |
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

No form, o `TextSummarizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextSummarizer", "name": "TextSummarizer1", "on_text": "text_summarizer1_text" }
```

E o handler, um método do form (`self.TextSummarizer1` já é um `TextSummarizer`):

```rust
impl FrmPrincipal {
    pub fn text_summarizer1_text(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.TextSummarizer1.language(ui);
        self.TextSummarizer1.set_language(ui, format!("{atual}!"));
    }
}
```
