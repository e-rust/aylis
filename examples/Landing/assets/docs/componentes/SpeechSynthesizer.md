# SpeechSynthesizer

Fala um texto em voz alta; o `on_spoken` avisa que acabou. O ML Kit só tem no Android (as vozes são as do sistema).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `language` | Idioma | texto | A língua (vazio: a do aparelho). |
| `voice` | Voz | texto | O nome de uma voz do `voices` (vazio: a padrão da língua). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_spoken` | a fala acabou | — |  |
| `on_voices` | a resposta da lista de vozes da língua | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SpeechSynthesizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeechSynthesizer", "name": "SpeechSynthesizer1", "on_spoken": "speech_synthesizer1_spoken" }
```

E o handler, um método do form (`self.SpeechSynthesizer1` já é um `SpeechSynthesizer`):

```rust
impl FrmPrincipal {
    pub fn speech_synthesizer1_spoken(&mut self, _ui: &mut Ui, _sender: crate::generated::SpeechSynthesizer, valor: i64) {
        println!("{valor}");
    }
}
```
