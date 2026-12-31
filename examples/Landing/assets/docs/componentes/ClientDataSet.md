# ClientDataSet

Tabela de dados em memória: campos, registros, filtros.

**Paleta:** Data · **componente não visual**

## Exemplo: Recusar a gravação de um registro inválido

O `before_post` é uma pergunta: o `Err` recusa a gravação, com a mensagem na tela, e o registro continua em edição. O campo obrigatório (`required`) o próprio dataset confere; o que é regra do app (o e-mail com `@`) fica no handler.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmClientDataSetBeforePost",
    "caption": "Clientes",
    "width": 520,
    "height": 320,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsClientes",
        "key_fields": "codigo",
        "before_post": "cds_clientes_before_post",
        "children": [
          {
            "class": "Field",
            "name": "cdsClientesCodigo",
            "field_name": "codigo",
            "type": "integer"
          },
          {
            "class": "Field",
            "name": "cdsClientesNome",
            "field_name": "nome",
            "required": true
          },
          {
            "class": "Field",
            "name": "cdsClientesEmail",
            "field_name": "email"
          }
        ]
      },
      {
        "class": "DataSource",
        "name": "dsClientes",
        "data_set": "cdsClientes"
      },
      {
        "class": "DataGrid",
        "name": "grdClientes",
        "data_source": "dsClientes",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmClientDataSetBeforePost;

impl FrmClientDataSetBeforePost {
    pub fn cds_clientes_before_post(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let email = view(ui, self.cdsClientes.id).text("email").map_err(|e| e.message)?;
        if !email.is_empty() && !email.contains('@') {
            return Err(format!("O e-mail \"{email}\" não tem @."));
        }
        Ok(())
    }
}
```

## Exemplo: Encher com os dados de um dataset e reagir à escolha

As cidades chegam num `ClientDataSet` (aqui, de um JSON; num app, do backend). O combo mostra o nome e guarda o código de cada uma em `values`; ao escolher, o `on_change` acha a cidade no dataset pelo código e mostra a UF.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmComboBoxDataset",
    "caption": "Cidade de entrega",
    "on_show": "form_show",
    "width": 400,
    "height": 180,
    "padding": 16,
    "children": [
      {
        "class": "ClientDataSet",
        "name": "cdsCidades",
        "key_fields": "codigo",
        "children": [
          {
            "class": "Field",
            "name": "cdsCidadesCodigo",
            "field_name": "codigo",
            "type": "integer"
          },
          {
            "class": "Field",
            "name": "cdsCidadesNome",
            "field_name": "nome"
          },
          {
            "class": "Field",
            "name": "cdsCidadesUf",
            "field_name": "uf",
            "size": 2
          }
        ]
      },
      {
        "class": "ComboBox",
        "name": "cmbCidade",
        "label": "Cidade",
        "on_change": "cmb_cidade_change",
        "height": 56,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblEscolha",
        "height": 28,
        "align": "top",
        "margins": [0, 12, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::json::serde_json::json;
use aylis::prelude::*;

use crate::generated::FrmComboBoxDataset;

impl FrmComboBoxDataset {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) -> Result<(), String> {
        let cidades = json!([
            { "codigo": 3550308, "nome": "São Paulo", "uf": "SP" },
            { "codigo": 3304557, "nome": "Rio de Janeiro", "uf": "RJ" },
            { "codigo": 3106200, "nome": "Belo Horizonte", "uf": "MG" },
        ]);
        data_set(ui, self.cdsCidades.id).load_json(&cidades).map_err(|e| e.message)?;
        // Os nomes na lista e os códigos em `values`, na mesma ordem.
        let cidades = view(ui, self.cdsCidades.id);
        let mut nomes = Vec::new();
        let mut codigos = Vec::new();
        for linha in 0..cidades.record_count() {
            nomes.push(cidades.text_at(linha, "nome").map_err(|e| e.message)?);
            codigos.push(cidades.text_at(linha, "codigo").map_err(|e| e.message)?);
        }
        self.cmbCidade.set_items(ui, &nomes);
        self.cmbCidade.set_values(ui, &codigos);
        Ok(())
    }

    /// Outra cidade escolhida: o `value` do combo é o código dela.
    pub fn cmb_cidade_change(&mut self, ui: &mut Ui, _sender: crate::generated::ComboBox, _value: String) -> Result<(), String> {
        let codigo: i64 = self.cmbCidade.value(ui).parse().map_err(|_| "Escolha uma cidade da lista.".to_string())?;
        let mut cidades = data_set(ui, self.cdsCidades.id);
        if !cidades.locate("codigo", codigo).map_err(|e| e.message)? {
            return Err(format!("A cidade {codigo} não está no cadastro."));
        }
        let texto = format!("{} — {}", cidades.text("nome").map_err(|e| e.message)?, cidades.text("uf").map_err(|e| e.message)?);
        self.lblEscolha.set_text(ui, texto);
        Ok(())
    }
}
```

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `key_fields` | Campos chave | texto | Campos-chave separados por `;` (identificam o registro no delta). |
| `apply_mode` | Modo de aplicar | um de: `cached`, `on_post` | Quando o delta vai para o backend: `cached` (acumula até o `apply_updates`) ou `on_post` (cada gravação ou exclusão envia na hora). |
| `read_only` | Somente leitura | lógico | Só leitura: os registros não podem ser incluídos, alterados nem excluídos. |
| `active` | Ativo | lógico | Aberto: os campos e os registros ficam disponíveis; desligar fecha. Ligado pela propriedade `active`, a abertura acontece no próximo acesso por `data_set(...)`. |
| `filter` | Filtro | texto | Expressão de filtro (`cidade = 'São Paulo' and limite > 1000`, ver `crate::expr`); vale com `filtered` ligado. |
| `filtered` | Filtrado | lógico | Aplica o `filter`: só os registros que passam nele aparecem (os outros continuam no delta). |
| `index_field_names` | Campos do índice | texto | Ordem dos registros: campos separados por `;`, com `desc` opcional (`cidade;limite desc`). |
| `indexes` | Índices | lista de `IndexDef` | Índices com nome: a lista de `INDEX_DEF_RECORD`(crate::INDEX_DEF_RECORD) em JSON, cada um com a ordem no formato de `index_field_names` (`[{"name": "porNome", "fields": "nome"}, {"name": "porValor", "fields": "valor desc;nome"}]`). |
| `index_name` | Nome do índice | texto | O índice de `indexes` em uso; vale no lugar de `index_field_names`. Ordenar por campos (`set_index`) volta a ser sem nome. |
| `params` | Parâmetros | lista de `FilterParam` | Valores dos parâmetros do filtro (`:minimo`): a lista de `FILTER_PARAM_RECORD`(crate::FILTER_PARAM_RECORD) em JSON (`[{"name": "minimo", "value": "100"}, {"name": "cidade", "value": "São Paulo"}]`; o texto que é número ou lógico vale como tal). Por código, `DataSet::set_param`(crate::DataSet::set_param) aceita qualquer valor. |
| `status_filter` | Filtro de situação | texto | Só os registros nestas situações: `unmodified;modified;inserted` (vazio = todos), como o `StatusFilter`. |
| `master_source` | Fonte mestre | componente | Master-detail: o `DataSource` do dataset mestre. |
| `master_fields` | Campos mestre | lista de `MasterField` | Master-detail: a lista de `MASTER_FIELD_RECORD`(crate::MASTER_FIELD_RECORD) em JSON, o campo daqui e o do mestre (sem `master_field`, o mesmo nome): `[{"field": "cliente_id", "master_field": "id"}]`. |
| `apply_separately` | Gravar à parte do mestre | lógico | Master-detail: as alterações deste detalhe vão à parte, no `apply_updates` dele. Desligado (o padrão), vão junto no delta do mestre, na ordem de gravar. |
| `record_total` | Total de registros | inteiro | Quantos registros a consulta tem no backend (0: não se sabe). Com os dados em partes, a barra de rolagem da grade usa este total. |
| `max_records` | Máximo de registros | inteiro | Limite de registros na memória (0: sem limite): a busca sob demanda para nele, e a grade avisa que mostra só os primeiros. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `partial_notice` | texto | O aviso de que ordenar, filtrar ou localizar valeu só para os registros carregados (há mais no backend e ninguém tratou o `on_server_query`); vazio: nada a avisar. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_master_change` | — | — |  |
| `after_scroll` | o registro atual mudou | — |  |
| `before_post` | o registro vai ser gravado: `Err` recusa, com a mensagem | — | sim (recusar com a exceção) |
| `after_post` | o registro foi gravado | — |  |
| `before_delete` | o registro vai ser apagado: `Err` recusa | — | sim (recusar com a exceção) |
| `on_state_change` | — | — |  |
| `on_apply_updates` | — | — | sim: `results` |
| `on_reconcile_error` | — | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |
| `on_fetch` | — | — |  |
| `on_server_query` | o dataset pede ao backend os registros (o filtro, a ordem e a página que a tela quer), em vez de filtrar na tela: o handler responde com as linhas (veja o guia [Gravar as alterações](../guias/gravar-alteracoes.md)) | — |  |

**Veja também:** [Gravar as alterações no banco](../guias/gravar-alteracoes.md)

## Em código

No form, o `ClientDataSet1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ClientDataSet", "name": "ClientDataSet1", "on_master_change": "client_data_set1_master_change" }
```

E o handler, um método do form (`self.ClientDataSet1` já é um `ClientDataSet`):

```rust
impl FrmPrincipal {
    pub fn client_data_set1_master_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let partial_notice = self.ClientDataSet1.partial_notice(ui);
        println!("partial_notice: {partial_notice}");
    }
}
```
