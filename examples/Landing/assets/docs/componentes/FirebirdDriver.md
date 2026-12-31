# FirebirdDriver

O Firebird (3 ou mais novo; conferido no 5), para o `provider` do `Database`. O `database` é o arquivo no computador do banco (`C:/dados/loja.fdb`) ou o apelido dele no `databases.conf`. Não pede nada instalado.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `FirebirdDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FirebirdDriver", "name": "FirebirdDriver1" }
```

E o handler, um método do form (`self.FirebirdDriver1` já é um `FirebirdDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("FirebirdDriver1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
