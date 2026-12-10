# SelectorSwitch

![SelectorSwitch](img/SelectorSwitch.png)

Chave seletora (`Man;0;Auto`): a manopla aponta para a posição escolhida. Clicar numa posição vai para ela; clicar na manopla (ou Espaço/Enter) passa para a próxima; as setas andam para um lado e para o outro. Cada mudança dispara `on_change`.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `positions` | Posições | lista de textos (separados por `;`) | As posições, separadas por `;` (`Man;0;Auto`), num arco da esquerda para a direita. |
| `item_index` | Item escolhido | inteiro | A posição escolhida (0 = a primeira). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `SelectorSwitch1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SelectorSwitch", "name": "SelectorSwitch1", "on_change": "selector_switch1_change" }
```

E o handler, um método do form (`self.SelectorSwitch1` já é um `SelectorSwitch`):

```rust
impl FrmPrincipal {
    pub fn selector_switch1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SelectorSwitch1.item_index(ui);
        self.SelectorSwitch1.set_item_index(ui, atual + 1);
    }
}
```
