# Microphone

![Microphone](img/Microphone.png)

Microfone com medidor de nível (a barra acende com o som). `active` liga; `Microphone::record`/`stop_recording` gravam no `format` (WAV, M4A ou Opus) e nos `channels` pedidos, com `pause_recording`/`resume_recording` no meio.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `device` | Dispositivo | texto | A entrada: o nome ou o `id` de uma da lista `devices` (vazio: a padrão do sistema). |
| `active` | Ativo | lógico | Liga o microfone (a barra mostra o nível do som); desligado, ele fecha. |
| `monitor` | Retorno | lista de `OutputSpec` | Manda a entrada para uma ou mais saídas (o formato do `output` dos players, com volume e atraso por saída); vazio: não manda. |
| `channels` | Canais | inteiro | Os canais da gravação: 0 os da entrada, 1 mono, 2 estéreo. |
| `format` | Formato | um de: `wav`, `m4a`, `opus` | O formato da gravação: `wav` (sem perda), `m4a` (AAC do sistema; no Windows) ou `opus` (o menor; a feature `opus` do aylis-media). |
| `tap_rate` | Taxa da escuta | inteiro | A taxa do som entregue ao app pelo `audio_tap`, em Hz (0: 48000): 16000 para o reconhecimento de fala, 8000 para a telefonia. |
| `tap_channels` | Canais da escuta | inteiro | Os canais do som entregue ao app pelo `audio_tap` (0: 2). |
| `watch_devices` | Vigiar os aparelhos | lógico | Avisa no `on_devices_changed` quando uma entrada entra ou sai, ou a padrão muda (como o `watch` do `AudioOutput`), e a lista `devices` passa a ser a nova. |
| `watch_others` | Vigiar outros programas | lógico | Avisa quando outro programa começa ou para de usar um microfone (`on_others_change`), com a lista em `others`: a gravação automática quando uma reunião abre o microfone. Não liga o microfone deste app. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `devices` | lista de `InputDevice` | A lista das entradas, lida na primeira vez que alguém pede (`devices`). |
| `others` | lista de `MicrophoneUser` | Os outros programas usando o microfone agora (JSON, no formato `MicrophoneUser`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_error` | o microfone não abriu (a permissão, o aparelho saiu), com o motivo | Ao falhar |  |
| `on_devices_changed` | um microfone entrou ou saiu, ou o padrão mudou | — |  |
| `on_others_change` | mudaram os outros apps que usam o microfone, em JSON | — |  |

## Em código

No form, o `Microphone1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Microphone", "name": "Microphone1", "on_error": "microphone1_error" }
```

E o handler, um método do form (`self.Microphone1` já é um `Microphone`):

```rust
impl FrmPrincipal {
    pub fn microphone1_error(&mut self, _ui: &mut Ui, _sender: crate::generated::Microphone, valor: String) {
        println!("{valor}");
    }
}
```
