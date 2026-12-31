# ComboBox

![ComboBox](img/ComboBox.png)

Lista suspensa: mostra a opção escolhida e abre a lista para trocar. Os itens vêm da lista `items`.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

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

## Exemplo: Aceitar um valor digitado fora da lista

Com `free_text`, o campo aceita o que o usuário digitar, e a pesquisa (`search`) ajuda a achar as opções que já existem. O `on_change` diz se o valor é uma opção ou uma categoria nova.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmComboBoxFreeText",
    "caption": "Categoria",
    "width": 400,
    "height": 180,
    "padding": 16,
    "children": [
      {
        "class": "ComboBox",
        "name": "cmbCategoria",
        "items": ["Alimentos", "Bebidas", "Limpeza", "Papelaria"],
        "label": "Categoria",
        "search": "always",
        "free_text": true,
        "on_change": "cmb_categoria_change",
        "height": 56,
        "align": "top"
      },
      {
        "class": "Label",
        "name": "lblCategoria",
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
use aylis::prelude::*;

use crate::generated::FrmComboBoxFreeText;

impl FrmComboBoxFreeText {
    pub fn cmb_categoria_change(&mut self, ui: &mut Ui, _sender: crate::generated::ComboBox, categoria: String) {
        let categoria = categoria.trim().to_string();
        let texto = if categoria.is_empty() {
            String::new()
        } else if self.cmbCategoria.items(ui).iter().any(|c| c.eq_ignore_ascii_case(&categoria)) {
            format!("Categoria: {categoria}")
        } else {
            format!("Categoria nova: {categoria} (será criada ao salvar)")
        };
        self.lblCategoria.set_text(ui, texto);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `arrow` | Seta | um de: `chevron`, `triangle` | O desenho da seta. |
| `label` | Rótulo | texto | O rótulo do campo (como o do `Edit`); vazio: sem rótulo. |
| `search_placeholder` | Convite da pesquisa | texto | O convite na linha da pesquisa vazia; vazio: "Digite para pesquisar" (traduzido). |
| `placeholder` | Texto de exemplo | texto | Texto apagado no campo vazio (com `free_text`). |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `sensitive` | Dado pessoal (LGPD: mascarado nas gravações) | lógico | Dado pessoal (LGPD): as gravações do `EventRecorder` mascaram o que é digitado aqui, a não ser com o `record_sensitive` dele ligado. Liga e desliga em tempo de execução. |
| `drop_down_count` | Linhas da lista aberta | inteiro | Quantas linhas a lista aberta mostra de uma vez (mínimo 1). Com mais opções, ela rola; sem lugar no form, mostra menos. |
| `clear_button` | Botão de limpar | lógico | O "×" que limpa a escolha, com uma opção escolhida. |
| `search` | Pesquisa na lista | um de: `auto`, `always`, `never` | Quando a lista aberta tem a linha da pesquisa. |
| `search_threshold` | Pesquisa a partir de | inteiro | Com `search` `auto`, a pesquisa liga com mais opções que isto. |
| `free_text` | Texto livre | lógico | O combo é um campo de texto com sugestões: o digitado vale mesmo sem ser opção. |
| `max_length` | Tamanho máximo | inteiro | Limite de caracteres do texto digitado (com `free_text`); 0 = sem limite. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | As opções da lista. |
| `values` | Valores | lista de textos (`["a", "b"]`) | O código de cada opção (`;`); vazio: o código é o próprio texto. |
| `item_index` | Item escolhido | inteiro | A opção escolhida, a partir de 0; -1: nenhuma. |
| `groups` | Grupos das opções | lista de textos (`["a", "b"]`) | O grupo de cada opção (`;`, na ordem de `items`): a lista mostra o nome do grupo, sem clique, antes da primeira opção dele (o `<optgroup>`). Vazio: sem grupos. |
| `disabled_items` | Opções desligadas | lista de textos (`["a", "b"]`) | As opções desligadas, pelos índices (`["2", "5"]`): aparecem fracas e não se escolhem. |

### Texto

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `h_align` | Alinhamento horizontal | um de: `leading`, `center`, `trailing`, `justify` | Alinhamento do texto escolhido. |
| `trimming` | Reticências | um de: `none`, `character`, `word` | Reticências quando o texto escolhido não couber. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `value` | texto | O código da opção escolhida (o texto, sem `values`); no `free_text` sem opção, o texto aceito. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ComboBox1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ComboBox", "name": "ComboBox1", "on_change": "combo_box1_change" }
```

E o handler, um método do form (`self.ComboBox1` já é um `ComboBox`):

```rust
impl FrmPrincipal {
    pub fn combo_box1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::ComboBox, valor: String) {
        println!("{valor}");
    }
}
```
