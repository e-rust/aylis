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
| `on_text` | o resumo ficou pronto | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `TextSummarizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextSummarizer", "name": "TextSummarizer1", "on_text": "text_summarizer1_text" }
```

E o handler, um método do form (`self.TextSummarizer1` já é um `TextSummarizer`):

```rust
impl FrmPrincipal {
    pub fn text_summarizer1_text(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TextSummarizer1: on_text");
    }
}
```
