# Image

![Image](img/Image.png)

Mostra uma imagem do aplicativo (`image: "assets/images/logo.png"`, lida pelo serviço de recursos do projeto) ou uma `Image` definida por código (`set_picture`). Um arquivo do disco ou bytes na memória (a capa de uma música) vêm pelo código: `ImageView::set_image_file` e `ImageView::set_image_bytes` (decidido em 21/11: o form não aponta para uma pasta da máquina de quem desenhou).

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Escolher uma foto e mostrar

O `execute` abre a caixa do sistema e volta na hora; o arquivo escolhido chega depois, no `on_select` (uma lista: com `multiple`, vários). A imagem mostra o arquivo pelo `set_image_file`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmOpenDialogImage",
    "caption": "Foto",
    "width": 420,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "OpenDialog",
        "name": "dlgFoto",
        "title": "Escolha a foto",
        "filter": "Imagens|*.png;*.jpg;*.jpeg",
        "on_select": "dlg_foto_select"
      },
      {
        "class": "Button",
        "name": "btnEscolher",
        "text": "Escolher foto…",
        "height": 40,
        "align": "top",
        "on_click": "btn_escolher_click"
      },
      {
        "class": "Label",
        "name": "lblArquivo",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Image",
        "name": "imgFoto",
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmOpenDialogImage;

impl FrmOpenDialogImage {
    pub fn btn_escolher_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgFoto.execute(ui);
    }

    pub fn dlg_foto_select(&mut self, ui: &mut Ui, _sender: crate::generated::OpenDialog, arquivos: Vec<String>) -> Result<(), String> {
        let Some(arquivo) = arquivos.first() else { return Ok(()) };
        self.imgFoto.set_image_file(ui, arquivo)?;
        let nome = std::path::Path::new(arquivo).file_name().map_or(arquivo.clone(), |n| n.to_string_lossy().to_string());
        self.lblArquivo.set_text(ui, nome);
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `image` | Imagem | texto | Caminho do arquivo, relativo à pasta do projeto (só os do projeto; um do disco, pelo `ImageView::set_image_file`). |
| `fallback_image` | Imagem reserva | texto | A imagem do app mostrada quando não há `image` ou quando ela não abre (a silhueta de quem não tem foto); vazio: nada aparece. |
| `fit` | Ajuste | um de: `contain`, `cover`, `stretch`, `center`, `original` | Como a imagem ocupa o controle: `contain` (inteira, mantendo a proporção), `cover` (cobre, cortando as bordas), `stretch` (estica), `center` ou `original` (tamanho real). |
| `radius` | Raio dos cantos | número | Arredonda os cantos (recorta a imagem). |
| `animate` | Animar | lógico | Toca o GIF e o WebP animados (desligado: o primeiro quadro). |
| `image_quality` | Qualidade das imagens | um de: `auto`, `fast` | `fast`: a imagem reduzida sai pelo filtro linear, mais barato e serrilhado na redução forte; `auto` (o padrão) segue o `image_quality` do form. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `zoomable` | Ampliar com pinça | lógico | A pinça amplia e o dedo arrasta a imagem ampliada. |
| `wheel_zoom` | Zoom pela roda | lógico | Com `zoomable`: a roda do mouse amplia em volta do ponteiro sem o Ctrl (o que está em volta não rola com o mouse em cima da imagem). |
| `drag_pan` | Arrastar para mover | lógico | Com `zoomable`: o botão esquerdo do mouse arrasta a imagem ampliada, e dois cliques voltam à imagem inteira. |
| `max_zoom` | Zoom máximo | número | A maior ampliação (5 = cinco vezes). |
| `zoom_bounds` | Limite do zoom | um de: `control`, `image` | O que não sai da área ao mover: `control` (as faixas vazias do `contain` andam junto) ou `image` (sem vão nas bordas, e no meio enquanto couber). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_transform` | — | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Image1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Image", "name": "Image1", "on_transform": "image1_transform" }
```

E o handler, um método do form (`self.Image1` já é um `Image`):

```rust
impl FrmPrincipal {
    pub fn image1_transform(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Image1: on_transform");
    }
}
```

## Mais sobre o Image

### Arquivo do disco e bytes

A propriedade `image` é um arquivo do projeto (`assets/images/logo.png`): o form não aponta
para uma pasta da máquina de quem desenhou. Um arquivo do disco ou uma imagem na memória (a
capa embutida numa música, uma foto baixada) vêm pelo código:

```rust
self.imgCapa.set_image_file(ui, "/home/ana/Música/capa.jpg")?;
self.imgCapa.set_image_bytes(ui, &bytes);
let fundo = self.imgCapa.dominant_color(ui)?; // a cor mais comum, para o degradê
```

Pelo nome (o `invoke` dos roteiros e do MCP), o `set_image_bytes` recebe os bytes em base64. Um `image` que não está
no projeto avisa na saída da IDE (no app compilado para depurar).

### Imagens só na memória, pelo caminho

Uma imagem colada, baixada ou gerada, que nunca vira arquivo, pode ganhar um caminho na memória
do app. Daí em diante, todo controle que lê esse caminho como arquivo do projeto mostra os
bytes guardados: o `image` deste componente, a imagem de um `Markdown` (`![](anexos/1.png)`), o
`AnimatedImage`.

```rust
ui.put_resource("anexos/1.png", bytes);   // antes de pôr o caminho no controle
self.imgAnexo.set_image(ui, "anexos/1.png");
// ...
ui.remove_resource("anexos/1.png");       // quando a conversa fecha
```

A memória é do app: o Aylis não tira sozinho o que foi guardado.
Para trocar uma imagem que já está na tela, use outro caminho (o controle guarda a que já leu).

### Desenhar por cima da imagem

`set_overlay` recebe uma função que desenha em **pixels da imagem**: o canto de cima, à esquerda, é o
(0, 0). O `fit`, o zoom e o deslocamento já vêm aplicados, e uma marca fica no mesmo lugar da foto
quando a pessoa aproxima ou arrasta.

```rust
ImageView::set_overlay(ui, self.imgFoto.id, |canvas, ctx, space| {
    let line = 2.0 / space.scale.x; // dois pontos da tela em qualquer zoom
    canvas.stroke_rect(RectF::new(120.0, 80.0, 60.0, 40.0), 0.0, &Stroke::new(ctx.theme.color("primary"), line));
});
```

Mudou o que a função desenha: `ui.damage(self.imgFoto.id)`. Para o clique, `to_image` leva um ponto do
controle para a imagem, e `to_view` traz de volta; `image_rect` é o lugar que ela ocupa. O
`on_transform` avisa do zoom e do deslocamento, para acompanhar com outro controle.
