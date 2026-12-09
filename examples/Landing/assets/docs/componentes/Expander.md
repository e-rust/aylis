# Expander

![Expander](img/Expander.png)

Seção que abre e fecha: clique no cabeçalho (ou Espaço/Enter). Fechada, fica só com o cabeçalho; `on_change` traz `expanded`.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Mostrar no título quantos filtros estão ligados

O `on_change` chega com `expanded`. Fechado, o título conta os filtros marcados lá dentro, para o usuário saber que eles continuam valendo.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmExpanderFilters",
    "caption": "Busca",
    "width": 420,
    "height": 300,
    "padding": 16,
    "children": [
      {
        "class": "Expander",
        "name": "expFiltros",
        "caption": "Filtros",
        "on_change": "exp_filtros_change",
        "height": 140,
        "align": "top",
        "children": [
          {
            "class": "CheckBox",
            "name": "chkEmEstoque",
            "text": "Só em estoque",
            "height": 32,
            "align": "top"
          },
          {
            "class": "CheckBox",
            "name": "chkPromocao",
            "text": "Em promoção",
            "height": 32,
            "align": "top"
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmExpanderFilters;

impl FrmExpanderFilters {
    pub fn exp_filtros_change(&mut self, ui: &mut Ui, _sender: crate::generated::Expander, aberto: bool) {
        let ligados = [self.chkEmEstoque.checked(ui), self.chkPromocao.checked(ui)].iter().filter(|&&l| l).count();
        let titulo = if aberto || ligados == 0 { "Filtros".to_string() } else { format!("Filtros ({ligados})") };
        self.expFiltros.set_caption(ui, titulo);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `caption` | Título | texto | O título no cabeçalho. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `expanded` | Aberto | lógico | Aberta; fechada, fica só o cabeçalho. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Expander1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Expander", "name": "Expander1", "on_change": "expander1_change" }
```

E o handler, um método do form (`self.Expander1` já é um `Expander`):

```rust
impl FrmPrincipal {
    pub fn expander1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Expander1.caption(ui);
        self.Expander1.set_caption(ui, format!("{atual}!"));
    }
}
```
