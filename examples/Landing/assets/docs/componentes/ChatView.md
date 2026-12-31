# ChatView

![ChatView](img/ChatView.png)

Lista de mensagens de uma conversa (como um app de chat): bolhas à direita para as suas e à esquerda para as dos outros, com nome e avatar no começo de cada sequência, citação de resposta, horário e confirmação de leitura. Só desenha o que está na tela e só dispõe a mensagem que chegou (milhares de mensagens sem custo), e acompanha o fim quando chega mensagem nova, se já estava no fim.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_authors` | Mostra os autores | lógico | Nome e avatar dos outros (conversa em grupo). |
| `scroll_bar` | Barra de rolagem | lógico | A barra de rolagem à direita, com o mouse. Desligada (o padrão): só a roda e o dedo. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `selectable` | Selecionável | lógico | O texto das mensagens pode ser selecionado com o mouse e copiado (Ctrl+C; Ctrl+A, a mensagem inteira). O controle passa a receber o foco: o clique tira o cursor do campo de escrever, e as setas, PageUp, PageDown, Home e End rolam a conversa. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_message_click` | — | — |  |

## Em código

No form, o `ChatView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ChatView", "name": "ChatView1", "on_message_click": "chat_view1_message_click" }
```

E o handler, um método do form (`self.ChatView1` já é um `ChatView`):

```rust
impl FrmPrincipal {
    pub fn chat_view1_message_click(&mut self, _ui: &mut Ui, _sender: crate::generated::ChatView, valor: String) {
        println!("{valor}");
    }
}
```
