# Segundo plano: o `BackgroundService`

A lógica que precisa continuar com a tela fechada (sincronizar, acompanhar a localização,
tocar áudio, falar com um aparelho Bluetooth) fica numa unidade sem tela do projeto e roda no
componente `BackgroundService`.

## Como usar

1. Ponha um `BackgroundService` num form (categoria Device) e escolha:
   - `kind`, os tipos que o Android 14+ exige, um ou vários (`phoneCall|microphone|camera`):
     `dataSync` (o padrão), `specialUse`, `location`, `mediaPlayback`, `connectedDevice`,
     `phoneCall`, `microphone`, `camera`, `health`, `remoteMessaging`, `mediaProcessing` ou
     `shortService`;
   - com `specialUse`, `special_use_reason`: o motivo que a Play Store pede (vai no manifesto);
   - `title` e `text`, o texto da notificação fixa;
   - `keep_alive`, para o serviço sobreviver ao sistema.
2. "Gerar código" cria `src/background.rs`, com `pub fn run(service: aylis::background::Service)`,
   e liga a unidade no `lib.rs`. O corpo é seu:
   - `service.recv(tempo)` recebe o que a tela mandou;
   - `service.send(texto)` manda para a tela;
   - `service.stopped()` diz quando parar.
3. Na tela:
   - `active = true` liga o serviço;
   - `send(texto)` fala com a lógica;
   - `on_message` recebe o que ela mandou. O que ela mandou com a tela fechada fica guardado
     e chega todo quando a tela volta;
   - `on_error` diz por que o serviço não subiu (falta a permissão do tipo, como a da câmera,
     ou o sistema não deixa ligar dali) e `on_timeout`, que o sistema encerrou o serviço pelo
     tempo do tipo (o tipo que acabou). Nos dois casos o serviço para e `active` desliga: o app
     decide se liga de novo, com outro tipo, por exemplo. O que aconteceu com a tela fechada
     chega quando ela volta (sem desligar o que o app ligar de novo). A permissão do tipo
     (câmera, microfone, localização) e os tipos do manifesto são conferidos antes de pedir o
     serviço ao sistema: o que não sobe vira `on_error`, sem derrubar o app.

## Os tipos

Cada tipo do `kind` tem a sua permissão (`FOREGROUND_SERVICE_PHONE_CALL`,
`FOREGROUND_SERVICE_SPECIAL_USE`...), que a publicação declara no manifesto. O manifesto leva
os tipos de todos os `BackgroundService` dos forms; em execução, o serviço sobe com os tipos
do `kind` de agora, que têm de estar entre esses (senão chega `on_error` dizendo qual falta).

Mudar `kind`, `title` ou `text` com o serviço ligado troca o serviço que está rodando, sem
parar a lógica: o Android recebe os tipos novos. É o caso da chamada de voz que vira vídeo:

```rust
// No form, kind = phoneCall|microphone|camera (o manifesto leva os três).
// Ao começar a chamada de voz:
self.svcChamada.set_kind(ui, ServiceTypes::PHONE_CALL | ServiceTypes::MICROPHONE);
self.svcChamada.set_active(ui, true);
// A câmera ligou:
self.svcChamada.set_kind(ui, ServiceTypes::PHONE_CALL | ServiceTypes::MICROPHONE | ServiceTypes::CAMERA);
```

| Tipo | Para quê | Cuidados |
|---|---|---|
| `dataSync` | sincronizar | no Android 15, até 6 h por dia (depois, `on_timeout`) e não sobe no boot |
| `specialUse` | uma conexão própria permanente (o chat que recebe com o app fechado) | sem limite de tempo; a Play Store pede o motivo (`special_use_reason`) e revisa |
| `phoneCall`, `microphone`, `camera` | a chamada de voz ou vídeo com o app em segundo plano | a câmera e o microfone pedem a permissão já concedida e só ligam com o app na frente; não sobem no boot |
| `location` | acompanhar a localização | a permissão de localização já concedida |
| `mediaPlayback`, `connectedDevice`, `health`, `remoteMessaging` | tocar áudio, um aparelho ligado, saúde, mensagens entre aparelhos | as regras de cada um na Play Store |
| `mediaProcessing` | converter mídia | no Android 15, até 6 h por dia (depois, `on_timeout`) |
| `shortService` | uma tarefa curta | uns minutos (depois, `on_timeout`) |

