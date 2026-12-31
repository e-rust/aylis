# RichEditor

![RichEditor](img/RichEditor.png)

O editor de texto rico (`QEditor`): o texto com formato e, em cima, a barra de ferramentas.

**Paleta:** Quasar · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `toolbar` | Barra de ferramentas | lista de textos (`["a", "b"]`) | Os botões da barra (`\|` é um separador): `bold`, `italic`, `h1`, `link`, `undo`... Vazio esconde a barra. |
| `placeholder` | Texto de exemplo | texto | O texto apagado mostrado com o conteúdo vazio. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `read_only` | Somente leitura | lógico | Só leitura: dá para selecionar e copiar, mas não editar. |
| `text_menu` | Menu de texto | lógico | O menu de texto (Recortar, Copiar, Colar, Selecionar tudo) no botão direito e no toque longo, quando nem o editor nem um pai tem `popup_menu`. Ligado por padrão. |
| `rich_paste` | Colar com formato | lógico | Colar com o formato do que foi copiado (negrito, títulos, listas, links); o Ctrl+Shift+V cola só o texto. Desligado (o padrão): sempre só o texto. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `html` | Conteúdo (HTML) | texto | O conteúdo em HTML (lido e escrito; muda a cada edição). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `RichEditor1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "RichEditor", "name": "RichEditor1", "on_change": "rich_editor1_change" }
```

E o handler, um método do form (`self.RichEditor1` já é um `RichEditor`):

```rust
impl FrmPrincipal {
    pub fn rich_editor1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::RichEditor, valor: String) {
        println!("{valor}");
    }
}
```
