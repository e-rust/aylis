# BackgroundService

O serviço em segundo plano: a lógica sem tela do projeto (`src/background.rs`, com `pub fn run(service: aylis::background::Service)`) roda numa thread que continua com a tela fechada; no Android, num serviço em primeiro plano com a notificação fixa (`title`, `text`) dos tipos `kind` (o que o Android 14+ exige: `dataSync`, `specialUse`, `location`, `phoneCall|microphone|camera`...). Mudar `kind`, `title` ou `text` com o serviço ligado troca o serviço que está rodando (a chamada que passa de voz para vídeo). Com `keep_alive`, o sistema reinicia o serviço (e no boot) e o app pede para sair da otimização de bateria; alguns fabricantes têm listas próprias (veja `docs/segundo-plano.md`). `send` manda texto à lógica; o que ela manda chega em `on_message` (guardado enquanto a tela estava fechada). Se o sistema não deixa o serviço subir, chega `on_error`; se encerra pelo tempo do tipo (o `dataSync` do Android 15), `on_timeout`; nos dois casos o serviço para e `active` desliga. `execute(dados)` liga (a ação de um `PushTrigger`: no Android, o push liga o serviço também com o app fechado). No iOS não há serviço assim: a lógica roda com o app aberto.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Liga o serviço e a lógica do projeto; desligado, para os dois. |
| `title` | Título | texto | O título da notificação fixa do serviço; vazio: "Rodando em segundo plano". |
| `text` | Texto | texto | O texto da notificação fixa do serviço. |
| `kind` | Tipo | vários de: `dataSync`, `specialUse`, `location`, `mediaPlayback`, `connectedDevice`, `phoneCall`, `microphone`, `camera`, `health`, `remoteMessaging`, `mediaProcessing`, `shortService` | Os tipos do serviço no Android 14+ (`dataSync`, `specialUse`, `location`, `phoneCall\|microphone\|camera`...). |
| `special_use_reason` | Motivo do uso especial | texto | Com o tipo `specialUse`: o motivo que a Play Store pede (vai no manifesto, na `PROPERTY_SPECIAL_USE_FGS_SUBTYPE` do serviço). |
| `keep_alive` | Manter vivo | lógico | O sistema reinicia o serviço (e no boot) e o app pede para sair da otimização de bateria. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_message` | a lógica sem tela mandou uma mensagem (guardada enquanto a tela estava fechada) | — |  |
| `on_error` | o sistema não deixou o serviço subir, com o motivo: o `active` já desligou | Ao falhar |  |
| `on_timeout` | o sistema encerrou o serviço pelo tempo do tipo dele: o `active` já desligou | — |  |

## Em código

No form, o `BackgroundService1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "BackgroundService", "name": "BackgroundService1", "on_message": "background_service1_message" }
```

E o handler, um método do form (`self.BackgroundService1` já é um `BackgroundService`):

```rust
impl FrmPrincipal {
    pub fn background_service1_message(&mut self, _ui: &mut Ui, _sender: crate::generated::BackgroundService, valor: String) {
        println!("{valor}");
    }
}
```
