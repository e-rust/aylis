# Phone

O telefone: `dial` (abre o discador com o número), `call` (liga direto; com `direct_call`, a publicação declara `CALL_PHONE`) e o estado das chamadas (`state`: `idle`, `ringing`, `dialing`, `active`, `holding`; `number`), com `watch_state` (declara `READ_PHONE_STATE` e `READ_CALL_LOG`, para o número). `on_call_state` a cada mudança.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `watch_state` | Acompanhar o estado | lógico | Acompanha o estado das chamadas (`state`, `number` e o `on_call_state`); a publicação declara `READ_PHONE_STATE` e `READ_CALL_LOG`. |
| `direct_call` | Ligar direto | lógico | O `call` liga direto, sem passar pelo discador; a publicação declara `CALL_PHONE`. |
| `dialer_app` | App de telefone | lógico | O modo "app de telefone": o app pode virar o discador padrão, receber as chamadas e atender, recusar e desligar. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `state` | texto | O estado da ligação do aparelho. |
| `number` | texto | O número da ligação, com a permissão de lê-lo; vazio sem ela. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_call_state` | o estado das ligações do aparelho mudou (tocando, em curso, nenhuma) | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Phone1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Phone", "name": "Phone1", "on_call_state": "phone1_call_state" }
```

E o handler, um método do form (`self.Phone1` já é um `Phone`):

```rust
impl FrmPrincipal {
    pub fn phone1_call_state(&mut self, _ui: &mut Ui, _sender: crate::generated::Phone, valor: String) {
        println!("{valor}");
    }
}
```
