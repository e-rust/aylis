# Notificações push (`PushNotifications`)

O componente `PushNotifications` (categoria "Device") registra o aparelho no serviço de push
do sistema e entrega ao app o que o servidor dele mandar. É não visual, como o `Timer`.

## No form

| Propriedade | Para quê |
|---|---|
| `active` | registra sozinho quando o form abre (padrão: ligado) |
| `show_in_foreground` | com o app aberto, a mensagem com título também aparece como notificação do sistema (padrão: ligado); sem isso, só o `on_message` |
| `sender_id`, `project_id`, `app_id`, `api_key` | o Firebase, para o Android (do `google-services.json`: `project_info.project_number`, `project_info.project_id`, `client[].client_info.mobilesdk_app_id`, `client[].api_key[].current_key`) |
| `vapid_key` | a chave pública VAPID do servidor, para o navegador |

Somente leitura: `token`, `provider` (`fcm`, `apns`, `webpush`, `wns`, `unifiedpush`),
`available`, `registered` e, da última mensagem, `title`, `body`, `data` (objeto JSON) e
`message_id`.

| Evento | Quando |
|---|---|
| `on_token` | o registro deu certo (ou o token mudou): mande `token` e `provider` ao seu servidor |
| `on_message` | uma mensagem chegou com o app aberto (o texto do evento são os dados) |
| `on_opened` | o usuário tocou na notificação, com o app aberto ou abrindo por ela |
| `on_error` | o registro falhou (o texto diz por quê) |

Métodos: `register()`, `unregister()` e `data_value("chave")` (um valor dos dados).

```rust
// rust/src/forms/principal.rs (o componente se chama `push` no form)
impl FrmPrincipal {
    pub fn push_token(&mut self, ui: &mut Ui, sender: crate::generated::PushNotifications, value: String) {
        // Mande ao servidor: ele envia para este aparelho por aqui.
        api::save_device(&value, &sender.provider(ui));
    }

    pub fn push_opened(&mut self, ui: &mut Ui, _sender: crate::generated::PushNotifications, _value: String) {
        if let Ok(order) = self.push.data_value(ui, "order") {
            self.open_order(ui, &order);
        }
    }
}
```

## Cada plataforma

| Plataforma | Serviço | O que precisa | Com o app fechado |
|---|---|---|---|
| Android | FCM | Google Play Services no aparelho; o projeto no Firebase com o app Android (o pacote e o SHA-1 da chave de assinatura) | a notificação aparece; o toque abre o app (`on_opened`) |
| iOS | APNs | a capacidade Push Notifications no App ID e o certificado do desenvolvedor (a publicação põe `aps-environment` e o `remote-notification`) | o sistema mostra; o toque abre o app |
| macOS | APNs | o app assinado com o direito `com.apple.developer.aps-environment` | o sistema mostra |
| Navegador | Web Push (VAPID) | a página publicada (`aylis-tool publish --target web`, com o `sw.js`) servida em https | o service worker mostra; o toque abre a página |
| Windows | WNS | o app empacotado em MSIX (sem a identidade de pacote o Windows recusa o canal) | as toasts do WNS aparecem; as raw só com o app aberto |
| Linux | UnifiedPush | um distribuidor instalado (ntfy, KUnifiedPush, NextPush...) | só com o app aberto |

No Android o Aylis não usa o SDK do Firebase (o build do Aylis não passa pelo Gradle): faz o
que o SDK faz, a instalação no Firebase Installations e o pedido do token ao Play Services.
O app publicado ganha o receiver das mensagens e as permissões sozinho, quando um form tem o
componente.

**A troca do token.** O `on_token` chega a cada `register` (com `active`, a cada abertura do
app) e também quando o Play Services troca o token sozinho (os dados do Play Services
apagados, o aparelho restaurado de um backup): o receiver do push recebe o token novo (ou o
aviso de que o anterior deixou de valer, e pede outro com a configuração do último
`register`), mesmo com o app fechado, e guarda; o `on_token` chega quando o app abre. Mande o
token ao servidor a cada `on_token`: é a garantia de que ele não fica com um antigo.

## Regras e ações: montar um fluxo (um app de chamadas, um alarme)

Três peças a mais, cada uma com os seus eventos; quem liga uma à outra é o app.

