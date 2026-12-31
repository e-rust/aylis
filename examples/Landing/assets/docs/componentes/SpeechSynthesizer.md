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
| `on_spoken` | — | — |  |
| `on_voices` | — | — |  |
| `on_model` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `SpeechSynthesizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeechSynthesizer", "name": "SpeechSynthesizer1", "on_spoken": "speech_synthesizer1_spoken" }
```

E o handler, um método do form (`self.SpeechSynthesizer1` já é um `SpeechSynthesizer`):

```rust
impl FrmPrincipal {
    pub fn speech_synthesizer1_spoken(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SpeechSynthesizer1.language(ui);
        self.SpeechSynthesizer1.set_language(ui, format!("{atual}!"));
    }
}
```
