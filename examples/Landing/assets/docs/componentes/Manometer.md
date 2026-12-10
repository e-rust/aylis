# Manometer

![Manometer](img/Manometer.png)

Manômetro: o mostrador redondo com o ponteiro, as marcas e a faixa de alarme.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `unit` | Unidade | texto | A unidade escrita depois do número (`bar`, `psi`). |
| `decimals` | Casas decimais | inteiro | Casas decimais do número. |
| `decimal_point` | Ponto decimal | lógico | Escreve o número sempre com ponto; desligado, com o separador decimal do idioma do app. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | A pressão mostrada pelo ponteiro (fica no começo ou no fim da escala fora de `min`..`max`). |
| `min` | Mínimo | número | O começo da escala. |
| `max` | Máximo | número | O fim da escala. |
| `alarm_above` | Alarme acima de | número | A partir daqui o arco fica vermelho (0 = sem faixa). |
| `alarm` | Alarme | lógico | Em alarme: o contorno vermelho pisca. |

## Em código

No form, o `Manometer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Manometer", "name": "Manometer1" }
```

E o handler, um método do form (`self.Manometer1` já é um `Manometer`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Manometer1.value(ui);
        self.Manometer1.set_value(ui, atual + 10.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o Manometer

### `decimal_point`: o separador decimal

O valor no mostrador usa o separador decimal do idioma do app (a vírgula em pt-BR, o ponto em
inglês). Ligue o `decimal_point` para mostrar sempre com ponto, como em muitos painéis
industriais. Um valor que não é número (NaN, infinito) aparece como `--`.