| Componente | O que faz |
|---|---|
| `PushTrigger` | olha as mensagens de um `PushNotifications` (`source`) e, quando os dados casam com o `filter`, executa a `action` |
| `WakeAppAction` | abre o app por cima da tela bloqueada e acende a tela, tocando, como uma chamada chegando |
| `NotifyAction` | uma notificação montada com os dados (título, texto, imagem, canal, prioridade, botões) |

**`PushTrigger`**: `filter` são condições sobre os dados separadas por `;` (`kind=call`,
`kind!=chat`, `caller` = a chave existe e não é vazia; vazio aceita tudo). Os dados incluem
também `title`, `body` e `message_id` da mensagem. `action` é qualquer componente com o
método `execute(dados)`. `replace_default` (padrão: ligado) não deixa aparecer a notificação
comum da mensagem; `active` (padrão: ligado) desliga a regra. Eventos: `on_trigger` (os
dados) e `on_error`. Método: `matches(dados)` diz se uma mensagem casaria com o `filter`.

Com `action` = um `BackgroundService`, a regra liga o serviço em segundo plano (com os tipos e
o texto dele) e a lógica sem tela do app: no Android, também com o app fechado. É como o push
acorda uma conexão própria que o fabricante matou (veja [segundo-plano.md](segundo-plano.md)).

**`WakeAppAction`**: `form` (o form que abre; vazio, o do componente), `title` e `text`
(modelos: `{caller}` vira o valor da chave nos dados; `{{` e `}}` são as chaves), `buttons`
(`[{"id": "answer", "text": "Atender"}, {"id": "reject", "text": "Recusar"}]`), `open_buttons`
(os que abrem o app; `*`, todos; os outros
respondem sem abrir), `ringtone` (`default`, `notification`, `alarm`, `none`), `vibrate`,
`timeout` (segundos sem resposta; 0, sem limite), `call_style` (o estilo de chamada do
Android 12+, com os botões `answer` e `reject`/`decline`) e `turn_screen_on`. Eventos:
`on_open` (o app abriu pela ação), `on_button` (o id do botão) e `on_timeout`. Métodos:
`execute(dados)` e `stop()`, que para o toque, tira a notificação e deixa de mostrar o app por
cima do bloqueio (chame ao atender ou ao encerrar). `running` diz se está tocando.

**`NotifyAction`**: `title`, `text`, `image` (modelos; a imagem é um asset, um arquivo ou, no
Android, um endereço `https`), `channel`, `channel_name`, `priority`, `buttons` e
`open_buttons` (padrão `*`). Eventos: `on_click` e `on_button`. Métodos: `execute(dados)` e
`stop()`.

A conversa (um app de mensagens), no `NotifyAction`:
- **Responder na notificação:** um botão com `"reply": true` (e a dica em `"hint"`) abre um campo
  de texto na própria notificação; o que o usuário escreve chega no `on_reply`
  (`NotificationReply`: o `button`, o `text` e os `data` da notificação), sem abrir o app e
  também com o app fechado (fica guardado até o app rodar, como o `on_button`). O botão de
  resposta nunca abre o app. "Marcar como lida" é um botão comum fora do `open_buttons`.
- **O estilo de conversa:** `messages` é a lista `[{"sender": "{caller}", "text": "{body}",
  "time": 0}]` (`sender` vazio: o próprio usuário; `time` em milissegundos desde 1970, 0: agora;
  `sender` e `text` são modelos). `user_name` é o nome do usuário (vazio: "Você") e
  `conversation_title`, o título da conversa em grupo (vazio: a conversa com uma pessoa).
  Respondida, a notificação volta com a resposta como mensagem do usuário, sem tocar de novo.
- **A seção de conversas (Android 11+):** `shortcut_id` (um modelo: `chat-{chat_id}`) publica um
  atalho de longa duração com a pessoa, ligado à notificação; o toque nele abre o app com o
  `on_click` e os dados. `remove_shortcut(id)` tira o atalho quando a conversa acaba.

Nas outras plataformas, as mensagens viram o texto da notificação (`quem: texto`, as últimas
cinco), o título da conversa vira o título, o botão de resposta é um botão comum (`on_button`)
e não há atalho.

Um app de chamadas, por exemplo: `push1` (`PushNotifications`) → `regraChamada`
(`PushTrigger`, `source = push1`, `filter = kind=call`, `action = tocar`) → `tocar`
(`WakeAppAction`, `form = frmChamada`, `title = {caller}`, `text = Chamada de voz`,
`buttons = [{"id": "answer", "text": "Atender"}, {"id": "reject", "text": "Recusar"}]`,
`call_style`). O servidor manda uma mensagem só de
dados, com prioridade alta:

