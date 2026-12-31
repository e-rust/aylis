# ImageDescriber

Descreve uma imagem numa frase (em inglês), para a acessibilidade. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_text` | — | — |  |
| `on_partial` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `ImageDescriber1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ImageDescriber", "name": "ImageDescriber1", "on_text": "image_describer1_text" }
```

E o handler, um método do form (`self.ImageDescriber1` já é um `ImageDescriber`):

```rust
impl FrmPrincipal {
    pub fn image_describer1_text(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = &self.ImageDescriber1;
    }
}
```
