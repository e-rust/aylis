# InputSimulator

Teclado e mouse simulados no sistema inteiro: o que o app manda chega ao programa em foco como se o usuário tivesse digitado e clicado. É a peça de quem controla outra máquina, automatiza um programa que não tem API ou faz um teclado virtual. Dentro do próprio app, não precisa dele: use o acesso tipado e, nos testes, os roteiros.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Abre a simulação; desligar solta o que ficou apertado e fecha. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `available` | lógico | O sistema deixa simular o teclado e o mouse (Windows, macOS e Linux). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_ready` | o sistema liberou a simulação: já dá para mandar teclas e o mouse | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `InputSimulator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "InputSimulator", "name": "InputSimulator1", "on_ready": "input_simulator1_ready" }
```

E o handler, um método do form (`self.InputSimulator1` já é um `InputSimulator`):

```rust
impl FrmPrincipal {
    pub fn input_simulator1_ready(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let available = self.InputSimulator1.available(ui);
        println!("available: {available}");
    }
}
```
