# MySqlDriver

O MySQL e o MariaDB, para o `provider` do `Database`.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `MySqlDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MySqlDriver", "name": "MySqlDriver1" }
```

E o handler, um método do form (`self.MySqlDriver1` já é um `MySqlDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = &self.MySqlDriver1;
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
