# Battery

A bateria: `level` (0 a 100) e `charging`. Sempre medindo (a cada `interval`, 5 s).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interval` | Intervalo | número | De quanto em quanto tempo lê a bateria, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `level` | número | A carga, de 0 a 100. |
| `charging` | lógico | Está na tomada, carregando. |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | a carga (`level`) ou o `charging` mudou | — |  |

## Em código

No form, o `Battery1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Battery", "name": "Battery1", "on_change": "battery1_change" }
```

E o handler, um método do form (`self.Battery1` já é um `Battery`):

```rust
impl FrmPrincipal {
    pub fn battery1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let level = self.Battery1.level(ui);
        let charging = self.Battery1.charging(ui);
        let available = self.Battery1.available(ui);
        println!("level: {level}, charging: {charging}, available: {available}");
    }
}
```