O Android 12+ não deixa ligar um serviço em primeiro plano com o app em segundo plano, com
exceções: o push de prioridade alta, o boot (só alguns tipos) e o próprio app aberto. Fora
delas, chega `on_error`.

## Ligar pelo push

Um `PushTrigger` com `action` = o `BackgroundService` liga o serviço quando chega a mensagem
que casa com o `filter`. No Android a regra fica gravada no aparelho e vale com o app
fechado: o push acorda o app, o serviço sobe com os tipos e o texto do componente e a lógica
sem tela (`src/background.rs`) começa. É o caminho de reserva quando o fabricante mata o
serviço: o servidor manda um push só de dados, com prioridade alta, e a conexão própria
volta. Com o app aberto (e nas outras plataformas), o `execute(dados)` do componente faz o
mesmo que `active = true`.

## O que acontece em cada sistema

| Sistema | Com a tela fechada |
|---|---|
| Android | Um serviço em primeiro plano, com a notificação fixa. O processo não é encerrado. |
| Android com `keep_alive` | O sistema reinicia o serviço se matar o processo (`START_STICKY`) e ele volta no boot. Nos dois casos ele sobe sozinho, sem a tela. O app também pede para sair da otimização de bateria. |
| Windows, macOS, Linux | A lógica roda enquanto o app está aberto. |
| iOS | Não há serviço assim. A lógica roda com o app aberto; para o resto, os modos permitidos pela Apple (áudio, localização, `BGTaskScheduler`). |

Para cada tipo, a publicação declara no manifesto:
- `FOREGROUND_SERVICE` e a permissão do tipo (`FOREGROUND_SERVICE_LOCATION`...);
- com `specialUse`, a propriedade `android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE` no serviço,
  com o `special_use_reason`;
- `POST_NOTIFICATIONS`;
- com `keep_alive`, `RECEIVE_BOOT_COMPLETED` e `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`.

O tipo `location` só funciona com a permissão de localização já concedida (o componente
`Permissions`). A Play Store pede a justificativa de cada tipo no formulário do app.

## Fabricantes com listas próprias

Alguns fabricantes encerram apps em segundo plano mesmo com o serviço em primeiro plano e a
isenção da bateria. O usuário precisa liberar o app numa tela própria do aparelho; os nomes
mudam de versão para versão:

| Fabricante | Onde liberar |
|---|---|
| ASUS (ZenUI) | Gerenciador móvel → Gerenciador de inicialização automática: permitir o app; e Economia de energia → otimização: desligar para o app |
| Xiaomi (MIUI/HyperOS) | Configurações → Apps → o app → Inicialização automática: ligar; Economia de bateria: "Sem restrições" |
| Samsung (One UI) | Configurações → Bateria → Limites de uso em segundo plano: tirar o app de "Apps em suspensão" e de "Suspensão profunda" |
| Huawei (EMUI) | Configurações → Bateria → Inicialização de apps: gerenciar manualmente, com as três opções ligadas |
| OnePlus / Oppo / Realme (ColorOS) | Configurações → Bateria → Otimização de bateria: "Não otimizar"; e Inicialização automática: ligar |
| Motorola | Configurações → Apps → o app → Bateria: "Sem restrições" |

O site [dontkillmyapp.com](https://dontkillmyapp.com) mantém a lista atualizada, com as telas.
Vale mostrar ao usuário, na primeira vez que ele liga o serviço, um aviso com esse endereço
(o `AppLink.open_url` abre a página do fabricante dele).

## E notificações push (FCM/APNs)?

O push é a reserva quando o serviço não pode ficar ligado: o servidor manda uma mensagem e o
sistema acorda o app mesmo encerrado; no iOS é o único jeito. É o componente
`PushNotifications` (veja [push.md](push.md)), que pede:

- no Android, o projeto no Firebase (os valores do `google-services.json` nas propriedades;
  o Aylis faz o que o SDK faz, sem a biblioteca Java do Google);
- no iOS, a capacidade Push Notifications no App ID e o certificado do desenvolvedor;
- um servidor que guarde os tokens dos aparelhos.

Para apps que só precisam acordar de tempos em tempos, o serviço com `keep_alive` resolve sem
nada disso.
