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
| `on_text` | o texto reescrito ficou pronto | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `TextRewriter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextRewriter", "name": "TextRewriter1", "on_text": "text_rewriter1_text" }
```

E o handler, um método do form (`self.TextRewriter1` já é um `TextRewriter`):

```rust
impl FrmPrincipal {
    pub fn text_rewriter1_text(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TextRewriter1: on_text");
    }
}
```
