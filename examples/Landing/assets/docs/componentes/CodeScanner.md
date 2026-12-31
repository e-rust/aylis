# CodeScanner

A tela do Google para ler um código de barras: abre a câmera, lê e devolve, sem o app pedir permissão. Só no Android com o Google Play Services; para ler numa tela do app, use o `BarcodeScanner`.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `formats` | Formatos | vários de: `unknown`, `code128`, `code39`, `code93`, `codabar`, `data_matrix`, `ean13`, `ean8`, `itf`, `qr`, `upc_a`, `upc_e`, `pdf417`, `aztec` | Os formatos procurados (nenhum: todos). |
| `auto_zoom` | Zoom automático | lógico | Aproxima sozinha o código pequeno ou longe. |
| `manual_input` | Digitação manual | lógico | Deixa digitar o código. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_scanned` | a tela do sistema leu um código | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `CodeScanner1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CodeScanner", "name": "CodeScanner1", "on_scanned": "code_scanner1_scanned" }
```

E o handler, um método do form (`self.CodeScanner1` já é um `CodeScanner`):

```rust
impl FrmPrincipal {
    pub fn code_scanner1_scanned(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("CodeScanner1: on_scanned");
    }
}
```
