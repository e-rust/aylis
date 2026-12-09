# Column

Uma coluna do DataGrid: campo, título, largura, alinhamento, cores.

**Paleta:** Data Controls · **componente não visual**

## Exemplo: Abrir o registro com um duplo clique na linha

A grade mostra o dataset pelas colunas declaradas (`Column`: o campo, o título, o alinhamento). O duplo clique já deixou a linha clicada como registro atual: o handler lê os campos dela no dataset e abre o pedido.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDataGridOpen",
    "caption": "Pedidos",
    "on_show": "form_show",
    "width": 560,
    "height": 340,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsPedidos",
        "key_fields": "numero",
        "read_only": true,
        "children": [
          {
            "class": "Field",
            "name": "cdsPedidosNumero",
            "field_name": "numero",
            "type": "integer",
            "display_label": "Nº"
          },
          {
            "class": "Field",
            "name": "cdsPedidosCliente",
            "field_name": "cliente",
            "display_label": "Cliente"
          },
          {
            "class": "Field",
            "name": "cdsPedidosTotal",
            "field_name": "total",
            "type": "currency",
            "display_label": "Total",
            "display_format": "R$ #,##0.00"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsPedidos",
        "data_set": "cdsPedidos"
      },
      {
        "class": "Label",
        "name": "lblAberto",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "DataGrid",
        "name": "grdPedidos",
        "data_source": "dsPedidos",
        "read_only": true,
        "align": "client",
        "on_dbl_click": "grd_pedidos_dbl_click",
        "children": [
          {
            "class": "Column",
            "name": "colNumero",
            "field_name": "numero",
            "title": "Nº",
            "width": 60
          },
          {
            "class": "Column",
            "name": "colCliente",
            "field_name": "cliente",
            "title": "Cliente",
            "width": 260
          },
          {
            "class": "Column",
            "name": "colTotal",
            "field_name": "total",
            "title": "Total",
            "width": 120,
            "alignment": "trailing"
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataGridOpen;

impl FrmDataGridOpen {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let pedidos = json!([
            { "numero": 1041, "cliente": "Ana Souza", "total": 129.9 },
            { "numero": 1042, "cliente": "Bruno Lima", "total": 89.5 },
            { "numero": 1043, "cliente": "Carla Dias", "total": 302.0 },
        ]);
        data_set(ui, self.cdsPedidos.id).load_json(&pedidos).map_err(|e| e.message)
    }

    pub fn grd_pedidos_dbl_click(&mut self, ui: &mut Ui, _sender: crate::generated::DataGrid, _ponto: PointerEvent) -> Result<(), String> {
        let pedidos = view(ui, self.cdsPedidos.id);
        if pedidos.rec_no().is_none() {
            return Ok(());
        }
        let texto = format!(
            "Pedido {} de {}: {}",
            pedidos.text("numero").map_err(|e| e.message)?,
            pedidos.text("cliente").map_err(|e| e.message)?,
            pedidos.text("total").map_err(|e| e.message)?
        );
        // Num app, aqui abriria o form do pedido (`FrmPedido::create`).
        self.lblAberto.set_text(ui, texto);
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | O título do cabeçalho (vazio = o rótulo do campo; `None`, o `"title": null` do form = o cabeçalho vazio, para uma coluna de ícone sem título). |
| `hint` | Dica | texto | A dica do título (o mouse parado sobre ele). |
| `width` | Largura | número | A largura (0 = a do campo). |
| `alignment` | Alinhamento do texto | um de: `leading`, `center`, `trailing`, `justify` | O alinhamento do texto (`None` = o do campo). |
| `color` | Cor | cor | O fundo das células. |
| `text_color` | Cor do texto | cor | A cor do texto das células. |
| `kind` | Tipo | um de: `text`, `icon`, `image` | O que a coluna mostra: o texto, um ícone do `ImageList` ou a imagem do campo. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `visible` | Visível | lógico | A coluna aparece na grade; escondida, sai dela (o campo continua no dataset). |
| `read_only` | Somente leitura | lógico | Não edita nesta coluna, mesmo com a grade editável. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `field_name` | Nome do campo | texto | O campo do dataset que a coluna mostra. |

## Em código

No form, o `Column1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Column", "name": "Column1" }
```

E o handler, um método do form (`self.Column1` já é um `Column`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Column1.field_name(ui);
        self.Column1.set_field_name(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
