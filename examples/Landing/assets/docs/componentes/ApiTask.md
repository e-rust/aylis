# ApiTask

Uma tarefa agendada da API (limpar o que venceu, mandar o resumo do dia): roda numa thread do servidor enquanto ele está ligado, com o banco e o mesmo contexto das rotas.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `every` | A cada | duração (ms) | De quanto em quanto tempo, contado do começo do dia em UTC: de hora em hora roda na hora cheia. Zero: só pelo `at`. |
| `at` | Nos horários | lista de textos (separados por `;`) | As horas do dia, no fuso deste computador, separadas por `;` (`03:00;15:30`). |
| `handler` | Handler | texto | A função do fonte do DataModule. |
| `enabled` | Habilitado | lógico | Desligada, não roda. |

## Em código

No form, o `ApiTask1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiTask", "name": "ApiTask1" }
```

E o handler, um método do form (`self.ApiTask1` já é um `ApiTask`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiTask1.handler(ui);
        self.ApiTask1.set_handler(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
