# TextRecognizer

O reconhecimento de texto em imagem. Não visual: `recognize(image)` devolve o número do pedido e o texto chega no `on_recognized` (ou a falha no `on_error`).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | O provedor do OCR (vazio: o do sistema, o `WindowsOcr` no Windows, o Vision no macOS, o `TesseractOcr` no Linux e o `MlKitOcr` no Android e no iPhone). |
| `language` | Idioma | texto | A língua do texto, em BCP-47 (`pt-BR`, `en-US`); vazio: a do sistema. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_recognized` | o texto da imagem foi lido | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `TextRecognizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextRecognizer", "name": "TextRecognizer1", "on_recognized": "text_recognizer1_recognized" }
```

E o handler, um método do form (`self.TextRecognizer1` já é um `TextRecognizer`):

```rust
impl FrmPrincipal {
    pub fn text_recognizer1_recognized(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TextRecognizer1: on_recognized");
    }
}
```
