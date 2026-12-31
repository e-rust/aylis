# SystemCall

A chamada de voz ou de vídeo do app integrada ao sistema. O app avisa a chamada que chegou (`report_incoming`) ou a que começou (`start_outgoing`), diz quando ela está em curso (`set_active`), põe e tira da espera (`set_held`) e encerra (`end`); o sistema avisa o que o usuário fez fora do app: `on_answer`, `on_reject`, `on_end` (o fone, o carro, o relógio, o outro lado pela rede do sistema), `on_hold` (uma ligação de celular atendida põe a do app em espera), `on_dtmf` (um dígito), `on_audio_route` (a saída do som mudou, ou as que há) e `on_error` (o sistema recusou). Atender pelo sistema já deixa a chamada em curso.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `account_label` | Nome da conta de chamadas | texto | O nome da conta de chamadas do app no sistema (o que aparece nas chamadas e nos ajustes); vazio: o título do form principal. |
| `supports_video` | Faz chamadas de vídeo | lógico | A conta faz chamadas de vídeo. |
| `ring_timeout` | Toque até perder (s) | inteiro | Segundos que a chamada recebida toca antes de virar perdida (`on_end` com `missed`; 0: até a resposta). Vale com o app fechado também. |
| `service` | Serviço em segundo plano | componente | O `BackgroundService` ligado enquanto houver chamada em curso (o `phoneCall` mantém o microfone com a tela fechada); vazio: o app cuida. |
| `incoming_call_id` | Id da chamada recebida | texto | O id da chamada recebida pelo push (`execute`): `{chave}` vira o valor nos dados. |
| `incoming_caller_name` | Nome de quem liga | texto | O nome de quem liga, pelo push. |
| `incoming_caller_address` | Endereço de quem liga | texto | O endereço de quem liga (um usuário, um número), pelo push. |
| `incoming_video` | Chamada recebida de vídeo | texto | Se a chamada do push é de vídeo (`true`, `1`, `yes` ou `video`). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `supported` | lógico | O aparelho tem as chamadas integradas (sabido depois do primeiro timer). |
| `current_audio_route` | um de: `earpiece`, `speaker`, `bluetooth`, `wired_headset` | Por onde o som da chamada sai agora (o último que o sistema avisou; o método `set_audio_route` troca). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_answer` | a chamada recebida foi atendida fora do app (a notificação, o fone, o carro, o relógio), com o id; ela já está em curso | — |  |
| `on_reject` | a chamada recebida foi recusada fora do app, com o id | — |  |
| `on_end` | a chamada acabou fora do app (o fone, o carro, o relógio, o tempo do toque), com o id e o motivo (`reason`); o `end` do próprio app não avisa | — |  |
| `on_hold` | o sistema pôs a chamada em espera (`held`: uma ligação de celular atendida) ou a tirou dela | — |  |
| `on_dtmf` | um dígito do teclado da chamada no sistema (o carro, o fone), com o id | — |  |
| `on_audio_route` | a saída do som mudou, ou as que há (um fone Bluetooth conectou): a atual (`route`) e as disponíveis (`available`) | — |  |
| `on_error` | o sistema recusou a chamada (outra em curso, o limite) ou a troca da saída do som, com o motivo | Ao falhar |  |

## Em código

No form, o `SystemCall1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SystemCall", "name": "SystemCall1", "on_answer": "system_call1_answer" }
```

E o handler, um método do form (`self.SystemCall1` já é um `SystemCall`):

```rust
impl FrmPrincipal {
    pub fn system_call1_answer(&mut self, _ui: &mut Ui, _sender: crate::generated::SystemCall, valor: String) {
        println!("{valor}");
    }
}
```
