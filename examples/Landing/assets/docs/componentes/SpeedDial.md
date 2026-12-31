# SpeedDial

![SpeedDial](img/SpeedDial.png)

Botão flutuante que abre ações (o `v-speed-dial`): o botão principal fica no canto de baixo à direita do controle; aberto (`open`), as ações (`icons`, com `labels` ao lado) aparecem numa camada por cima do form (o serviço de popup do núcleo), acima do botão ou, sem lugar em cima, embaixo dele, sem sair do form. `on_item` com o índice da ação. Fecha com a ação, com o botão, com o clique fora e com o Esc. Só o botão pega o clique: o resto do retângulo deixa o clique passar para quem está embaixo. Pelo teclado: Enter ou Espaço abre e escolhe, as setas, Home e End andam pelas ações.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icon` | Ícone | texto | O ícone do botão principal. |
| `icons` | Ícones | lista de textos (`["a", "b"]`) | Os ícones das ações (uma ação para cada). |
| `labels` | Rótulos | lista de textos (`["a", "b"]`) | Os nomes das ações ao lado dos ícones, na mesma ordem; vazio: só os ícones. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `open` | Aberto | lógico | Aberto: as ações aparecem perto do botão principal. |

### Posição e tamanho

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `direction` | Direção | um de: `up`, `down`, `left`, `right` | Para que lado as ações abrem. O botão principal fica no canto oposto do controle: embaixo à direita para `up` e `left`, em cima à direita para `down` e embaixo à esquerda para `right`. Dos lados, os nomes ficam embaixo dos ícones. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_item` | — | — |  |
| `on_open` | — | Ao abrir |  |
| `on_close` | o form fechou | Ao fechar |  |

## Em código

No form, o `SpeedDial1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeedDial", "name": "SpeedDial1", "on_item": "speed_dial1_item" }
```

E o handler, um método do form (`self.SpeedDial1` já é um `SpeedDial`):

```rust
impl FrmPrincipal {
    pub fn speed_dial1_item(&mut self, _ui: &mut Ui, _sender: crate::generated::SpeedDial, valor: i64) {
        println!("{valor}");
    }
}
```
