# MotionSensor

O acelerômetro (com a gravidade), em m/s²: `x`, `y` e `z`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Lê o acelerômetro; desligado, para. |
| `interval` | Intervalo | número | De quanto em quanto tempo lê, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `x` | número | A aceleração no eixo da largura do aparelho, em m/s². |
| `y` | número | A aceleração no eixo da altura do aparelho, em m/s². |
| `z` | número | A aceleração no eixo que sai da tela, em m/s². |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | chegou uma medida nova do acelerômetro, ou o `available` mudou | — |  |

## Em código

No form, o `MotionSensor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MotionSensor", "name": "MotionSensor1", "on_change": "motion_sensor1_change" }
```

E o handler, um método do form (`self.MotionSensor1` já é um `MotionSensor`):

```rust
impl FrmPrincipal {
    pub fn motion_sensor1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let x = self.MotionSensor1.x(ui);
        let y = self.MotionSensor1.y(ui);
        let z = self.MotionSensor1.z(ui);
        println!("x: {x}, y: {y}, z: {z}");
    }
}
```
