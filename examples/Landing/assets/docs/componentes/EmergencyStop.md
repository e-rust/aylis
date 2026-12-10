# EmergencyStop

![EmergencyStop](img/EmergencyStop.png)

Botão de emergência (cogumelo vermelho sobre fundo amarelo): o clique (ou Espaço/Enter) trava (`pressed`), com `on_change`; destravar é do app, pelo código (`pressed = false`), depois de conferir a causa, como girar ou puxar o cogumelo de verdade.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `pressed` | Pressionado | lógico | Travado (apertado): o clique trava e dispara `on_change`; destrava pelo código. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `EmergencyStop1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EmergencyStop", "name": "EmergencyStop1", "on_change": "emergency_stop1_change" }
```

E o handler, um método do form (`self.EmergencyStop1` já é um `EmergencyStop`):

```rust
impl FrmPrincipal {
    pub fn emergency_stop1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.EmergencyStop1.pressed(ui);
        self.EmergencyStop1.set_pressed(ui, !atual);
    }
}
```

## Mais sobre o EmergencyStop

### Travar e destravar

Como o botão de verdade, o clique (ou Espaço/Enter) só trava: o `pressed` vira `true` e o
`on_change` chega uma vez, com `true`. Cliques a mais com o botão travado não mudam nada.
Destravar é decisão do app, depois de conferir que a causa da parada foi resolvida: grave
`pressed = false` pelo código (`self.EmergencyStop1.set_pressed(ui, false)`).
