# ProgressCircle

![ProgressCircle](img/ProgressCircle.png)

Progresso redondo (o `v-progress-circular`): `value` de 0 a 100 com o número no meio (`show_value`), ou girando sem fim com `indeterminate`.

**Paleta:** Standard · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `indeterminate` | Sem progresso definido | lógico | Gira sem fim, sem valor (quando não se sabe quanto falta). |
| `thickness` | Espessura | número | A espessura do anel, em pontos. |
| `show_value` | Mostra o valor | lógico | Mostra o número no meio (com o controle de pelo menos 32 pontos). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `value` | Valor | número | O progresso, entre `min` e `max` (de fábrica, de 0 a 100). |
| `min` | Mínimo | número | O valor do anel vazio. |
| `max` | Máximo | número | O valor do anel cheio. |

## Em código

No form, o `ProgressCircle1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ProgressCircle", "name": "ProgressCircle1" }
```

E o handler, um método do form (`self.ProgressCircle1` já é um `ProgressCircle`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ProgressCircle1.value(ui);
        self.ProgressCircle1.set_value(ui, atual + 10.0);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o ProgressCircle

### `min` e `max`

Como no ProgressBar, o anel vai de `min` (vazio) a `max` (cheio), de fábrica de 0 a 100. O
número do meio é a porcentagem. O `value` gravado é guardado como foi pedido e cortado só na
leitura e na pintura: gravar o `value` antes do `max` dá o mesmo que depois.
