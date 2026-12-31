# DBImage

![DBImage](img/DBImage.png)

Imagem de um campo: campo `blob` com os bytes da imagem (PNG, JPEG...) ou campo de texto com o caminho de um arquivo do projeto.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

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
| `editable` | Editável | lógico | Deixa a pessoa trocar a imagem de um campo `blob` (colar, soltar um arquivo, escolher ou tirar). |
| `zoomable` | Ampliar com pinça | lógico | A pinça amplia e o dedo arrasta a imagem ampliada. |
| `wheel_zoom` | Zoom pela roda | lógico | Com `zoomable`: a roda do mouse amplia em volta do ponteiro sem o Ctrl (o que está em volta não rola com o mouse em cima da imagem). |
| `drag_pan` | Arrastar para mover | lógico | Com `zoomable`: o botão esquerdo do mouse arrasta a imagem ampliada, e dois cliques voltam à imagem inteira. |
| `max_zoom` | Zoom máximo | número | A maior ampliação (5 = cinco vezes). |
| `zoom_bounds` | Limite do zoom | um de: `control`, `image` | O que não sai da área ao mover: `control` (as faixas vazias do `contain` andam junto) ou `image` (sem vão nas bordas, e no meio enquanto couber). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` do registro cuja imagem aparece. |
| `data_field` | Campo de dados | texto | O campo com a imagem: `blob` com os bytes (PNG, JPEG...) ou texto com o caminho de um arquivo do projeto. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_image_change` | — | Ao trocar a imagem |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |
| `on_transform` | — | — |  |

## Em código

No form, o `DBImage1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DBImage", "name": "DBImage1", "on_image_change": "db_image1_image_change" }
```

E o handler, um método do form (`self.DBImage1` já é um `DBImage`):

```rust
impl FrmPrincipal {
    pub fn db_image1_image_change(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("DBImage1: on_image_change");
    }
}
```
