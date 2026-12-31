# WakeAppAction

Abre o app por cima da tela bloqueada e acende a tela, tocando, como uma chamada chegando: `execute(dados)` mostra a notificação de tela cheia com `title` e `text` (modelos: `{caller}` vira o valor da chave nos dados) e os botões (`buttons`, a lista de `{"id", "text"}` em JSON); os de `open_buttons` abrem o app (`*`: todos), os outros respondem sem abrir. Com a tela bloqueada ou apagada, o app abre direto no `form`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `form` | Form | nome de um form do projeto | O form que abre por cima da tela bloqueada (o nome dele); vazio: o form onde a ação está. |
| `title` | Título | texto | O título da notificação; `{chave}` vira o valor da chave nos dados. |
| `text` | Texto | texto | O texto da notificação; `{chave}` vira o valor da chave nos dados. |
| `buttons` | Botões | lista de `NotificationButton` | Os botões da notificação, em JSON (`NOTIFICATION_BUTTON`): `[{"id": "answer", "text": "Atender"}, {"id": "reject", "text": "Recusar"}]`. |
| `open_buttons` | Botões que abrem o app | lista de textos (`["a", "b"]`) | Os botões (pelo id) que abrem o app; `*`: todos. Os outros respondem sem abrir. |
| `ringtone` | Toque | um de: `default`, `notification`, `alarm`, `none` | O som enquanto espera a resposta: `default` (o toque de chamada), `notification`, `alarm` ou `none`. |
| `vibrate` | Vibrar | lógico | Vibra junto com o toque. |
| `timeout` | Tempo para sumir | número | Segundos até desistir (0: sem limite). |
| `call_style` | Estilo de chamada | lógico | Android 12+: a notificação no estilo de chamada, com os botões `answer` e `reject`/`decline` em destaque. |
| `turn_screen_on` | Acender a tela | lógico | Acende a tela ao disparar. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `data` | texto | Os dados com que a ação rodou por último, em JSON. |
| `running` | lógico | A ação espera a resposta (tocando). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_open` | o app abriu pela ação, com os dados | Ao abrir |  |
| `on_button` | um botão da notificação foi tocado, com o id dele | — |  |
| `on_timeout` | o `timeout` acabou sem resposta, com os dados | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `WakeAppAction1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "WakeAppAction", "name": "WakeAppAction1", "on_open": "wake_app_action1_open" }
```

E o handler, um método do form (`self.WakeAppAction1` já é um `WakeAppAction`):

```rust
impl FrmPrincipal {
    pub fn wake_app_action1_open(&mut self, _ui: &mut Ui, _sender: crate::generated::WakeAppAction, valor: String) {
        println!("{valor}");
    }
}
```
