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
| `on_text` | o texto corrigido ficou pronto | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `TextProofreader1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextProofreader", "name": "TextProofreader1", "on_text": "text_proofreader1_text" }
```

E o handler, um método do form (`self.TextProofreader1` já é um `TextProofreader`):

```rust
impl FrmPrincipal {
    pub fn text_proofreader1_text(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TextProofreader1: on_text");
    }
}
```
