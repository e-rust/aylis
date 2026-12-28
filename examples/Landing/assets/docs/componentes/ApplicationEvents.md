# ApplicationEvents

Os eventos da aplicação inteira, num componente não visual de qualquer form: `on_key_down` e `on_key_press` recebem as teclas antes de todos (antes do form com `key_preview` e do controle com foco; engolir ou trocar a tecla vale como lá), e `on_exception` recebe todo erro de handler e de componente (o `ExceptionEvent`): com ele ligado, a caixa de erro padrão não aparece. Com o `single_instance` do projeto, `on_second_instance` recebe a lista de argumentos de outra abertura do app (que sai logo depois) antes de a janela vir para a frente, e pode recusar (o erro do handler): o app trata a abertura sem mostrar nada. O form em que a tecla chegou está no `form` do `KeyEvent`. `on_notification` recebe o toque numa notificação quando o componente que a mostrou não está vivo, ou quando o app abriu pelo toque (sem janela ainda): recusar (ou responder `open_window = false`) faz o app não abrir a janela.

**Paleta:** System · **componente não visual**

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `theme_mode` | Modo do tema | um de: `project`, `light`, `dark`, `system` | O tema: o do projeto (o padrão), claro, escuro ou o do sistema. |
| `reduced_motion` | Menos animação | um de: `system`, `reduced`, `full` | O movimento das animações do Aylis: o do sistema (o padrão), reduzido ou completo. |
| `glass_effect` | Efeito do vidro | um de: `system`, `blur`, `translucent` | O vidro dos temas: como o sistema pede (o padrão), sempre desfocado ou só translúcido. |
| `dialogs_in_window` | Mensagens dentro da janela | lógico | As caixas de mensagem (o `MessageDialog`, o `message_dlg`, o `confirm`, o `prompt`) abrem como um cartão no meio da janela ativa, com o resto dela escurecido, em vez de uma janela à parte. Só essa janela espera a resposta; o clique no fundo não fecha, e o Esc vale como Cancelar ou Não. Sem janela à vista, ou numa pequena demais, continua a janela à parte. |
| `window_icon` | Ícone das janelas | texto | O ícone das janelas do app (a barra de título e a de tarefas), de um arquivo do projeto: trocado com o app aberto, vale para todas e para as que abrirem; vazio, o do projeto. Não muda o do executável nem o do atalho. Só no Windows e no Linux com X11; no macOS, no Wayland, no celular e no navegador, sem efeito. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `idle_threshold` | Limite de inatividade (s) | número | Depois de quantos segundos sem uso do computador o `on_idle` avisa (0: desligado). |
| `keep_awake` | Manter acordado | um de: `off`, `system`, `display` | Mantém o computador acordado, mesmo sem janela (o console, o serviço, o app na bandeja): o sistema não dorme (`system`) nem apaga a tela (`display`) enquanto estiver ligado. Com um form aberto, o `keep_awake` dele serve. Sem efeito no celular e no navegador. |
| `crash_minidump` | Minidump da queda | lógico | Na queda nativa (num driver, numa DLL), grava também um minidump ao lado do relatório do `on_crash_report`, para abrir no depurador. Só no Windows. Desligado por padrão: o arquivo pode levar dados que estavam na memória; nada é enviado. |

### Outros

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tag` | Marca (número) | inteiro | Um número livre para o código (não muda nada). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_key_down` | uma tecla com o foco no componente | — | sim: `key` |
| `on_key_press` | — | — | sim: `key` |
| `on_exception` | — | — |  |
| `on_terminate` | — | — |  |
| `on_second_instance` | — | — | sim (recusar com a exceção) |
| `on_notification` | — | — |  |
| `on_suspend` | — | — |  |
| `on_resume` | — | — |  |
| `on_background` | — | — |  |
| `on_foreground` | — | — |  |
| `on_idle` | — | — |  |
| `on_appearance_change` | — | — |  |
| `on_do_not_disturb_change` | — | — |  |
| `on_network_change` | — | — |  |
| `on_zoom_change` | — | — |  |
| `on_devices_change` | — | — |  |
| `on_session_ending` | — | — | sim (recusar com a exceção) |
| `on_session_end` | — | — |  |
| `on_crash_report` | — | — |  |
| `on_elevated_exit` | — | — |  |
| `on_firewall_change` | — | — |  |

**Veja também:** [Interceptar eventos num lugar só](../guias/interceptador.md)

## Em código

No form, o `ApplicationEvents1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApplicationEvents", "name": "ApplicationEvents1", "on_key_down": "application_events1_key_down" }
```

E o handler, um método do form (`self.ApplicationEvents1` já é um `ApplicationEvents`):

```rust
impl FrmPrincipal {
    pub fn application_events1_key_down(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApplicationEvents1.tag(ui);
        self.ApplicationEvents1.set_tag(ui, atual + 1);
    }
}
```
