# SaveDialog

Escolher onde salvar um arquivo (diálogo do sistema).

**Paleta:** System · **componente não visual**

## Exemplo: Exportar o texto para um arquivo

O `execute` abre a caixa com o nome sugerido (`file_name`); o caminho escolhido chega no `on_select`. Uma falha ao gravar volta como `Err`, e a caixa de erro mostra o motivo.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmSaveDialogExport",
    "caption": "Exportar",
    "width": 420,
    "height": 300,
    "padding": 16,
    "children": [
      {
        "class": "SaveDialog",
        "name": "dlgExportar",
        "title": "Exportar as anotações",
        "filter": "Texto|*.txt",
        "file_name": "anotacoes.txt",
        "on_select": "dlg_exportar_select"
      },
      {
        "class": "Label",
        "name": "lblExportado",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "Button",
        "name": "btnExportar",
        "text": "Exportar…",
        "height": 40,
        "align": "bottom",
        "margins": [0, 8, 0, 0],
        "on_click": "btn_exportar_click"
      },
      {
        "class": "Memo",
        "name": "mmoAnotacoes",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmSaveDialogExport;

impl FrmSaveDialogExport {
    pub fn btn_exportar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.dlgExportar.execute(ui);
    }

    pub fn dlg_exportar_select(&mut self, ui: &mut Ui, _sender: crate::generated::SaveDialog, arquivos: Vec<String>) -> Result<(), String> {
        let Some(arquivo) = arquivos.first() else { return Ok(()) };
        std::fs::write(arquivo, self.mmoAnotacoes.text(ui)).map_err(|e| format!("Não foi possível gravar {arquivo}: {e}"))?;
        self.lblExportado.set_text(ui, format!("Exportado para {arquivo}"));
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
| `default_ext` | Extensão padrão | texto | A extensão do arquivo digitado sem uma, com ou sem o ponto (`pdf`); vazia: o nome fica como foi digitado. |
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

No form, o `SaveDialog1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SaveDialog", "name": "SaveDialog1", "on_select": "save_dialog1_select" }
```

E o handler, um método do form (`self.SaveDialog1` já é um `SaveDialog`):

```rust
impl FrmPrincipal {
    pub fn save_dialog1_select(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SaveDialog1.title(ui);
        self.SaveDialog1.set_title(ui, format!("{atual}!"));
    }
}
```
