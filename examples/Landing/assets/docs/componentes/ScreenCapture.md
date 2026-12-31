# ScreenCapture

![ScreenCapture](img/ScreenCapture.png)

A captura contínua da tela (o monitor, uma janela ou uma área), com a prévia do que está sendo capturado. `active` começa e para. O app recebe os quadros (BGRA, com o instante de cada um) por `ScreenCapture::set_frame_handler`, numa thread da captura; o `on_start` traz a autorização para a próxima vez (guarde no `restore_token`).

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `preview` | Prévia | lógico | Mostra o último quadro no componente. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `source` | Origem | um de: `choose`, `choose_monitor`, `choose_window`, `area`, `window` | O que capturar: o que o usuário escolher na tela do sistema (`choose`, `choose_monitor`, `choose_window`), a área ou a janela de outro programa. |
| `area_x` | Área: X | inteiro | A esquerda da área, em pixels da tela (com `source = area`). |
| `area_y` | Área: Y | inteiro | O topo da área, em pixels da tela (com `source = area`). |
| `area_width` | Área: largura | inteiro | A largura da área, em pixels (com `source = area`). |
| `area_height` | Área: altura | inteiro | A altura da área, em pixels (com `source = area`). |
| `window` | Janela | inteiro | A janela de outro programa (o `id` do `SystemWindow`), com `source = window`. |
| `fps` | Quadros por segundo | inteiro | Quadros por segundo no máximo (0: os que o sistema mandar). |
| `changes` | Regiões mudadas | lógico | Dizer a quem recebe os quadros o que mudou em cada um (`CapturedFrame::changed`). |
| `restore_token` | Autorização guardada | texto | A autorização guardada do portal: com ela, não pergunta de novo. |
| `active` | Ativo | lógico | Começa a capturar (e para, desligado). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_start` | a captura começou, com o código que a repete sem perguntar de novo (vazio onde não há) | — |  |
| `on_stop` | a captura parou (pelo `stop` ou pelo usuário, na barra do sistema) | — |  |
| `on_error` | a captura não começou ou caiu, com o motivo | Ao falhar |  |

## Em código

No form, o `ScreenCapture1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ScreenCapture", "name": "ScreenCapture1", "on_start": "screen_capture1_start" }
```

E o handler, um método do form (`self.ScreenCapture1` já é um `ScreenCapture`):

```rust
impl FrmPrincipal {
    pub fn screen_capture1_start(&mut self, _ui: &mut Ui, _sender: crate::generated::ScreenCapture, valor: String) {
        println!("{valor}");
    }
}
```
