# TesseractOcr

O OCR pelo Tesseract, o provedor padrão do `TextRecognizer` no Linux: a `libtesseract` do sistema, carregada na hora (os pacotes `tesseract-ocr` e o da língua, como `tesseract-ocr-por`); reconhece nas línguas instaladas. Sem ela, ou fora do Linux, o componente existe e o pedido volta com o erro que diz o que instalar.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `TesseractOcr1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TesseractOcr", "name": "TesseractOcr1" }
```

E o handler, um método do form (`self.TesseractOcr1` já é um `TesseractOcr`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TesseractOcr1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