```json
{ "message": { "token": "...", "android": { "priority": "high" },
  "data": { "kind": "call", "caller": "Ana", "call_id": "77" } } }
```

No `on_button` do `tocar`, `answer` liga a mídia do app e chama `stop()`; `reject` avisa o
servidor. O `on_timeout` registra a chamada perdida.

| Plataforma | Com o app fechado | Com o app aberto |
|---|---|---|
| Android | as regras ficam gravadas no aparelho e o próprio Android executa a ação: o app abre por cima do bloqueio (notificação de tela cheia) e toca até a resposta; os eventos chegam quando o app roda | igual |
| iOS | só o `SystemCall` e o `WakeAppAction`, pelo push de chamada (veja abaixo): a tela de chamada do sistema, por cima do bloqueio; o resto, a notificação comum | o push de chamada, igual; a mensagem comum, como nas outras |
| Outras | a notificação comum do sistema | o `PushTrigger` casa a mensagem; o `WakeAppAction` mostra o form, traz a janela para a frente e avisa por uma notificação; no Windows, no Linux e no macOS (com o `aylis-media`), toca o `ringtone` em repetição até o `stop()` ou o `timeout` (o toque do sistema; sem ele, um sintetizado); o `NotifyAction` usa a notificação do sistema |

No Android 14, a Play Store só deixa um app usar a tela cheia (`USE_FULL_SCREEN_INTENT`) se ele
for de chamadas ou de alarme; nos outros, o usuário libera nas configurações e, sem isso, a
chamada aparece como uma faixa no alto.

### O push de chamada do iPhone

No iOS, aparecer por cima do bloqueio só existe pela chamada do sistema (o CallKit), com o push de
chamada (VoIP), que é outro:

- o `PushNotifications` avisa um segundo endereço, o `call_token` (evento `on_call_token`): mande os
  dois ao servidor. Ele só existe com um `PushTrigger` ligado a um `SystemCall` ou a um
  `WakeAppAction`;
- o servidor manda a chamada ao `call_token`, com os cabeçalhos `apns-push-type: voip` e
  `apns-topic: <bundle id>.voip`; o corpo são os dados (`{"kind": "call", "caller": "Ana"}`), sem
  `aps`;
- **todo push desses vira uma chamada na tela**: o iOS fecha o app que recebe um e não mostra. Mande
  só chamadas; a mensagem que não casa com nenhuma regra aparece e acaba na hora;
- atender dá, no `WakeAppAction`, o `on_open` e o `on_button` com `answer`; recusar, o `reject` (ou
  `decline`, o que existir nos `buttons`); o fim do tempo, o `on_timeout`. Chame `stop()` quando a
  chamada acabar: até lá, o sistema a mostra em curso;
- com a tela bloqueada, atender não abre o app: ele roda por trás, com o som, até o usuário tocar no
  ícone dele na tela de chamada.

## O que o servidor manda

O texto da mensagem segue um formato só, em todos os serviços que entregam o conteúdo cru
(Web Push, WNS raw, UnifiedPush):

```json
{ "title": "Pedido novo", "body": "Chegou o pedido 42", "id": "m-42", "data": { "order": "42" } }
```

Também vale o formato do FCM (`{"notification": {"title", "body"}, "data": {...}}`); um
texto que não é JSON vira o `body`.

- **FCM** (Android): a API HTTP v1, `https://fcm.googleapis.com/v1/projects/<projeto>/messages:send`,
  com `message.token`, `message.notification` (título e texto) e `message.data` (texto → texto).
- **APNs** (iOS, macOS): `https://api.push.apple.com/3/device/<token>` (ou o `api.sandbox` para
  o app de desenvolvimento), com o JWT da chave `.p8`; o corpo é `{"aps": {"alert": {"title",
  "body"}}, ...dados}`: os dados são as chaves de fora do `aps`.
- **Web Push**: o `token` é a assinatura em JSON (`endpoint` e `keys`); qualquer biblioteca de
  Web Push (com as chaves VAPID) envia o corpo acima, cifrado.
- **WNS**: um POST no endereço do canal (o `token`) com o token OAuth do app, `X-WNS-Type:
  wns/raw` e o corpo acima (ou `wns/toast` com o XML da toast; o `launch` em JSON vira os dados).
- **UnifiedPush**: um POST no endpoint (o `token`) com o corpo acima.
