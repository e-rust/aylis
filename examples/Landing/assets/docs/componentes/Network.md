# Network

A rede: `connected`, `kind` (`wifi`, `cellular`, `ethernet`, `other` ou `none`) e `state` (`none`, `local`: sem internet, `internet`). Onde o sistema avisa as mudanças (no Windows), lê uma vez e depois só quando ele avisa, sem conferir de tempos em tempos; nos outros, confere a cada `interval`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interval` | Intervalo | número | De quanto em quanto tempo confere a rede, em segundos (onde o sistema não avisa). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `connected` | lógico | Há uma rede ligada. |
| `kind` | um de: `none`, `wifi`, `cellular`, `ethernet`, `other` | O tipo da rede. |
| `state` | um de: `none`, `local`, `internet` | `none`, `local` (rede sem internet) ou `internet`. |
| `available` | lógico | O aparelho tem o sensor e ele está medindo; falso, os valores ficam em zero. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | a rede mudou: conectou, caiu ou trocou de tipo | — |  |

## Em código

No form, o `Network1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Network", "name": "Network1", "on_change": "network1_change" }
```

E o handler, um método do form (`self.Network1` já é um `Network`):

```rust
impl FrmPrincipal {
    pub fn network1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let connected = self.Network1.connected(ui);
        let available = self.Network1.available(ui);
        println!("connected: {connected}, available: {available}");
    }
}
```

## Mais sobre o Network

### O tipo da conexão

O `kind` é um enum (`NetworkKind`): `none`, `wifi`, `cellular`, `ethernet` ou `other`. No acesso
tipado, compare com o valor, não com o texto:

```rust
if self.rede.kind(ui) == NetworkKind::Cellular {
    // na rede do celular: baixar só o essencial
}
```
