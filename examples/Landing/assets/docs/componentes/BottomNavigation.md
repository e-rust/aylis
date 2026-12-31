# BottomNavigation

![BottomNavigation](img/BottomNavigation.png)

Barra de navegação do rodapé (o `v-bottom-navigation`, a "navigation bar" do Material 3): 3 a 5 destinos com ícone e nome; o escolhido ganha a pílula atrás do ícone. Com mais destinos, `max_items` mostra só os primeiros e um "Mais" com o menu dos outros.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `icons` | Ícones | lista de textos (`["a", "b"]`) | Os ícones dos destinos, na mesma ordem. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `form_stack` | Pilha de telas | componente | O `FormStack` que mostra as telas: o destino escolhido é a aba dele, e tocar de novo no escolhido volta à primeira tela da aba. |
| `max_items` | Máximo de itens | inteiro | Quantos lugares a barra tem (0: um para cada destino). Com mais destinos que isso, o último lugar vira o "Mais", com a lista dos que não couberam. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | Os nomes dos destinos. |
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
    pub fn bottom_navigation1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::BottomNavigation, valor: i64) {
        println!("{valor}");
    }
}
```
