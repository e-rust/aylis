# Splitter

![Splitter](img/Splitter.png)

Divisória arrastável: redimensiona o controle encaixado antes dela com o mesmo alinhamento (`left`, `right`, `top` ou `bottom`). O controle não passa de `min_size`, e o outro lado (o `client`, ou o resto do pai) também guarda `min_size`: a divisória nunca sai do form.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `min_size` | Tamanho mínimo | número | Tamanho mínimo do controle redimensionado. |
| `max_size` | Tamanho máximo | número | Tamanho máximo do controle redimensionado (0: sem limite, até o `min_size` do outro lado). |
| `collapsible` | Pode recolher | lógico | O duplo clique (ou o Enter, com o foco) recolhe e devolve o controle. |
| `collapsed` | Recolhido | lógico | O controle está recolhido (escondido, sem perder o tamanho dele). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_moved` | a divisória foi solta (ou andou pelo teclado), com o tamanho final | Ao terminar de mover |  |
| `on_collapse` | o painel foi recolhido ou reaberto pelo usuário | Ao recolher ou reabrir |  |

## Em código

No form, o `Splitter1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Splitter", "name": "Splitter1", "on_moved": "splitter1_moved" }
```

E o handler, um método do form (`self.Splitter1` já é um `Splitter`):

```rust
impl FrmPrincipal {
    pub fn splitter1_moved(&mut self, _ui: &mut Ui, _sender: crate::generated::Splitter, valor: f64) {
        println!("{valor}");
    }
}
```
