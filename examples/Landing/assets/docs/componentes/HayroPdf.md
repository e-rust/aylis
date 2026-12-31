# HayroPdf

O PDF pelo `hayro`, como componente: o provedor paginado padrão do `DocViewer` (sem provedor ligado, o visualizador já usa este).

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `HayroPdf1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "HayroPdf", "name": "HayroPdf1" }
```

E o handler, um método do form (`self.HayroPdf1` já é um `HayroPdf`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("HayroPdf1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
