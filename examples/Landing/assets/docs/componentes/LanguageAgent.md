# LanguageAgent

Um agente no aparelho: além de responder, ele chama funções do app. Declare em `functions` o que ele pode fazer; cada chamada chega no `on_call`, e o app responde com `answer(call, resultado)`. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `instructions` | Instruções | texto | O que o agente é e como deve agir. |
| `functions` | Funções | lista de `AgentFunction` | As funções do app que ele pode chamar. |
| `session` | Conversa | texto | O nome da conversa (vazio: cada pedido é um). |
| `max_turns` | Máximo de rodadas | inteiro | Quantas idas e vindas com as funções, no máximo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_answer` | a resposta inteira ficou pronta | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_call` | — | — | sim (recusar com a exceção) |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `LanguageAgent1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "LanguageAgent", "name": "LanguageAgent1", "on_answer": "language_agent1_answer" }
```

E o handler, um método do form (`self.LanguageAgent1` já é um `LanguageAgent`):

```rust
impl FrmPrincipal {
    pub fn language_agent1_answer(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("LanguageAgent1: on_answer");
    }
}
```
