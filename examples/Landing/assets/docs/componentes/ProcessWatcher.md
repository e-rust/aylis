# ProcessWatcher

Avisa quando um programa abre (`on_start`) ou fecha (`on_exit`), com o `ProcessInfo`. Só os de `names` (os executáveis, como `"zoom", "teams", "obs64.exe"`; vazio: todos). `list()` devolve os que estão rodando (só os de `names`, se tiver).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `names` | Nomes | lista de textos (`["a", "b"]`) | Os executáveis vigiados (sem diferenciar maiúsculas; o `.exe` é opcional). Vazio: todos. |
| `interval` | Intervalo | inteiro | De quanto em quanto tempo olha a lista, em milissegundos (no mínimo 100). |
| `enabled` | Habilitado | lógico | Vigiando; desligado, a thread para. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `active` | lógico | Está vigiando de verdade. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_start` | — | — |  |
| `on_exit` | — | — |  |

## Em código

No form, o `ProcessWatcher1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ProcessWatcher", "name": "ProcessWatcher1", "on_start": "process_watcher1_start" }
```

E o handler, um método do form (`self.ProcessWatcher1` já é um `ProcessWatcher`):

```rust
impl FrmPrincipal {
    pub fn process_watcher1_start(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let active = self.ProcessWatcher1.active(ui);
        println!("active: {active}");
    }
}
```
