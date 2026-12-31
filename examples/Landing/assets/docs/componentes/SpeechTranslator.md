# SpeechTranslator

Traduz a fala no aparelho enquanto ela acontece e, com `speak`, fala a tradução. O ML Kit só tem em alguns celulares Android (o `check_model` diz).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `source_language` | Língua de origem | texto | A língua da fala. |
| `target_language` | Língua de destino | texto | A língua da tradução. |
| `speak` | Falar a tradução | lógico | Fala a tradução. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_speech` | a frase inteira foi reconhecida e traduzida | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_level` | o volume do som ouvido mudou | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SpeechTranslator1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeechTranslator", "name": "SpeechTranslator1", "on_speech": "speech_translator1_speech" }
```

E o handler, um método do form (`self.SpeechTranslator1` já é um `SpeechTranslator`):

```rust
impl FrmPrincipal {
    pub fn speech_translator1_speech(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SpeechTranslator1: on_speech");
    }
}
```
