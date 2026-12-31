# WindowsOcr

O OCR do Windows (`Windows.Media.Ocr`), o provedor padrão do `TextRecognizer`: reconhece nas línguas que o Windows tem instaladas (Configurações → Hora e idioma → Idioma, o recurso "Reconhecimento óptico de caracteres" de cada uma). Fora do Windows, o componente existe e todo pedido volta com erro.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `WindowsOcr1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "WindowsOcr", "name": "WindowsOcr1" }
```

E o handler, um método do form (`self.WindowsOcr1` já é um `WindowsOcr`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("WindowsOcr1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
