# XlsxProvider

Planilha do Excel (`.xlsx`), pela biblioteca `rust_xlsxwriter` (trocar de biblioteca é escrever outro provedor): os títulos em negrito e congelados, números, datas e os formatos dos campos (`#,##0.00`), e a largura das colunas pelo conteúdo. O que a planilha não guarda não derruba o arquivo: a data fora de 1900–9999 vai como texto (`1850-01-01`) e o texto passa de 32.767 caracteres é cortado nesse limite (o do Excel).

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `XlsxProvider1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "XlsxProvider", "name": "XlsxProvider1" }
```

E o handler, um método do form (`self.XlsxProvider1` já é um `XlsxProvider`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("XlsxProvider1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
