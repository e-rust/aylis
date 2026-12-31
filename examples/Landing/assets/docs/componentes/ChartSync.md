# ChartSync

Liga gráficos pelo eixo X: o cursor e a janela (veja o módulo).

**Paleta:** Additional · **componente não visual**

## Propriedades

Só as comuns.

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `cursor` | texto | O ponto do eixo X (`None`: nenhum). |
| `range` | registro `SyncRange` | A janela do eixo X (`None`: o eixo todo). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_sync` | — | — |  |

## Em código

No form, o `ChartSync1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ChartSync", "name": "ChartSync1", "on_sync": "chart_sync1_sync" }
```

E o handler, um método do form (`self.ChartSync1` já é um `ChartSync`):

```rust
impl FrmPrincipal {
    pub fn chart_sync1_sync(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let cursor = self.ChartSync1.cursor(ui);
        println!("cursor: {cursor}");
    }
}
```
