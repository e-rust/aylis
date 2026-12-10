# Motor

![Motor](img/Motor.png)

Motor de supervisório: o símbolo com o estado (ligado, desligado, em alarme) nas cores da indústria.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `label` | Rótulo | texto | O texto do equipamento: no corpo do motor (vazio: "M") e embaixo da bomba. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `speed` | Velocidade | número | Voltas por segundo do desenho, ligado. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `running` | Ligado | lógico | Ligado: gira e fica verde; desligado, parado e cinza. |
| `alarm` | Alarme | lógico | Em alarme: fica vermelho e o contorno pisca. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_click` | o clique (ou Espaço/Enter): o app decide ligar ou desligar | — |  |

## Em código

No form, o `Motor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Motor", "name": "Motor1", "on_click": "motor1_click" }
```

E o handler, um método do form (`self.Motor1` já é um `Motor`):

```rust
impl FrmPrincipal {
    pub fn motor1_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Motor1.running(ui);
        self.Motor1.set_running(ui, !atual);
    }
}
```
