# Pagination

![Pagination](img/Pagination.png)

Paginação (o `v-pagination`): `page` de 1 a `length`, com no máximo `total_visible` botões (o resto vira "…"; abaixo de 5, valem 5: a primeira, a última, a atual e as duas reticências). `on_change` com a página nova. ←/→ andam uma página, Home/End vão à primeira e à última.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar uma lista grande página por página

O `length` é o número de páginas, e o `on_change` chega com a página escolhida (a partir de 1); a lista mostra só os itens dela.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmPaginationPages",
    "caption": "Clientes",
    "on_show": "form_show",
    "width": 400,
    "height": 380,
    "padding": 16,
    "children": [
      {
        "class": "Pagination",
        "name": "pagClientes",
        "length": 1,
        "on_change": "pag_clientes_change",
        "height": 40,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "ListBox",
        "name": "lstClientes",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmPaginationPages;

/// Quantos clientes por página.
const POR_PAGINA: usize = 10;

/// O estado do form: todos os clientes (num app, viriam do backend página por página).
#[derive(Default)]
pub struct Data {
    clientes: Vec<String>,
}

impl FrmPaginationPages {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.data.clientes = (1..=95).map(|n| format!("Cliente {n:03}")).collect();
        self.pagClientes.set_length(ui, self.data.clientes.len().div_ceil(POR_PAGINA) as i64);
        self.mostrar(ui, 1);
    }

    pub fn pag_clientes_change(&mut self, ui: &mut Ui, _sender: crate::generated::Pagination, pagina: i64) {
        self.mostrar(ui, pagina);
    }

    fn mostrar(&mut self, ui: &mut Ui, pagina: i64) {
        let inicio = (pagina.max(1) as usize - 1) * POR_PAGINA;
        let fim = (inicio + POR_PAGINA).min(self.data.clientes.len());
        self.lstClientes.set_items(ui, &self.data.clientes[inicio.min(fim)..fim]);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `total_visible` | Páginas visíveis | inteiro | Quantos botões de página aparecem no máximo (no mínimo 5); o resto vira "…". |
| `hover_highlight` | Destacar sob o mouse | lógico | Destaca o botão sob o mouse. Desligado (o padrão), só o cursor muda. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `page` | Página | inteiro | A página atual, de 1 a `length`. |
| `length` | Comprimento | inteiro | Quantas páginas há. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Pagination1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Pagination", "name": "Pagination1", "on_change": "pagination1_change" }
```

E o handler, um método do form (`self.Pagination1` já é um `Pagination`):

```rust
impl FrmPrincipal {
    pub fn pagination1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::Pagination, valor: i64) {
        println!("{valor}");
    }
}
```
