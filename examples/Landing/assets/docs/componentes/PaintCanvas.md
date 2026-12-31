# PaintCanvas

![PaintCanvas](img/PaintCanvas.png)

Uma imagem para desenhar com o mouse (o Paint).

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `color` | Cor | cor | Cor 1 (botão esquerdo). |
| `back_color` | Cor de fundo | cor | Cor 2 (botão direito, borracha e preenchimento das formas). |
| `zoom` | Zoom | número | O aumento da imagem na tela (1 = tamanho real; de 0,1 a 16). |
| `text_outline` | Contorno do texto | número | O contorno do texto (a ferramenta `text` e o `draw_text`), em pixels da imagem: 0, sem contorno (o padrão). O texto claro sobre um print, legível em qualquer fundo. Sai pela distância de cada pixel até a letra, numa camada só: a espessura é exata e a cor semitransparente fica uniforme. |
| `text_outline_color` | Cor do contorno do texto | cor | A cor do contorno do texto (o alfa dela vale para o contorno inteiro, por igual). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tool` | Ferramenta | um de: `pencil`, `brush`, `eraser`, `line`, `rectangle`, `ellipse`, `fill`, `picker`, `select`, `arrow`, `text` | A ferramenta do mouse: `pencil`, `brush`, `eraser`, `line`, `rectangle`, `ellipse`, `fill` (balde), `picker` (conta-gotas), `select`, `arrow` (seta) ou `text` (o texto, que vira pixel ao confirmar). |
| `brush_size` | Tamanho do pincel | inteiro | A espessura do traço, em pixels da imagem (1 a 64). |
| `filled` | Preenchido | lógico | Retângulo e elipse preenchidos com `back_color`. |
| `zoomable` | Ampliar com pinça | lógico | O Ctrl+roda e a pinça mudam o `zoom` (e o `on_zoom_change` avisa). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_pick` | — | — |  |
| `on_cursor` | — | — |  |
| `on_zoom_change` | o Ctrl+roda ou a pinça mudou o zoom (com `zoomable`), com o zoom novo | Ao mudar o zoom |  |

## Em código

No form, o `PaintCanvas1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PaintCanvas", "name": "PaintCanvas1", "on_change": "paint_canvas1_change" }
```

E o handler, um método do form (`self.PaintCanvas1` já é um `PaintCanvas`):

```rust
impl FrmPrincipal {
    pub fn paint_canvas1_change(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("PaintCanvas1: on_change");
    }
}
```

## Mais sobre o PaintCanvas

### Os atalhos

Com o foco no controle: Ctrl+Z desfaz, Ctrl+Y (ou Ctrl+Shift+Z) refaz, Ctrl+A seleciona tudo,
Ctrl+C copia, Ctrl+X recorta e Ctrl+V cola, pelos mesmos métodos do `invoke`. Um atalho de menu
com a mesma tecla só age quando o controle não tratou a tecla.

Um clique que não muda nenhum pixel (fora da imagem, por exemplo) não entra no desfazer nem
dispara o `on_change`.
