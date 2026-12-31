# SpeechRecognizer

Transforma fala em texto no aparelho, do microfone (até o `stop`) ou de um arquivo: o texto vai chegando no `on_partial` e vem inteiro no `on_speech`. O ML Kit só tem no Android 12 ou mais novo.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `language` | Idioma | texto | A língua da fala (vazio: a do aparelho). |
| `mode` | Modo | um de: `basic`, `advanced` | O do sistema ou o modelo generativo. |
| `word_times` | Tempo das palavras | lógico | Quando cada palavra foi dita. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_speech` | a frase inteira foi reconhecida | — |  |
| `on_partial` | um pedaço da resposta chegou, antes do fim | — |  |
| `on_level` | o volume do som ouvido mudou | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `SpeechRecognizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SpeechRecognizer", "name": "SpeechRecognizer1", "on_speech": "speech_recognizer1_speech" }
```

E o handler, um método do form (`self.SpeechRecognizer1` já é um `SpeechRecognizer`):

```rust
impl FrmPrincipal {
    pub fn speech_recognizer1_speech(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SpeechRecognizer1: on_speech");
    }
}
```
