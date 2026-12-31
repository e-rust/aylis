# OracleDriver

O Oracle (12.2 ou mais novo; conferido no 26ai), para o `provider` do `Database`. O `database` é o serviço (`FREEPDB1`) ou, com `sid:` na frente, o SID. Quem roda o programa precisa do Instant Client da Oracle, com a pasta dele no `PATH`; ele é gratuito e não vai junto do programa.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `OracleDriver1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "OracleDriver", "name": "OracleDriver1" }
```

E o handler, um método do form (`self.OracleDriver1` já é um `OracleDriver`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("OracleDriver1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
