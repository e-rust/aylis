# MenuItem

Item de um menu (texto, ícone, atalho, marca); dentro de outro vira submenu.

**Paleta:** Menus · **componente não visual**

## Exemplo: Os comandos do menu da janela

Cada `MenuItem` tem o seu `on_click` (e o atalho de `shortcut` dispara o mesmo). Com `auto_check`, o item marca e desmarca sozinho, e o handler só lê `checked`.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmMainMenuEditor",
    "caption": "Bloco de notas",
    "width": 520,
    "height": 320,
    "children": [
      {
        "class": "MainMenu",
        "name": "mnuPrincipal",
        "height": 32,
        "children": [
          {
            "class": "MenuItem",
            "name": "mnuArquivo",
            "text": "Arquivo",
            "children": [
              {
                "class": "MenuItem",
                "name": "mnuNovo",
                "text": "Novo",
                "shortcut": "Ctrl+N",
                "on_click": "mnu_novo_click"
              }
            ]
          },
          {
            "class": "MenuItem",
            "name": "mnuExibir",
            "text": "Exibir",
            "children": [
              {
                "class": "MenuItem",
                "name": "mnuQuebrar",
                "text": "Quebrar linhas",
                "auto_check": true,
                "on_click": "mnu_quebrar_click"
              }
            ]
          }
        ]
      },
      {
        "class": "Memo",
        "name": "mmoTexto",
        "align": "client"
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmMainMenuEditor;

impl FrmMainMenuEditor {
    pub fn mnu_novo_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        self.mmoTexto.set_text(ui, "");
    }

    pub fn mnu_quebrar_click(&mut self, ui: &mut Ui, _sender: crate::generated::MenuItem) {
        let quebrar = self.mnuQuebrar.checked(ui);
        self.mmoTexto.set_wrap(ui, quebrar);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `text` | Texto | texto | O texto do item; `"-"` faz dele um separador. |
| `checked` | Marcado | lógico | Marcado: mostra o ✓ à esquerda. |
| `icon` | Ícone | texto | Ícone à esquerda do texto (`"save"`, `"pacote:nome"`); marcado, aparece o ✓. |
| `danger` | Perigoso | lógico | Ação destrutiva ("Excluir"): texto na cor `danger_text` (ou `danger`) do tema e, sob o mouse, fundo `danger` com texto branco. |
| `header` | Linha de títulos | lógico | Título de uma seção do menu (a cabeça de um menu de contexto: o nome do item clicado): texto fraco em negrito, sem clique nem realce. O relatório do Tabernáculo, C15. |
| `content` | Conteúdo | componente | Um controle do form mostrado no item enquanto o menu está aberto (botões de ativar e desativar, um `Frame` desenhado à vontade): à frente do texto, no lado direito, ou no item inteiro quando o texto está vazio. A linha cresce até a altura dele. Deixe-o invisível no form: o menu o mostra ao abrir e o devolve como estava ao fechar. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `shortcut` | Atalho | texto | Atalho: `"Ctrl+S"`, `"Ctrl+Shift+N"`, `"F9"`, `"Delete"`... |
| `enabled` | Habilitado | lógico | Aceita clique e atalho; desligado, aparece apagado. |
| `auto_check` | Marca sozinho | lógico | Clicar alterna `checked` sozinho. |
| `group_index` | Grupo exclusivo | inteiro | Escolha única: entre os itens vizinhos com o mesmo número (maior que zero), marcar um desmarca os outros, e o clique marca o clicado. O marcado mostra o ● no lugar do ✓. 0: o item não é de grupo nenhum. |
| `visible` | Visível | lógico | Aparece no menu; escondido, some (e o atalho também não vale). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_click` | o clique (ou Enter e Espaço com o foco) | — |  |

## Em código

No form, o `MenuItem1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MenuItem", "name": "MenuItem1", "on_click": "menu_item1_click" }
```

E o handler, um método do form (`self.MenuItem1` já é um `MenuItem`):

```rust
impl FrmPrincipal {
    pub fn menu_item1_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.MenuItem1.text(ui);
        self.MenuItem1.set_text(ui, format!("{atual}!"));
    }
}
```
