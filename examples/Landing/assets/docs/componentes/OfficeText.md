# OfficeText

Os textos DOCX e ODT, como componente: o provedor de textos padrão do `DocViewer` (sem provedor ligado, o visualizador já usa este).

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `OfficeText1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "OfficeText", "name": "OfficeText1" }
```

E o handler, um método do form (`self.OfficeText1` já é um `OfficeText`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("OfficeText1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
