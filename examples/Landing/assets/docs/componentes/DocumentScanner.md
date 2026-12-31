# DocumentScanner

A tela do Google para digitalizar documentos com a câmera: acha as bordas, corta, limpa e devolve as páginas e o PDF. Só no Android com o Google Play Services; não pede permissão de câmera.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `mode` | Modo | um de: `base`, `filter`, `full` | O que a tela oferece. |
| `gallery` | Galeria | lógico | Deixa escolher fotos da galeria. |
| `max_pages` | Máximo de páginas | inteiro | O máximo de páginas (0: sem limite). |
| `pdf` | Gerar PDF | lógico | Gera também o PDF. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_scanned` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `DocumentScanner1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DocumentScanner", "name": "DocumentScanner1", "on_scanned": "document_scanner1_scanned" }
```

E o handler, um método do form (`self.DocumentScanner1` já é um `DocumentScanner`):

```rust
impl FrmPrincipal {
    pub fn document_scanner1_scanned(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.DocumentScanner1.gallery(ui);
        self.DocumentScanner1.set_gallery(ui, !atual);
    }
}
```
