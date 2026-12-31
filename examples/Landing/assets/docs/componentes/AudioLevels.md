# AudioLevels

O nível e o mudo de cada aparelho de som do sistema, para medidores e para avisar "o microfone está mudo no sistema". Não visual; só trabalha com `active`.

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Observa os aparelhos. Desligado, nada roda. |
| `interval_ms` | Intervalo (ms) | inteiro | De quanto em quanto tempo o nível é entregue, em ms (0: 100). |
| `open_inputs` | Entradas abertas | lista de textos (`["a", "b"]`) | As entradas abertas para medir, uma por linha: o nome ou o id, `default` ou `*` (todas). As outras só medem enquanto algum programa grava delas. Abrir uma entrada acende o indicador de microfone em uso. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `levels` | lista de `AudioLevel` | Os aparelhos de som e o volume de cada um agora, em JSON. No código, o `AudioLevels::list` devolve a lista com o tipo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_levels_change` | o volume de algum app ou aparelho mudou no mixer do sistema | — |  |
| `on_mute_change` | um app ou aparelho ficou mudo ou voltou a ter som | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `AudioLevels1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "AudioLevels", "name": "AudioLevels1", "on_levels_change": "audio_levels1_levels_change" }
```

E o handler, um método do form (`self.AudioLevels1` já é um `AudioLevels`):

```rust
impl FrmPrincipal {
    pub fn audio_levels1_levels_change(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("AudioLevels1: on_levels_change");
    }
}
```
