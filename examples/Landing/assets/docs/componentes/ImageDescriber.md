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
| `on_text` | a descrição da imagem ficou pronta | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `ImageDescriber1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ImageDescriber", "name": "ImageDescriber1", "on_text": "image_describer1_text" }
```

E o handler, um método do form (`self.ImageDescriber1` já é um `ImageDescriber`):

```rust
impl FrmPrincipal {
    pub fn image_describer1_text(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("ImageDescriber1: on_text");
    }
}
```
