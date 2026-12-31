# NotifyAction

Uma notificação montada com os dados: `execute(dados)` mostra `title`, `text` e `image` (modelos: `{chave}` vira o valor nos dados; a imagem é um asset, um arquivo ou, no Android, um endereço `https`), no canal e com a prioridade escolhidos, e os botões (`buttons`, a lista de `{"id", "text"}` em JSON; os de `open_buttons` abrem o app, `*`: todos). Eventos: `on_click` (o toque no corpo, com os dados), `on_button` (o id do botão) e `on_error` (os dados não são um objeto JSON: a notificação sai com os `{chave}` vazios). `stop()` tira a notificação.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | O título da notificação; `{chave}` vira o valor da chave nos dados. |
| `text` | Texto | texto | O texto da notificação; `{chave}` vira o valor da chave nos dados. |
| `image` | Imagem | texto | A imagem grande: um asset, um arquivo ou, no Android, um endereço `https`; vazio: sem imagem. |
| `channel` | Canal | texto | O canal do Android (o usuário configura som e destaque por canal). |
| `channel_name` | Nome do canal | texto | O nome do canal que o usuário vê nas configurações do Android; vazio: "Geral", no idioma do app. |
| `priority` | Prioridade | um de: `low`, `default`, `high` | `low` (silenciosa, só na lista), `default` ou `high` (aparece por cima do app, com som). |
| `buttons` | Botões | lista de `NotificationButton` | Os botões da notificação, em JSON (`NOTIFICATION_BUTTON`): `[{"id": "ver", "text": "Ver pedido {order}"}]`; o toque chega em `on_button` com o id. |
| `open_buttons` | Botões que abrem o app | lista de textos (`["a", "b"]`) | Os botões (pelo id) que abrem o app; `*`: todos. O botão de resposta (`reply`) nunca abre o app. |
| `messages` | Mensagens | lista de `NotificationMessage` | As mensagens da conversa, em JSON (`NOTIFICATION_MESSAGE`): `[{"sender": "{caller}", "text": "{body}"}]`; com elas, a notificação vem no estilo de conversa. Vazio: a notificação comum. |
| `user_name` | Nome do usuário | texto | O nome do usuário do aparelho na conversa (quem manda as mensagens sem `sender` e as respostas); vazio: "Você", no idioma do app. |
| `conversation_title` | Título da conversa | texto | O título da conversa em grupo (um modelo); vazio: a conversa com uma pessoa. |
| `shortcut_id` | Id do atalho | texto | O id do atalho da conversa (um modelo: `chat-{chat_id}`); vazio: sem atalho. Com ele e as `messages`, a notificação entra na seção de conversas do Android 11+. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `data` | texto | Os dados com que a ação rodou por último, em JSON. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_click` | a notificação foi tocada, com os dados | — |  |
| `on_button` | um botão da notificação foi tocado, com o id dele | — |  |
| `on_reply` | o usuário respondeu na própria notificação: o botão, o texto e os dados | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `NotifyAction1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "NotifyAction", "name": "NotifyAction1", "on_click": "notify_action1_click" }
```

E o handler, um método do form (`self.NotifyAction1` já é um `NotifyAction`):

```rust
impl FrmPrincipal {
    pub fn notify_action1_click(&mut self, _ui: &mut Ui, _sender: crate::generated::NotifyAction, valor: String) {
        println!("{valor}");
    }
}
```
