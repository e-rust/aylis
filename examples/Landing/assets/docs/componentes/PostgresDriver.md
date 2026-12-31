# PostgresDriver

O PostgreSQL, para o `provider` do `Database`.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `PostgresDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PostgresDriver", "name": "PostgresDriver1" }
```

E o handler, um método do form (`self.PostgresDriver1` já é um `PostgresDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("PostgresDriver1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
