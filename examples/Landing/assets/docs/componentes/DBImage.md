# DBImage

![DBImage](img/DBImage.png)

Imagem de um campo: campo `blob` com os bytes da imagem (PNG, JPEG...) ou campo de texto com o caminho de um arquivo do projeto.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `image` | Imagem | texto | Caminho do arquivo, relativo à pasta do projeto (só os do projeto; um do disco, pelo `ImageView::set_image_file`). |
| `fit` | Ajuste | um de: `contain`, `cover`, `stretch`, `center`, `original` | Como a imagem ocupa o controle: `contain` (inteira, mantendo a proporção), `cover` (cobre, cortando as bordas), `stretch` (estica), `center` ou `original` (tamanho real). |
| `radius` | Raio dos cantos | número | Arredonda os cantos (recorta a imagem). |
| `animate` | Animar | lógico | Toca o GIF e o WebP animados (desligado: o primeiro quadro). |
| `image_quality` | Qualidade das imagens | um de: `auto`, `fast` | `fast`: a imagem reduzida sai pelo filtro linear, mais barato e serrilhado na redução forte; `auto` (o padrão) segue o `image_quality` do form. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `zoomable` | Ampliar com pinça | lógico | A pinça amplia e o dedo arrasta a imagem ampliada. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` do registro cuja imagem aparece. |
| `data_field` | Campo de dados | texto | O campo com a imagem: `blob` com os bytes (PNG, JPEG...) ou texto com o caminho de um arquivo do projeto. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_transform` | — | — |  |

## Em código

No form, o `DBImage1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DBImage", "name": "DBImage1", "on_transform": "db_image1_transform" }
```

E o handler, um método do form (`self.DBImage1` já é um `DBImage`):

```rust
impl FrmPrincipal {
    pub fn db_image1_transform(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.DBImage1.data_field(ui);
        self.DBImage1.set_data_field(ui, format!("{atual}!"));
    }
}
```
