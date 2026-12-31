# RxingProvider

Lê os códigos de barras do `BarcodeScanner` em Rust puro, igual em todas as plataformas. No Windows, no Linux, no macOS e no navegador já é o padrão; no Android e no iPhone, ligue em `provider` para usar no lugar do ML Kit.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `RxingProvider1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "RxingProvider", "name": "RxingProvider1" }
```

E o handler, um método do form (`self.RxingProvider1` já é um `RxingProvider`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("RxingProvider1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
