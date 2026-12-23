# Rectangle

![Rectangle](img/Rectangle.png)

Retângulo. Cada propriedade vazia (`Null`) usa o valor do tema.

**Paleta:** Shapes · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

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

## Em código

No form, o `Rectangle1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Rectangle", "name": "Rectangle1" }
```

E o handler, um método do form (`self.Rectangle1` já é um `Rectangle`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Rectangle1.fill_mid_at(ui);
        self.Rectangle1.set_fill_mid_at(ui, atual + 10.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
