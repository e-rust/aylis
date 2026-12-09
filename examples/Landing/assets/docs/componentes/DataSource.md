# DataSource

Liga um ClientDataSet aos controles de dados (DataGrid, "Ligar a campo…"...).

**Paleta:** Data · **componente não visual**

## Exemplo: Acompanhar o registro atual e o estado do dataset

O `DataSource` liga a grade ao dataset e avisa a tela: o `on_data_change` chega quando o registro atual muda (rolou, editou) e o `on_state_change` quando o dataset entra ou sai da edição.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDataSourceStatus",
    "caption": "Produtos",
    "on_show": "form_show",
    "width": 520,
    "height": 320,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsProdutos",
        "key_fields": "codigo",
        "children": [
          {
            "class": "Field",
            "name": "cdsProdutosCodigo",
            "field_name": "codigo",
            "type": "integer"
          },
          {
            "class": "Field",
            "name": "cdsProdutosNome",
            "field_name": "nome"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsProdutos",
        "data_set": "cdsProdutos",
        "on_data_change": "ds_produtos_data_change",
        "on_state_change": "ds_produtos_state_change"
      },
      {
        "class": "Label",
        "name": "lblPosicao",
        "height": 24,
        "align": "bottom"
      },
      {
        "class": "Label",
        "name": "lblEstado",
        "height": 24,
        "align": "bottom"
      },
      {
        "class": "DataGrid",
        "name": "grdProdutos",
        "data_source": "dsProdutos",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::data::DataSetState;
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmDataSourceStatus;

impl FrmDataSourceStatus {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let produtos = json!([
            { "codigo": 1, "nome": "Teclado" },
            { "codigo": 2, "nome": "Mouse" },
            { "codigo": 3, "nome": "Monitor" },
        ]);
        data_set(ui, self.cdsProdutos.id).load_json(&produtos).map_err(|e| e.message)
    }

    pub fn ds_produtos_data_change(&mut self, ui: &mut Ui, _sender: crate::generated::DataSource) {
        let produtos = view(ui, self.cdsProdutos.id);
        let texto = match produtos.rec_no() {
            Some(linha) => format!("Produto {} de {}: {}", linha + 1, produtos.record_count(), produtos.text("nome").unwrap_or_default()),
            None => "Nenhum produto".to_string(),
        };
        self.lblPosicao.set_text(ui, texto);
    }

    pub fn ds_produtos_state_change(&mut self, ui: &mut Ui, _sender: crate::generated::DataSource) {
        let texto = match view(ui, self.cdsProdutos.id).state() {
            DataSetState::Edit => "Editando",
            DataSetState::Insert => "Incluindo",
            _ => "",
        };
        self.lblEstado.set_text(ui, texto);
    }
}
```

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_set` | Conjunto de dados | componente | O `ClientDataSet` cujos dados os controles ligados mostram e editam. |
| `auto_edit` | Edita sozinho | lógico | Começar a digitar num controle coloca o dataset em edição sozinho. |
| `enabled` | Habilitado | lógico | Desligado, os controles ficam sem dados. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_data_change` | — | — |  |
| `on_state_change` | — | — |  |

**Veja também:** [Gravar as alterações no banco](../guias/gravar-alteracoes.md)

## Em código

No form, o `DataSource1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DataSource", "name": "DataSource1", "on_data_change": "data_source1_data_change" }
```

E o handler, um método do form (`self.DataSource1` já é um `DataSource`):

```rust
impl FrmPrincipal {
    pub fn data_source1_data_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.DataSource1.auto_edit(ui);
        self.DataSource1.set_auto_edit(ui, !atual);
    }
}
```
