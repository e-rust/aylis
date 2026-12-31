# Joystick

![Joystick](img/Joystick.png)

Alavanca analógica na tela (jogos no celular, controle de câmera): arrastar o botão dá `x` e `y` de -1 a 1 (y positivo para baixo) com a `dead_zone` aplicada, em `on_change` e, com os dois valores no evento, em `on_move`; soltar dispara `on_release` e, com `spring`, o botão volta ao centro. `x` e `y` são só de leitura (o botão é do usuário). Teclado: as setas levam o botão à borda (duas juntas, à diagonal) e soltar volta. Para o controle de jogo de verdade, o componente `Gamepad`.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `dead_zone` | Zona morta | número | A zona morta, de 0 a 1: movimentos menores que ela dão 0 (o tremor do dedo). |
| `spring` | Volta ao centro | lógico | Ao soltar, o botão volta ao centro. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `x` | número | A posição na horizontal, de -1 (esquerda) a 1 (direita). |
| `y` | número | A posição na vertical, de -1 (para cima) a 1 (para baixo). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o botão mudou de lugar (o arraste ou as setas): o app lê `x` e `y` | — |  |
| `on_move` | — | Ao mover |  |
| `on_release` | o botão foi solto (ou a última seta) | — |  |

## Em código

No form, o `Joystick1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Joystick", "name": "Joystick1", "on_change": "joystick1_change" }
```

E o handler, um método do form (`self.Joystick1` já é um `Joystick`):

```rust
impl FrmPrincipal {
    pub fn joystick1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let x = self.Joystick1.x(ui);
        let y = self.Joystick1.y(ui);
        println!("x: {x}, y: {y}");
    }
}
```
