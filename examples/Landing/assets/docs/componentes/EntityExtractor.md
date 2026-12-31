# EntityExtractor

Acha num texto os endereços, datas, telefones, valores, e-mails, links, códigos de rastreio, voos... O modelo da língua é baixado no primeiro uso.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `language` | Idioma | texto | A língua do texto. |
| `kinds` | Modelos dos itens | vários de: `address`, `date_time`, `email`, `flight_number`, `iban`, `isbn`, `money`, `payment_card`, `phone`, `tracking_number`, `url` | O que procurar (nada: tudo). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_extracted` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `EntityExtractor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EntityExtractor", "name": "EntityExtractor1", "on_extracted": "entity_extractor1_extracted" }
```

E o handler, um método do form (`self.EntityExtractor1` já é um `EntityExtractor`):

```rust
impl FrmPrincipal {
    pub fn entity_extractor1_extracted(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.EntityExtractor1.language(ui);
        self.EntityExtractor1.set_language(ui, format!("{atual}!"));
    }
}
```
