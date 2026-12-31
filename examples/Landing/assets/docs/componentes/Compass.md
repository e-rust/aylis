# Compass

A bússola: `heading` em graus (0 = norte, 90 = leste).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Lê a bússola; desligado, para. |
| `interval` | Intervalo | número | De quanto em quanto tempo lê, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `heading` | número | Sempre em 0..360 (a plataforma pode mandar 370 ou -10). |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o rumo mudou, ou o `available` mudou | — |  |

## Em código

No form, o `Compass1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Compass", "name": "Compass1", "on_change": "compass1_change" }
```

E o handler, um método do form (`self.Compass1` já é um `Compass`):

```rust
impl FrmPrincipal {
    pub fn compass1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let heading = self.Compass1.heading(ui);
        let available = self.Compass1.available(ui);
        println!("heading: {heading}, available: {available}");
    }
}
```
