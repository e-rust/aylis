# PushNotifications

Notificações push: com `active`, registra quando o form abre (pede a permissão de notificar onde é preciso) e o token deste aparelho chega no `on_token` (fica em `token`, com o serviço em `provider`): o app manda os dois ao servidor dele, que envia por ali. Uma mensagem com o app aberto chega no `on_message`; o toque na notificação (com o app aberto ou fechado), no `on_opened`. Os dois deixam `title`, `body`, `data` (os dados, um objeto JSON; `data_value("chave")` pega um) e `message_id`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Registrar quando o form abrir. |
| `show_in_foreground` | Mostrar com o app aberto | lógico | Com o app aberto, a mensagem com título também vira notificação do sistema. |
| `sender_id` | ID do remetente (FCM) | texto | Android (FCM): o número do remetente do projeto Firebase (`project_number` do `google-services.json`). |
| `project_id` | ID do projeto (FCM) | texto | Android (FCM): o id do projeto Firebase (`project_id` do `google-services.json`). |
| `app_id` | ID do aplicativo | texto | Android (FCM): o id do app no Firebase (`mobilesdk_app_id` do `google-services.json`). |
| `api_key` | Chave da API | texto | Android (FCM): a chave da API (`current_key` do `google-services.json`). |
| `vapid_key` | Chave VAPID (Web Push) | texto | Navegador (Web Push): a chave pública VAPID do servidor do app. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `token` | texto | O endereço deste aparelho no serviço de push, para mandar ao servidor do app; vazio antes do registro. |
| `call_token` | texto | iOS: o endereço deste aparelho para o push de chamada (VoIP), que é outro além do `token`; o servidor o usa só para as chamadas. Vazio sem um `PushTrigger` ligado a um `SystemCall` ou `WakeAppAction`. |
| `provider` | texto | O serviço de push daqui (`fcm`, `apns`, `webpush`, `wns` ou `unifiedpush`): o servidor precisa saber por onde enviar. |
| `available` | lógico | Há um serviço de push neste aparelho. |
| `registered` | lógico | O registro deu certo e o `token` vale. |
| `title` | texto | O título da última mensagem. |
| `body` | texto | O texto da última mensagem. |
| `data` | texto | Os dados da última mensagem, um objeto JSON. |
| `message_id` | texto | O id da última mensagem. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_token` | o aparelho foi registrado: o token para mandar ao servidor do app (com o `provider`) | — |  |
| `on_call_token` | o iPhone tem o endereço do push de chamada (outro, além do `token`), para mandar ao servidor do app; vazio: deixou de valer | Ao receber o endereço das chamadas |  |
| `on_message` | uma mensagem chegou com o app aberto, com os dados dela | — |  |
| `on_opened` | o usuário tocou na notificação da mensagem, com os dados dela | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `PushNotifications1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PushNotifications", "name": "PushNotifications1", "on_token": "push_notifications1_token" }
```

E o handler, um método do form (`self.PushNotifications1` já é um `PushNotifications`):

```rust
impl FrmPrincipal {
    pub fn push_notifications1_token(&mut self, _ui: &mut Ui, _sender: crate::generated::PushNotifications, valor: String) {
        println!("{valor}");
    }
}
```
