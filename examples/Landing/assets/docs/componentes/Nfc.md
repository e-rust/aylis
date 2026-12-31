# Nfc

Lê e grava tags NFC (NDEF): `active` lê enquanto o app está aberto; cada tag encostada chega no `on_tag` (o texto é o id) com `tag_id`, `tag_type` e `records` (os registros em JSON, `NfcRecord`: `{"kind": "text", "value": "Olá", "lang": "pt"}, {"kind": "uri", "value": "https://aylis.dev"}`). `write(registros)` grava na próxima tag que encostar (o resultado no `on_written` ou no `on_error`).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Lê as tags encostadas enquanto o app está aberto (cada uma chega no `on_tag`). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `tag_id` | texto | O identificador da última tag encostada, em hexadecimal (`04:A2:1B`). |
| `tag_type` | texto | A tecnologia da última tag encostada, como o sistema a informa (`NfcA`, `IsoDep`). |
| `records` | lista de `NfcRecord` | Os registros da última tag, em JSON (`NFC_RECORD`). |
| `writable` | lógico | A última tag encostada aceita gravação. |
| `writing` | lógico | Há uma gravação esperando a próxima tag. |
| `available` | lógico | O aparelho tem NFC e ele está ligado. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_tag` | uma etiqueta foi encostada, com o que há nela | — |  |
| `on_written` | a etiqueta foi gravada | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Nfc1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Nfc", "name": "Nfc1", "on_tag": "nfc1_tag" }
```

E o handler, um método do form (`self.Nfc1` já é um `Nfc`):

```rust
impl FrmPrincipal {
    pub fn nfc1_tag(&mut self, _ui: &mut Ui, _sender: crate::generated::Nfc, valor: String) {
        println!("{valor}");
    }
}
```
