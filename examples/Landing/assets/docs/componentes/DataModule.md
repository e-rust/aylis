# DataModule

Um contêiner só de componentes não visuais e da regra de negócio, fora da tela: conexões, ClientDataSets, Timers, diálogos... É uma raiz como um form, mas nunca abre janela. Os forms que usam um DataModule o declaram em `"uses"` no layout e falam com os componentes dele pelo caminho (`dmDados.cdsClientes`); o aplicativo cria os DataModules antes dos forms. `on_create` dispara depois de carregado.

**Paleta:** Standard · **componente não visual**

## Exemplo: Os dados que vários forms usam, num lugar só

O `DataModule` não tem tela: guarda os datasets que mais de um form lê. Criado no início (`auto_create`), carrega os dados no `on_create`; os forms chegam a ele pelo acesso tipado (`DmDados::components(ui)`), sem procurar pelo nome.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "DataModule",
    "name": "dmDados",
    "on_create": "dm_dados_create",
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsEstoque",
        "key_fields": "codigo",
        "children": [
          {
            "class": "Field",
            "name": "cdsEstoqueCodigo",
            "field_name": "codigo",
            "type": "integer"
          },
          {
            "class": "Field",
            "name": "cdsEstoqueNome",
            "field_name": "nome"
          },
          {
            "class": "Field",
            "name": "cdsEstoqueQuantidade",
            "field_name": "quantidade",
            "type": "integer"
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

use crate::generated::DmDados;

impl DmDados {
    pub fn dm_dados_create(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let estoque = json!([
            { "codigo": 1, "nome": "Caderno", "quantidade": 40 },
            { "codigo": 2, "nome": "Caneta", "quantidade": 0 },
            { "codigo": 3, "nome": "Lápis", "quantidade": 12 },
        ]);
        data_set(ui, self.cdsEstoque.id).load_json(&estoque).map_err(|e| e.message)
    }
}
```

## Exemplo: Ler os dados do módulo a partir de um form

O form pega o módulo pelo acesso tipado (`DmDados::components`) e lê o dataset dele: aqui, quantos produtos estão sem estoque.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDataModuleSummary",
    "caption": "Resumo",
    "on_show": "form_show",
    "width": 400,
    "height": 160,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblResumo",
        "height": 28,
        "align": "top"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::{DmDados, FrmDataModuleSummary};

impl FrmDataModuleSummary {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let dados = DmDados::components(ui).ok_or("O módulo de dados não foi criado.")?;
        let estoque = view(ui, dados.cdsEstoque.id);
        let mut em_falta = 0;
        for linha in 0..estoque.record_count() {
            if estoque.value_at(linha, "quantidade").map_err(|e| e.message)?.as_i64() == Some(0) {
                em_falta += 1;
            }
        }
        self.lblResumo.set_text(ui, format!("{} produtos, {em_falta} sem estoque", estoque.record_count()));
        Ok(())
    }
}
```

## Propriedades

### Outros

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tag` | Marca (número) | inteiro | Um número livre para o código. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_create` | o componente foi criado (o DataModule, ao abrir o app) | — |  |

## Em código

No form, o `DataModule1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DataModule", "name": "DataModule1", "on_create": "data_module1_create" }
```

E o handler, um método do form (`self.DataModule1` já é um `DataModule`):

```rust
impl FrmPrincipal {
    pub fn data_module1_create(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("DataModule1: on_create");
    }
}
```

## Mais sobre o DataModule

### Quando usar

Um DataModule guarda o que não aparece na tela e serve a vários forms: os `ClientDataSet` e os
`DataSource`, os `Timer`, os diálogos, o `HttpClient` e a regra de negócio que os usa. Ele aparece
no designer como uma área vazia, com um ícone para cada componente, e nunca abre janela. Nos
projetos de console, de serviço e de API não há forms: o programa inteiro parte de DataModules.

### Usar em um form

O form diz em `uses` quais DataModules usa, e as ligações dele valem pelo caminho:

```json
{
  "class": "Form", "name": "frmClientes", "uses": ["dmDados"],
  "children": [
    { "class": "DataGrid", "name": "grdClientes", "data_source": "dmDados.dsClientes" }
  ]
}
```

No código, o acesso tipado é o mesmo dos forms: `dmDados.cdsClientes`. O aplicativo cria os
DataModules marcados para o início antes do primeiro form.

### Quando o `on_create` dispara

O `on_create` é disparado pelo `Application`, no `run`, quando todos os DataModules do início já
existem e o app já registrou os handlers: um DataModule pode contar com os outros ali. O de um
DataModule criado depois (`create_form`, ou pelo `uses` de um form) dispara assim que ele é criado.

Quem carrega o JSON por conta própria, com o `aylis_json::load`, recebe só os componentes: ninguém
dispara o `on_create`. É o caso de um teste sem o `Application`; se ele precisa do que o `on_create`
faz, chame o método do handler.
