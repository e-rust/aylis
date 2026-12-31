# MediaPlayer

Toca áudio sem tela (sons, música).

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `file` | Arquivo | texto | Arquivo do aplicativo (`assets/audio/aviso.mp3`) ou caminho no disco. |
| `volume` | Volume | número | O volume, de 0 (mudo) a 2 (o dobro): 1 é o volume do arquivo. |
| `looping` | Repetindo | lógico | Volta ao começo ao terminar, sem parar. |
| `autoplay` | Toca sozinho | lógico | Começa a tocar quando o form dele é criado (o principal, ao abrir o app, ou um criado depois, pelo código ou pelo MCP). |
| `output` | Saída | lista de `OutputSpec` | As saídas: vazio é a padrão; várias tocam o mesmo som sincronizado, cada uma com volume e atraso (a lista de `crate::OUTPUT_SPEC_RECORD`: `[{"name": "Alto-falantes"}, {"name": "Fone BT", "volume": 0.8, "delay_ms": 180}]`). Veja `crate::AudioOutput`. |
| `rate` | Velocidade | número | A velocidade, de 0,25 a 3 (1: a normal; 2: o dobro), com o tom preservado. A `position` fica no tempo do arquivo. |
| `audio_focus` | Pedir a vez do som | lógico | Pede a vez do som ao tocar: a música de outro app para (ou abaixa), e o player pausa quando outro app toma a vez ou quando o fone sai, avisado pelo `on_audio_focus_change`. No Android; nas outras plataformas não muda nada. Sem volume, não pede. Desligado: toca junto com os outros, e o app cuida do som. |
| `audio_content` | O que toca | um de: `music`, `movie`, `speech`, `message` | O que toca: `music`, `movie`, `speech` (um podcast) ou `message` (uma mensagem de voz; a música de outro app volta quando ela termina). O sistema decide por ele se abaixa ou para. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_ready` | o arquivo abriu: a duração já vale e o `play` começa na hora | — |  |
| `on_end` | tocou até o fim (com `looping`, não chega) | — |  |
| `on_error` | o arquivo não abriu ou parou no meio, com o motivo | Ao falhar |  |
| `on_audio_focus_change` | outro app tomou ou devolveu a vez do som, ou o fone saiu (com `audio_focus`) | — |  |

## Em código

No form, o `MediaPlayer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MediaPlayer", "name": "MediaPlayer1", "on_ready": "media_player1_ready" }
```

E o handler, um método do form (`self.MediaPlayer1` já é um `MediaPlayer`):

```rust
impl FrmPrincipal {
    pub fn media_player1_ready(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        // O arquivo abriu: a duração já vale.
        let duration = self.MediaPlayer1.duration(ui);
        println!("{duration:.1} s");
        self.MediaPlayer1.play(ui);
    }
}
```
