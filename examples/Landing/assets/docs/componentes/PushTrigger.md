# PushTrigger

Dispara uma ação quando chega uma mensagem do push que casa com o filtro.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | A regra vale; desligada, as mensagens passam sem disparar a ação. |
| `source` | Origem | componente | O `PushNotifications` de onde vêm as mensagens. |
| `filter` | Filtro | texto | As condições sobre os dados, separadas por `;` (`kind=call`, `kind!=chat`, `caller`: a chave existe); vazio aceita todas. |
| `action` | Ação | componente | O componente executado quando a mensagem casa (qualquer um com o método `execute(dados)`: o `WakeAppAction`, o `NotifyAction`, o `BackgroundService`, o `SystemCall` ou um do app). |
| `replace_default` | Substituir a notificação comum | lógico | A notificação comum da mensagem não aparece: a ação cuida dela. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `data` | texto | Os dados com que a ação rodou por último, em JSON. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_trigger` | uma mensagem casou com o filtro, com os dados dela | — |  |
| `on_error` | a ação falhou, ou a mensagem veio com dados que não são um objeto JSON | Ao falhar |  |

## Em código

No form, o `PushTrigger1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PushTrigger", "name": "PushTrigger1", "on_trigger": "push_trigger1_trigger" }
```

E o handler, um método do form (`self.PushTrigger1` já é um `PushTrigger`):

```rust
impl FrmPrincipal {
    pub fn push_trigger1_trigger(&mut self, _ui: &mut Ui, _sender: crate::generated::PushTrigger, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o PushTrigger

### A ação com o app fechado

No Android, a regra com um `WakeAppAction` ou um `NotifyAction` vale com o app fechado: o
próprio sistema executa a ação. Uma ação do app (outro componente com `execute(dados)`) roda só
com o app aberto, em todas as plataformas.
