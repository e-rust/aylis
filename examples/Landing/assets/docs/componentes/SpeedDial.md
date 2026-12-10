# SpeedDial

![SpeedDial](img/SpeedDial.png)

Botão flutuante que abre ações (o `v-speed-dial`): o botão principal fica no canto de baixo à direita do controle; aberto (`open`), as ações (`icons`, com `labels` ao lado) aparecem numa camada por cima do form (o serviço de popup do núcleo), acima do botão ou, sem lugar em cima, embaixo dele, sem sair do form. `on_item` com o índice da ação. Fecha com a ação, com o botão, com o clique fora e com o Esc. Só o botão pega o clique: o resto do retângulo deixa o clique passar para quem está embaixo.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icon` | Ícone | texto | O ícone do botão principal. |
| `icons` | Ícones | lista de textos (separados por `;`) | Os ícones das ações, separados por `;` (uma ação para cada). |
| `labels` | Rótulos | lista de textos (separados por `;`) | Os nomes das ações ao lado dos ícones, na mesma ordem, separados por `;`; vazio: só os ícones. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `open` | Aberto | lógico | Aberto: as ações aparecem perto do botão principal. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_item` | — | — |  |

## Em código

No form, o `SpeedDial1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeedDial", "name": "SpeedDial1", "on_item": "speed_dial1_item" }
```

E o handler, um método do form (`self.SpeedDial1` já é um `SpeedDial`):

```rust
impl FrmPrincipal {
    pub fn speed_dial1_item(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SpeedDial1.open(ui);
        self.SpeedDial1.set_open(ui, !atual);
    }
}
```
