# InputSimulator

Teclado e mouse simulados no sistema inteiro: o que o app manda chega ao programa em foco como se o usuário tivesse digitado e clicado. É a peça de quem controla outra máquina, automatiza um programa que não tem API ou faz um teclado virtual. Dentro do próprio app, não precisa dele: use o acesso tipado e, nos testes, os roteiros.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Abre a simulação; desligar solta o que ficou apertado e fecha. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_ready` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `InputSimulator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "InputSimulator", "name": "InputSimulator1", "on_ready": "input_simulator1_ready" }
```

E o handler, um método do form (`self.InputSimulator1` já é um `InputSimulator`):

```rust
impl FrmPrincipal {
    pub fn input_simulator1_ready(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.InputSimulator1.active(ui);
        self.InputSimulator1.set_active(ui, !atual);
    }
}
```
