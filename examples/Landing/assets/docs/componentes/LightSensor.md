# LightSensor

O sensor de luz ambiente: `lux`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Lê a luz ambiente; desligado, para. |
| `interval` | Intervalo | número | De quanto em quanto tempo lê, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `lux` | número | A luz do ambiente, em lux. |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | a luz do ambiente mudou, ou o `available` mudou | — |  |

## Em código

No form, o `LightSensor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "LightSensor", "name": "LightSensor1", "on_change": "light_sensor1_change" }
```

E o handler, um método do form (`self.LightSensor1` já é um `LightSensor`):

```rust
impl FrmPrincipal {
    pub fn light_sensor1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let lux = self.LightSensor1.lux(ui);
        let available = self.LightSensor1.available(ui);
        println!("lux: {lux}, available: {available}");
    }
}
```
