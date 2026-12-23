# Popover

![Popover](img/Popover.png)

Cartão flutuante (o popover das bibliotecas web): desenhado no form com os filhos, fica escondido até `popup(anchor)`, que o abre ao lado de `anchor`, por cima de tudo e sem sair do form. Fecha com o clique fora, o Escape ou `close()`, e avisa em `on_close`. A aparência é o estilo `Popover` do tema.

**Paleta:** Menus · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `fill2` | Segunda cor do degradê | cor | Segunda cor: com ela, o fundo vira um gradiente de `fill` até `fill2`. |
| `fill_mid` | Cor do meio do degradê | cor | Cor do meio do gradiente (opcional), na posição `fill_mid_at`. |
| `fill_mid_at` | Posição da cor do meio | número | Onde fica a `fill_mid`, de 0 a 1 (0 = no meio). |
| `gradient_angle` | Ângulo do degradê | ângulo (graus) | Direção do gradiente em graus, como no CSS: 0 = para cima, 90 = para a direita. |
| `gradient_radial` | Degradê circular | lógico | Gradiente radial: `fill` no centro até `fill2` na borda (o menor raio do retângulo). |
| `gradient_colors` | Cores do degradê | lista de cores (separadas por `;`) | Várias cores no fundo (`#1E3A8A;#7C5C8A;#C9A0A8`), espaçadas por igual na direção do `gradient_angle` (ou do centro para fora, com `gradient_radial`). No lugar do `fill` e do `fill2`. |
| `gradient_points` | Lugar das cores | pontos `x,y` (separados por espaço) | O lugar de cada cor do `gradient_colors` (`x,y` de 0 a 1, separados por espaço: `0,0 1,0.3 0.5,1`): em vez de faixas, manchas que se fundem umas nas outras. |
| `noise` | Ruído | número | O grão por cima do fundo, como o de um filme, de 0 (sem) a 1. |
| `noise_colored` | Ruído colorido | lógico | O grão em cores, no lugar do preto e branco. |
| `stroke` | Cor do traço | cor | Cor da borda; vazio: a do tema. |
| `stroke_width` | Largura do traço | número | Espessura da borda, em pontos (0 = sem borda); vazio: a do tema. |
| `stroke_dash` | Tracejado do traço | lista de números (separados por `;`) | O tracejado da borda: traço e vão em pontos, alternados (`"6;4"`, `"1.5;3"`); `"0"` é contínua; vazio: o do tema (`border_style`). |
| `radius` | Raio dos cantos | número ou lista de números | Raio dos cantos: um número, ou `[cima-esquerda, cima-direita, baixo-direita, baixo-esquerda]`. Negativo curva o canto para fora (a aba que se funde no painel). Vazio: o do tema. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `placement` | Posição | um de: `bottom`, `top`, `right`, `left` | De que lado do componente abre: `bottom` (em cima, se não couber), `top`, `right` ou `left`. |
| `gap` | Espaço entre itens | número | A distância até o componente. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_open` | abriu: já está no lugar do `placement`, ainda antes de aparecer; mude o `left`/`top` (ou o tamanho) para outro lugar, e ele acompanha o componente com essa distância | — |  |
| `on_close` | fechou (pelo clique fora, pelo Esc ou pelo `close()`), depois da saída das animações `trigger: open` | — |  |

## Em código

No form, o `Popover1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Popover", "name": "Popover1", "on_open": "popover1_open" }
```

E o handler, um método do form (`self.Popover1` já é um `Popover`):

```rust
impl FrmPrincipal {
    pub fn popover1_open(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Popover1.gap(ui);
        self.Popover1.set_gap(ui, atual + 10.0);
    }
}
```

## Mais sobre o Popover

### O botão que abre e fecha

Aberto com `popup(botão)`, o popover sabe quem o abriu: o clique (e o foco) nesse botão não
contam como fora dele. Assim o mesmo botão abre e fecha, sem o popover fechar no apertar e
reabrir no `on_click`:

```rust
pub fn btn_esforco_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
    if self.popEsforco.is_open(ui) == Ok(true) {
        let _ = self.popEsforco.close(ui);
    } else {
        let _ = self.popEsforco.popup(ui, self.btnEsforco);
    }
}
```

O conteúdo é o que estiver dentro dele (um `Panel`, uma lista, campos). A aparência é a do estilo
`Popover` do tema e muda pelas propriedades de sempre: `fill`, `stroke`/`stroke_width`, `radius`,
`shadow` e `padding` (com `0` e sem cor, ele fica só como a caixa do conteúdo).

### Outro lugar: o `on_open`

O `placement` e o `gap` põem o popover de um lado do botão. Para outro lugar, o `on_open` chega
com ele já posicionado e ainda antes de aparecer: mude o `left` e o `top`, e ele acompanha o
botão com essa distância (a janela que muda de tamanho, por exemplo).

```rust
pub fn pop_esforco_open(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
    // Centralizado sobre o botão, 10 pontos acima (o popover aberto fica na raiz do form).
    let Some(b) = ui.absolute_rect(self.btnEsforco.id) else { return };
    let (w, h) = (self.popEsforco.width(ui), self.popEsforco.height(ui));
    self.popEsforco.set_left(ui, b.x as f64 + (b.width as f64 - w) / 2.0);
    self.popEsforco.set_top(ui, b.y as f64 - h - 10.0);
}
```

Fora do form, quem garante que ele caiba é o app.

### Entrada e saída animadas

Um `FloatAnimation` (ou `ColorAnimation`) dentro do popover com `trigger: open` roda do
`start_value` ao `stop_value` ao abrir e volta ao fechar, pelo clique fora, pelo Esc ou pelo
`close()`. O popover só some, e o `on_close` só chega, quando a saída termina. Abrir de novo no
meio da saída volta do ponto em que estava, sem pulo. Durante a saída, `is_open` já responde
`false`.

```json
{ "class": "Popover", "name": "popEsforco", "children": [
  { "class": "FloatAnimation", "name": "aniSurgir", "property": "opacity",
    "start_value": 0, "stop_value": 1, "duration": 150, "trigger": "open" },
  { "class": "FloatAnimation", "name": "aniSubir", "property": "translate_y",
    "start_value": 8, "stop_value": 0, "duration": 150, "trigger": "open" }
] }
```
