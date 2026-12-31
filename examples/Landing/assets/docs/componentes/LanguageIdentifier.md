# LanguageIdentifier

Diz em que língua está um texto (mais de 100).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `min_confidence` | Confiança mínima | número | A menor confiança para dizer a língua (abaixo dela, `und`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_identified` | a língua do texto foi identificada | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `LanguageIdentifier1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "LanguageIdentifier", "name": "LanguageIdentifier1", "on_identified": "language_identifier1_identified" }
```

E o handler, um método do form (`self.LanguageIdentifier1` já é um `LanguageIdentifier`):

```rust
impl FrmPrincipal {
    pub fn language_identifier1_identified(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("LanguageIdentifier1: on_identified");
    }
}
```
