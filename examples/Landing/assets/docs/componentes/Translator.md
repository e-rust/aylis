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
| `on_translated` | a tradução ficou pronta | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Translator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Translator", "name": "Translator1", "on_translated": "translator1_translated" }
```

E o handler, um método do form (`self.Translator1` já é um `Translator`):

```rust
impl FrmPrincipal {
    pub fn translator1_translated(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Translator1: on_translated");
    }
}
```
