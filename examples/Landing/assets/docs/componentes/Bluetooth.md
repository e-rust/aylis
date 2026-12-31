# Bluetooth

Bluetooth: BLE e o clássico num componente só.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `service_filter` | Filtro de serviços | lista de textos (`["a", "b"]`) | A procura só acha os aparelhos com estes serviços (uuids, aceita a forma curta como `180D`); vazio: todos. |
| `name_filter` | Filtro de nome | texto | A procura só acha os aparelhos com este trecho no nome; vazio: todos. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `available` | lógico | O aparelho tem Bluetooth e ele está ligado. |
| `scanning` | lógico | A procura por aparelhos está ligada. |
| `devices` | lista de `BluetoothDevice` | Os aparelhos achados, em JSON (`BLUETOOTH_DEVICE`). |
| `connected` | lista de textos (`["a", "b"]`) | Os ids conectados. |
| `services` | lista de `GattCharacteristic` | As características do último aparelho conectado, em JSON (`GATT_CHARACTERISTIC`). |
| `last_device` | texto | O aparelho do último valor recebido. |
| `last_characteristic` | texto | A característica do último valor recebido. |
| `last_value` | texto | O último valor recebido, em hexadecimal (`0A1B`). |
| `last_text` | texto | O último valor recebido, como texto. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_found` | a busca achou um aparelho (o endereço, o nome e o sinal) | — |  |
| `on_connected` | a conexão abriu, com o aparelho | — |  |
| `on_disconnected` | a conexão caiu ou foi fechada, com o aparelho | — |  |
| `on_value` | chegou o valor de uma característica (lida, ou avisada pelo aparelho) | — |  |
| `on_written` | a gravação terminou | — |  |
| `on_received` | chegaram dados pela conexão serial | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Bluetooth1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Bluetooth", "name": "Bluetooth1", "on_found": "bluetooth1_found" }
```

E o handler, um método do form (`self.Bluetooth1` já é um `Bluetooth`):

```rust
impl FrmPrincipal {
    pub fn bluetooth1_found(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let available = self.Bluetooth1.available(ui);
        let scanning = self.Bluetooth1.scanning(ui);
        let last_device = self.Bluetooth1.last_device(ui);
        println!("available: {available}, scanning: {scanning}, last_device: {last_device}");
    }
}
```
