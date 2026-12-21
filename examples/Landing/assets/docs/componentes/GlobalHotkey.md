# GlobalHotkey

Atalho global de teclado.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `shortcut` | Atalho | texto | O atalho, no formato de sempre do Aylis (`Ctrl+Shift+F9`, `Alt+Space`, `Win+K`). |
| `enabled` | Habilitado | lógico | Desligado, o atalho não é registrado (fica livre para os outros programas). |
| `swallow` | Engolir a tecla | lógico | Só no Windows: a tecla não chega a nenhum outro programa (nem aos que registraram o mesmo atalho antes, nem aos atalhos do sistema), por um gancho de teclado de baixo nível que filtra só essa combinação. Desligado, o `RegisterHotKey` de sempre: o atalho já registrado por outro programa dá `on_error`. |
| `description` | Descrição | texto | O que o atalho faz, para o usuário: no Wayland, o sistema mostra na lista de atalhos do app (vazio: o próprio `shortcut`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_press` | — | — |  |
| `on_error` | — | — |  |
| `on_assigned` | — | — |  |

## Em código

No form, o `GlobalHotkey1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "GlobalHotkey", "name": "GlobalHotkey1", "on_press": "global_hotkey1_press" }
```

E o handler, um método do form (`self.GlobalHotkey1` já é um `GlobalHotkey`):

```rust
impl FrmPrincipal {
    pub fn global_hotkey1_press(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.GlobalHotkey1.shortcut(ui);
        self.GlobalHotkey1.set_shortcut(ui, format!("{atual}!"));
    }
}
```
