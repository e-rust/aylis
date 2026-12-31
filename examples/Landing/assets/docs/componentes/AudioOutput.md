# AudioOutput

As saídas de áudio do sistema e o aviso quando uma entra ou sai.

**Paleta:** Media · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `watch` | Acompanhar mudanças | lógico | Avisa no `on_devices_changed` quando uma saída entra ou sai, ou a padrão muda (pelo aviso do sistema; onde ele não avisa, confere a cada 2 s). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `devices` | lista de textos (`["a", "b"]`) | Os nomes das saídas de som ligadas agora. |
| `default_device` | texto | O nome da saída de som padrão do sistema. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_devices_changed` | uma saída de som entrou ou saiu (um fone conectou), ou a padrão mudou | — |  |

## Em código

No form, o `AudioOutput1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "AudioOutput", "name": "AudioOutput1", "on_devices_changed": "audio_output1_devices_changed" }
```

E o handler, um método do form (`self.AudioOutput1` já é um `AudioOutput`):

```rust
impl FrmPrincipal {
    pub fn audio_output1_devices_changed(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let default_device = self.AudioOutput1.default_device(ui);
        println!("default_device: {default_device}");
    }
}
```
