# Timer

Dispara on_timer a cada intervalo.

**Paleta:** System · **componente não visual**

## Exemplo: Salvar o rascunho quando o usuário para de digitar

Cada tecla reinicia um `Timer` de uma vez só (`one_shot`): o `on_timer` só chega dois segundos depois da última, e aí o rascunho é guardado.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTimerAutosave",
    "caption": "Rascunho",
    "width": 420,
    "height": 280,
    "padding": 16,
    "children": [
      {
        "class": "Timer",
        "name": "tmrSalvar",
        "interval": 2000,
        "enabled": false,
        "one_shot": true,
        "on_timer": "tmr_salvar_timer"
      },
      {
        "class": "Label",
        "name": "lblRascunho",
        "text": "Nada a salvar",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Memo",
        "name": "mmoTexto",
        "placeholder": "Escreva aqui",
        "on_change": "mmo_texto_change",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmTimerAutosave;

/// O estado do form: o último rascunho guardado.
#[derive(Default)]
pub struct Data {
    pub rascunho: String,
}

impl FrmTimerAutosave {
    pub fn mmo_texto_change(&mut self, ui: &mut Ui, _sender: crate::generated::Memo, _texto: String) -> Result<(), String> {
        self.lblRascunho.set_text(ui, "Editando…");
        self.tmrSalvar.set_enabled(ui, true);
        // Conta de novo a partir desta tecla.
        self.tmrSalvar.restart(ui)
    }

    pub fn tmr_salvar_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        self.data.rascunho = self.mmoTexto.text(ui);
        self.lblRascunho.set_text(ui, format!("Rascunho salvo ({} caracteres)", self.data.rascunho.chars().count()));
    }
}
```

## Exemplo: Andar uma barra de progresso e parar no fim

O botão liga o `Timer`; cada `on_timer` avança a barra e, no fim, desliga o timer (parado, ele não gasta nada) e devolve o botão.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmTimerProgress",
    "caption": "Cópia",
    "width": 400,
    "height": 200,
    "padding": 16,
    "children": [
      {
        "class": "Timer",
        "name": "tmrCopia",
        "interval": 200,
        "enabled": false,
        "on_timer": "tmr_copia_timer"
      },
      {
        "class": "Button",
        "name": "btnCopiar",
        "text": "Copiar os arquivos",
        "height": 40,
        "align": "top",
        "on_click": "btn_copiar_click"
      },
      {
        "class": "ProgressBar",
        "name": "pbCopia",
        "height": 12,
        "align": "top",
        "margins": [0, 12, 0, 0]
      },
      {
        "class": "Label",
        "name": "lblCopia",
        "height": 28,
        "align": "top",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmTimerProgress;

impl FrmTimerProgress {
    pub fn btn_copiar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.pbCopia.set_value(ui, 0.0);
        self.lblCopia.set_text(ui, "Copiando…");
        self.btnCopiar.set_enabled(ui, false);
        self.tmrCopia.set_enabled(ui, true);
    }

    pub fn tmr_copia_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        let feito = (self.pbCopia.value(ui) + 10.0).min(100.0);
        self.pbCopia.set_value(ui, feito);
        if feito >= 100.0 {
            self.tmrCopia.set_enabled(ui, false);
            self.lblCopia.set_text(ui, "Cópia concluída");
            self.btnCopiar.set_enabled(ui, true);
        }
    }
}
```

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interval` | Intervalo | duração (ms) | O intervalo entre os disparos do `on_timer`, em milissegundos. |
| `enabled` | Habilitado | lógico | Contando; desligado, parado e sem gastar nada. |
| `precision` | Precisão | um de: `normal`, `high`, `exact` | Quanto o disparo pode atrasar: `normal` (o relógio do sistema, ~15,6 ms no Windows), `high` (~1 ms) ou `exact` (abaixo de 0,1 ms, gastando CPU no fim da espera). |
| `background` | Fundo | lógico | Conta numa thread própria, sem depender do laço da tela estar livre; o `on_timer` continua chegando na tela. |
| `one_shot` | Disparo único | lógico | Dispara uma vez e se desliga (`enabled` volta a `false`); ligar de novo conta outra vez. |
| `run_hidden` | Rodar escondido | lógico | Continua disparando com o form fechado (um relógio de fundo, uma sincronização). Desligado (o padrão), o timer para quando o form fecha e volta a contar quando ele abre de novo. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `drift` | número | Quanto o último disparo atrasou, em milissegundos. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_timer` | a cada `interval` ms, com `enabled` | — |  |

## Em código

No form, o `Timer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Timer", "name": "Timer1", "on_timer": "timer1_timer" }
```

E o handler, um método do form (`self.Timer1` já é um `Timer`):

```rust
impl FrmPrincipal {
    pub fn timer1_timer(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let drift = self.Timer1.drift(ui);
        println!("drift: {drift}");
    }
}
```
