# FlowMeter

![FlowMeter](img/FlowMeter.png)

Medidor de vazão: a turbina girando na velocidade da vazão e o valor.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `unit` | Unidade | texto | A unidade escrita depois do número (`m³/h`, `L/min`). |
| `decimals` | Casas decimais | inteiro | Casas decimais do número. |
| `decimal_point` | Ponto decimal | lógico | Escreve o número sempre com ponto; desligado, com o separador decimal do idioma do app. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | A vazão mostrada; a turbina gira mais rápido quanto mais perto de `max` (0: parada). |
| `min` | Mínimo | número | O começo da escala: até ele a turbina fica parada (abaixo de zero, só o fluxo para a frente a move). |
| `max` | Máximo | número | A vazão da velocidade máxima da turbina. |
| `running` | Ligado | lógico | Ligado: a turbina gira (verde); desligado, para (cinza). |
| `alarm` | Alarme | lógico | Em alarme: a turbina fica vermelha e o contorno pisca. |

## Em código

No form, o `FlowMeter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FlowMeter", "name": "FlowMeter1" }
```

E o handler, um método do form (`self.FlowMeter1` já é um `FlowMeter`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.FlowMeter1.value(ui);
        self.FlowMeter1.set_value(ui, atual + 1.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o FlowMeter

### `decimal_point`: o separador decimal

O valor no mostrador usa o separador decimal do idioma do app (a vírgula em pt-BR, o ponto em
inglês). Ligue o `decimal_point` para mostrar sempre com ponto, como em muitos painéis
industriais. Um valor que não é número (NaN, infinito) aparece como `--`.
