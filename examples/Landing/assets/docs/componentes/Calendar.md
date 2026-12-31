# Calendar

![Calendar](img/Calendar.png)

Calendário de um mês: clique num dia escolhe; ‹ › e a roda trocam o mês. Pelo teclado, as setas andam o destaque pelos dias, PageUp/PageDown pelos meses, Home/End vão ao começo e ao fim da semana e Ctrl+Home a hoje; só Enter ou Espaço escolhem (e disparam `on_change`). No modo mês, as setas andam pelos meses e PageUp/PageDown pelos anos. `on_change` traz a data ISO.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Escolher o dia da entrega, sem fim de semana

O `on_change` chega com o período escolhido (`DateRange`; sem `range`, o fim é vazio). O fim de semana não tem entrega: o aviso diz isso e a data não é aceita.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmCalendarDelivery",
    "caption": "Entrega",
    "width": 360,
    "height": 400,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblEntrega",
        "text": "Escolha o dia da entrega",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Calendar",
        "name": "calEntrega",
        "on_change": "cal_entrega_change",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmCalendarDelivery;

/// O estado do form: o dia de entrega aceito.
#[derive(Default)]
pub struct Data {
    pub entrega: Option<Date>,
}

/// O dia da semana (0 = domingo): 1970-01-01, o dia 0, foi uma quinta.
fn dia_da_semana(data: Date) -> i64 {
    (data.to_days() + 4).rem_euclid(7)
}

impl FrmCalendarDelivery {
    pub fn cal_entrega_change(&mut self, ui: &mut Ui, _sender: crate::generated::Calendar, escolha: DateRange) {
        let Some(dia) = escolha.start else { return };
        const DIAS: [&str; 7] = ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];
        let semana = dia_da_semana(dia);
        if semana == 0 || semana == 6 {
            self.data.entrega = None;
            self.lblEntrega.set_text(ui, "Não entregamos aos sábados e domingos.");
            return;
        }
        self.data.entrega = Some(dia);
        self.lblEntrega.set_text(ui, format!("Entrega na {}, {:02}/{:02}", DIAS[semana as usize], dia.day(), dia.month()));
    }
}
```

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `range` | Intervalo de datas | lógico | Intervalo (o `v-date-picker` com `multiple="range"`): o 1º clique é `date`, o 2º `end_date`; `on_change` recebe `início;fim`. |
| `month_mode` | Escolhendo o mês | lógico | Escolhe o mês (o `v-month-picker`): `date` fica no dia 1. |
| `min` | Mínimo | data (ISO, `2026-10-24`) | O primeiro dia que se escolhe (ISO); os de antes ficam apagados. Vazio = sem limite. |
| `max` | Máximo | data (ISO, `2026-10-24`) | O último dia que se escolhe (ISO); os de depois ficam apagados. Vazio = sem limite. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `date` | Data | data (ISO, `2026-10-24`) | Data escolhida (ISO, `2026-10-24`); vazia = nenhuma. |
| `end_date` | Data final | data (ISO, `2026-10-24`) | O fim do intervalo, com `range` (ISO); vazia = só o início escolhido. |
| `events` | Eventos | lista de textos (`["a", "b"]`) | Dias com eventos (ISO): ganham um ponto embaixo do número. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `Calendar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Calendar", "name": "Calendar1", "on_change": "calendar1_change" }
```

E o handler, um método do form (`self.Calendar1` já é um `Calendar`):

```rust
impl FrmPrincipal {
    pub fn calendar1_change(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Calendar1: on_change");
    }
}
```
