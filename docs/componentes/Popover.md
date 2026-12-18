### O botão que abre e fecha

Aberto com `popup(botão)`, o popover sabe quem o abriu: o clique (e o foco) nesse botão não
contam como fora dele. Assim o mesmo botão abre e fecha, sem o popover fechar no apertar e
reabrir no `on_click`:

```rust
pub fn btn_esforco_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
    if self.popEsforco.is_open(ui) == Ok(true) {
        let _ = self.popEsforco.close(ui);
    } else {
        let _ = self.popEsforco.popup(ui, self.btnEsforco);
    }
}
```

O conteúdo é o que estiver dentro dele (um `Panel`, uma lista, campos). A aparência é a do estilo
`Popover` do tema e muda pelas propriedades de sempre: `fill`, `stroke`/`stroke_width`, `radius`,
`shadow` e `padding` (com `0` e sem cor, ele fica só como a caixa do conteúdo).

### Outro lugar: o `on_open`

O `placement` e o `gap` põem o popover de um lado do botão. Para outro lugar, o `on_open` chega
com ele já posicionado e ainda antes de aparecer: mude o `left` e o `top`, e ele acompanha o
botão com essa distância (a janela que muda de tamanho, por exemplo).

```rust
pub fn pop_esforco_open(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
    // Centralizado sobre o botão, 10 pontos acima (o popover aberto fica na raiz do form).
    let Some(b) = ui.absolute_rect(self.btnEsforco.id) else { return };
    let (w, h) = (self.popEsforco.width(ui), self.popEsforco.height(ui));
    self.popEsforco.set_left(ui, b.x as f64 + (b.width as f64 - w) / 2.0);
    self.popEsforco.set_top(ui, b.y as f64 - h - 10.0);
}
```

Fora do form, quem garante que ele caiba é o app.

### Entrada e saída animadas

Um `FloatAnimation` (ou `ColorAnimation`) dentro do popover com `trigger: open` roda do
`start_value` ao `stop_value` ao abrir e volta ao fechar, pelo clique fora, pelo Esc ou pelo
`close()`. O popover só some, e o `on_close` só chega, quando a saída termina. Abrir de novo no
meio da saída volta do ponto em que estava, sem pulo. Durante a saída, `is_open` já responde
`false`.

```json
{ "class": "Popover", "name": "popEsforco", "children": [
  { "class": "FloatAnimation", "name": "aniSurgir", "property": "opacity",
    "start_value": 0, "stop_value": 1, "duration": 150, "trigger": "open" },
  { "class": "FloatAnimation", "name": "aniSubir", "property": "translate_y",
    "start_value": 8, "stop_value": 0, "duration": 150, "trigger": "open" }
] }
```
