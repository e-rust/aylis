# EmptyState

![EmptyState](img/EmptyState.png)

Tela vazia (o `v-empty-state`): ícone grande, título, texto e um botão de ação (`on_action`). "Nenhum resultado", "Sem conexão", "Comece criando um item".

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icon` | Ícone | texto | O ícone grande do topo (nome do ícone); vazio: sem ícone. |
| `title` | Título | texto | O título ("Nenhum resultado"). |
| `text` | Texto | texto | O texto de explicação, embaixo do título. |
| `action` | Ação | texto | O texto do botão de ação (`on_action`); vazio: sem botão. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_action` | o botão foi apertado e solto (ou Enter e Espaço com o foco) | — |  |

## Em código

No form, o `EmptyState1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EmptyState", "name": "EmptyState1", "on_action": "empty_state1_action" }
```

E o handler, um método do form (`self.EmptyState1` já é um `EmptyState`):

```rust
impl FrmPrincipal {
    pub fn empty_state1_action(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.EmptyState1.title(ui);
        self.EmptyState1.set_title(ui, format!("{atual}!"));
    }
}
```
