# Silo

![Silo](img/Silo.png)

Silo: o corpo com o funil embaixo e o nível do material (`value`, em %, ou entre `min` e `max` na unidade que for).

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `unit` | Unidade | texto | A unidade escrita depois do número (`%`, `t`). |
| `material` | Material | cor | A cor do material. |
| `decimals` | Casas decimais | inteiro | Casas decimais do número. |
| `decimal_point` | Ponto decimal | lógico | Escreve o número sempre com ponto; desligado, com o separador decimal do idioma do app. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | O nível do material, entre `min` e `max`. |
| `min` | Mínimo | número | O valor do silo vazio. |
| `max` | Máximo | número | O valor do silo cheio. |
| `alarm` | Alarme | lógico | Em alarme: o contorno vermelho pisca. |

## Em código

No form, o `Silo1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Silo", "name": "Silo1" }
```

E o handler, um método do form (`self.Silo1` já é um `Silo`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Silo1.value(ui);
        self.Silo1.set_value(ui, atual + 1.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o Silo

### `decimal_point`: o separador decimal

O valor no mostrador usa o separador decimal do idioma do app (a vírgula em pt-BR, o ponto em
inglês). Ligue o `decimal_point` para mostrar sempre com ponto, como em muitos painéis
industriais. Um valor que não é número (NaN, infinito) aparece como `--`.
