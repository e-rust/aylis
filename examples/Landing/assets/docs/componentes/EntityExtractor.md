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
| `on_extracted` | os endereços, datas, telefones e outros dados do texto foram achados | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `EntityExtractor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EntityExtractor", "name": "EntityExtractor1", "on_extracted": "entity_extractor1_extracted" }
```

E o handler, um método do form (`self.EntityExtractor1` já é um `EntityExtractor`):

```rust
impl FrmPrincipal {
    pub fn entity_extractor1_extracted(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("EntityExtractor1: on_extracted");
    }
}
```
