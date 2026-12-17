# SqlServerDriver

O SQL Server, para o `provider` do `Database`.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `SqlServerDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SqlServerDriver", "name": "SqlServerDriver1" }
```

E o handler, um método do form (`self.SqlServerDriver1` já é um `SqlServerDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = &self.SqlServerDriver1;
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
