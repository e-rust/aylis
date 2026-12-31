# Translator

Traduz textos no aparelho, sem internet depois de baixar as línguas (mais de 50, uns 30 MB cada).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `source_language` | Língua de origem | texto | A língua do texto (`pt`); vazio, descoberta pelo texto. |
| `target_language` | Língua de destino | texto | A língua da tradução. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_translated` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `Translator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Translator", "name": "Translator1", "on_translated": "translator1_translated" }
```

E o handler, um método do form (`self.Translator1` já é um `Translator`):

```rust
impl FrmPrincipal {
    pub fn translator1_translated(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Translator1.source_language(ui);
        self.Translator1.set_source_language(ui, format!("{atual}!"));
    }
}
```
