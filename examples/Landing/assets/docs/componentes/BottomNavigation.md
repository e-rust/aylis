# BottomNavigation

![BottomNavigation](img/BottomNavigation.png)

Barra de navegação do rodapé (o `v-bottom-navigation`, a "navigation bar" do Material 3): 3 a 5 destinos com ícone e nome; o escolhido ganha a pílula atrás do ícone.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icons` | Ícones | lista de textos (separados por `;`) | Os ícones dos destinos, na mesma ordem, separados por `;`. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `form_stack` | Pilha de telas | componente | O `FormStack` que mostra as telas: o destino escolhido é a aba dele, e tocar de novo no escolhido volta à primeira tela da aba. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (separados por `;`) | Os nomes dos destinos, separados por `;`. |
| `item_index` | Item escolhido | inteiro | O destino escolhido (a partir de 0). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `BottomNavigation1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "BottomNavigation", "name": "BottomNavigation1", "on_change": "bottom_navigation1_change" }
```

E o handler, um método do form (`self.BottomNavigation1` já é um `BottomNavigation`):

```rust
impl FrmPrincipal {
    pub fn bottom_navigation1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.BottomNavigation1.item_index(ui);
        self.BottomNavigation1.set_item_index(ui, atual + 1);
    }
}
```
