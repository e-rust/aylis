### O tipo da conexão

O `kind` é um enum (`NetworkKind`): `none`, `wifi`, `cellular`, `ethernet` ou `other`. No acesso
tipado, compare com o valor, não com o texto:

```rust
if self.rede.kind(ui) == NetworkKind::Cellular {
    // na rede do celular: baixar só o essencial
}
```
