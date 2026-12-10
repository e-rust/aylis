# OpenDialog

Escolher um arquivo para abrir (diálogo do sistema).

**Paleta:** System · **componente não visual**

## Exemplo: Escolher uma foto e mostrar

O `execute` abre a caixa do sistema e volta na hora; o arquivo escolhido chega depois, no `on_select` (uma lista: com `multiple`, vários). A imagem mostra o arquivo pelo `set_image_file`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmOpenDialogImage",
    "caption": "Foto",
    "width": 420,
    "height": 360,
    "padding": 16,
    "children": [
      {
        "class": "OpenDialog",
        "name": "dlgFoto",
        "title": "Escolha a foto",
        "filter": "Imagens|*.png;*.jpg;*.jpeg",
        "on_select": "dlg_foto_select"
      },
      {
        "class": "Button",
        "name": "btnEscolher",
        "text": "Escolher foto…",
        "height": 40,
        "align": "top",
        "on_click": "btn_escolher_click"
      },
      {
        "class": "Label",
        "name": "lblArquivo",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Image",
        "name": "imgFoto",
        "align": "client",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmOpenDialogImage;

impl FrmOpenDialogImage {
    pub fn btn_escolher_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgFoto.execute(ui);
    }

    pub fn dlg_foto_select(&mut self, ui: &mut Ui, _sender: crate::generated::OpenDialog, arquivos: Vec<String>) -> Result<(), String> {
        let Some(arquivo) = arquivos.first() else { return Ok(()) };
        self.imgFoto.set_image_file(ui, arquivo)?;
        let nome = std::path::Path::new(arquivo).file_name().map_or(arquivo.clone(), |n| n.to_string_lossy().to_string());
        self.lblArquivo.set_text(ui, nome);
        Ok(())
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | O título do diálogo; vazio: o do sistema. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `filter` | Filtro | texto | `Imagens\|*.png;*.jpg\|Todos\|*.*` |
| `initial_dir` | Pasta inicial | texto | A pasta em que o diálogo abre; vazio: a que o sistema escolher. |
| `multiple` | Vários | lógico | Deixa escolher vários arquivos de uma vez. |
| `kind` | Tipo | um de: `file`, `folder` | `file` (o padrão) escolhe arquivos; `folder`, uma pasta (decidido em 21/11). Os filtros não valem no modo pasta, e no navegador e no celular ele volta como cancelado. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `file_name` | Nome do arquivo | texto | O arquivo escolhido (com `multiple`, o primeiro; todos vão no `on_select`); antes de abrir, o nome sugerido. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_select` | — | — |  |
| `on_cancel` | — | — |  |

## Em código

No form, o `OpenDialog1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "OpenDialog", "name": "OpenDialog1", "on_select": "open_dialog1_select" }
```

E o handler, um método do form (`self.OpenDialog1` já é um `OpenDialog`):

```rust
impl FrmPrincipal {
    pub fn open_dialog1_select(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.OpenDialog1.title(ui);
        self.OpenDialog1.set_title(ui, format!("{atual}!"));
    }
}
```

## Mais sobre o OpenDialog

### Os filtros

O `filter` vai em pares `nome|padrões`, com os padrões separados por `;`:
`Imagens|*.png;*.jpg|Todos|*.*`. Um `|` a mais (`A|*.a||B|*.b`) ou no fim é ignorado. O diálogo
do sistema filtra só pela extensão: `rel_*.pdf` vale como `*.pdf`.

### Escolher uma pasta

Com `kind` = `folder`, o diálogo escolhe uma pasta (com `multiple`, várias); os filtros e o
`save` não valem nele. No navegador e no celular, a escolha de pasta não existe: o diálogo
volta como cancelado (`on_cancel`).
