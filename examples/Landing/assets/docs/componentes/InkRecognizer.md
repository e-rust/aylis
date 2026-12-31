# InkRecognizer

Lê a escrita à mão pelos traços (não pela imagem), em mais de 300 línguas, e também formas e emoji. O modelo da língua é baixado no primeiro uso.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, no Android e no iPhone). |
| `language` | Idioma | texto | A língua (BCP-47), ou `zxx-Zsym-x-autodraw` (desenhos), `zxx-Zsye-x-emoji` e `zxx-Zsym-x-shapes`. |
| `max_results` | Máximo de resultados | inteiro | Quantos textos possíveis. |
| `area_width` | Área: largura | número | A largura da área onde se escreve, na medida dos traços (0: não se sabe); ajuda a separar `o` de `O`. |
| `area_height` | Área: altura | número | A altura da área (ou da linha) onde se escreve. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_recognized` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `InkRecognizer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "InkRecognizer", "name": "InkRecognizer1", "on_recognized": "ink_recognizer1_recognized" }
```

E o handler, um método do form (`self.InkRecognizer1` já é um `InkRecognizer`):

```rust
impl FrmPrincipal {
    pub fn ink_recognizer1_recognized(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.InkRecognizer1.language(ui);
        self.InkRecognizer1.set_language(ui, format!("{atual}!"));
    }
}
```
