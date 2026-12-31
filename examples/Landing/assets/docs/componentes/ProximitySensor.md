# ProximitySensor

O sensor de proximidade (o rosto encostado no telefone): `near` e `distance` (cm).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Lê o sensor de proximidade; desligado, para. |
| `interval` | Intervalo | número | De quanto em quanto tempo lê, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `near` | lógico | Algo está perto da tela (o rosto, numa ligação). |
| `distance` | número | A distância até o que está na frente, em centímetros (muitos aparelhos só dizem perto ou longe). |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | algo chegou perto do aparelho ou se afastou, ou o `available` mudou | — |  |

## Em código

No form, o `ProximitySensor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ProximitySensor", "name": "ProximitySensor1", "on_change": "proximity_sensor1_change" }
```

E o handler, um método do form (`self.ProximitySensor1` já é um `ProximitySensor`):

```rust
impl FrmPrincipal {
    pub fn proximity_sensor1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let near = self.ProximitySensor1.near(ui);
        let distance = self.ProximitySensor1.distance(ui);
        let available = self.ProximitySensor1.available(ui);
        println!("near: {near}, distance: {distance}, available: {available}");
    }
}
```
