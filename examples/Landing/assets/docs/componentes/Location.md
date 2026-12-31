# Location

A localização (GPS, rede): latitude, longitude, precisão (m), altitude e velocidade (m/s). Liga com `active`; a primeira vez pede a permissão (no Android, declare `location` no `Permissions` ou ela é declarada pela publicação ao achar este componente).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Mede a localização (a primeira vez pede a permissão); desligado, para. |
| `interval` | Intervalo | número | De quanto em quanto tempo mede, em segundos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `latitude` | número | A latitude da última medida, em graus (sul negativo). |
| `longitude` | número | A longitude da última medida, em graus (oeste negativo). |
| `accuracy` | número | A precisão da última medida, em metros (o raio em volta do ponto). |
| `altitude` | número | A altitude da última medida, em metros. |
| `speed` | número | A velocidade na última medida, em metros por segundo. |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |
| `permission` | um de: `granted`, `denied`, `prompt`, `unavailable` | A situação da permissão, lida a cada medida (com `active`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | chegou uma medida nova, ou o `available` mudou (a permissão negada, o GPS desligado) | — |  |
| `on_permission_change` | a situação da permissão mudou (`permission`): o usuário respondeu, ou a trocou nas configurações | Ao mudar a permissão |  |

## Em código

No form, o `Location1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Location", "name": "Location1", "on_change": "location1_change" }
```

E o handler, um método do form (`self.Location1` já é um `Location`):

```rust
impl FrmPrincipal {
    pub fn location1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let latitude = self.Location1.latitude(ui);
        let longitude = self.Location1.longitude(ui);
        let accuracy = self.Location1.accuracy(ui);
        println!("latitude: {latitude}, longitude: {longitude}, accuracy: {accuracy}");
    }
}
```

## Mais sobre o Location

### Permissão negada

Quando a localização deixa de medir (a permissão negada nas configurações, o GPS desligado), o
`available` fica falso e o `on_change` dispara: confira o `available` no evento antes de usar a
latitude.
