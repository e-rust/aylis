# Carousel

![Carousel](img/Carousel.png)

Slides (o `v-carousel` / `v-window`): os controles de dentro, um de cada vez. `index` é o slide; `interval` (ms, 0 = parado) passa sozinho, menos com o mouse em cima ou o foco dentro (para quem está lendo); setas nas laterais (`show_arrows`; desligadas, o slide usa a largura toda), bolinhas embaixo e arrastar para os lados (o mouse também por cima do slide). Com o foco, ←/→ trocam e Home/End vão às pontas. `on_change`.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_arrows` | Mostra as setas | lógico | Mostra as setas de anterior e próximo nas laterais. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interval` | Intervalo | duração (ms) | Passa para o próximo sozinho a cada tantos ms; 0 = parado. |
| `cycle` | Circular | lógico | Depois do último volta ao primeiro (e antes do primeiro, o último); desligado, para nas pontas. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `index` | Índice | inteiro | O slide mostrado (a partir de 0, na ordem dos filhos). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Carousel1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Carousel", "name": "Carousel1", "on_change": "carousel1_change" }
```

E o handler, um método do form (`self.Carousel1` já é um `Carousel`):

```rust
impl FrmPrincipal {
    pub fn carousel1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Carousel1.index(ui);
        self.Carousel1.set_index(ui, atual + 1);
    }
}
```
