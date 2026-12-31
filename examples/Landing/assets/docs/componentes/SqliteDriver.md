# SqliteDriver

O SQLite, para o `provider` do `Database`: um arquivo (o `database`), sem servidor. Serve para um programa pequeno numa máquina só; uma gravação por vez.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `SqliteDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SqliteDriver", "name": "SqliteDriver1" }
```

E o handler, um método do form (`self.SqliteDriver1` já é um `SqliteDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SqliteDriver1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
