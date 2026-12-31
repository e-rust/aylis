# SmartReply

Sugere até três respostas curtas para uma conversa (só em inglês).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_suggested` | as respostas sugeridas ficaram prontas | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SmartReply1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SmartReply", "name": "SmartReply1", "on_suggested": "smart_reply1_suggested" }
```

E o handler, um método do form (`self.SmartReply1` já é um `SmartReply`):

```rust
impl FrmPrincipal {
    pub fn smart_reply1_suggested(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SmartReply1: on_suggested");
    }
}
```
