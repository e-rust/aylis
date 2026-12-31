# Circle

![Circle](img/Circle.png)

Círculo: o maior que cabe, no centro do controle.

**Paleta:** Shapes · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `stroke` | Cor do traço | cor | A cor da borda; vazio: sem borda. |
| `stroke_width` | Largura do traço | número | A espessura da borda, em pontos; 0: sem borda. |

## Em código

No form, o `Circle1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Circle", "name": "Circle1" }
```

E o handler, um método do form (`self.Circle1` já é um `Circle`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Circle1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
