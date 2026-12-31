# BarcodeScanner

Lê códigos de barras e QR Codes numa imagem ou ao vivo: `scan(image)` devolve o número do pedido e os códigos chegam no `on_scanned`.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `formats` | Formatos | vários de: `unknown`, `code128`, `code39`, `code93`, `codabar`, `data_matrix`, `ean13`, `ean8`, `itf`, `qr`, `upc_a`, `upc_e`, `pdf417`, `aztec` | Os formatos procurados (nenhum: todos). Menos formatos, leitura mais rápida. |
| `source` | Origem | componente | De onde vem a imagem ao vivo: a `CameraView`, o `VideoPlayer` ou o `Image`. |
| `live` | Ao vivo | lógico | Lê a imagem do `source` sem parar (um erro desliga). |
| `live_interval` | Intervalo ao vivo | duração (ms) | O intervalo entre duas leituras ao vivo, em ms (um pedido por vez: se a leitura demora mais, a próxima espera). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_scanned` | a leitura da imagem terminou, com os códigos achados | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `BarcodeScanner1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "BarcodeScanner", "name": "BarcodeScanner1", "on_scanned": "barcode_scanner1_scanned" }
```

E o handler, um método do form (`self.BarcodeScanner1` já é um `BarcodeScanner`):

```rust
impl FrmPrincipal {
    pub fn barcode_scanner1_scanned(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("BarcodeScanner1: on_scanned");
    }
}
```
