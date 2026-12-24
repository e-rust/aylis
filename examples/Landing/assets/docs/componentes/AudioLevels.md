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

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_levels_change` | — | — |  |
| `on_mute_change` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `AudioLevels1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "AudioLevels", "name": "AudioLevels1", "on_levels_change": "audio_levels1_levels_change" }
```

E o handler, um método do form (`self.AudioLevels1` já é um `AudioLevels`):

```rust
impl FrmPrincipal {
    pub fn audio_levels1_levels_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.AudioLevels1.active(ui);
        self.AudioLevels1.set_active(ui, !atual);
    }
}
```
