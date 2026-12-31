# VirtualList

![VirtualList](img/VirtualList.png)

Lista virtual com modelo de item e reciclagem.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Cem mil linhas sem travar

A lista só cria as linhas que aparecem: o `item_count` diz quantos itens há, e o `on_bind` chega com o índice de cada um que entra na tela, para o app preencher a linha (uma cópia do modelo, os componentes de dentro da lista). O clique chega com o índice.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmVirtualListLog",
    "caption": "Registro",
    "on_show": "form_show",
    "width": 420,
    "height": 400,
    "padding": 16,
    "children": [
      {
        "class": "Label",
        "name": "lblLinha",
        "height": 24,
        "align": "bottom",
        "margins": [0, 8, 0, 0]
      },
      {
        "class": "VirtualList",
        "name": "vlRegistro",
        "item_height": 28,
        "selection": "single",
        "on_bind": "vl_registro_bind",
        "on_item_click": "vl_registro_item_click",
        "align": "client",
        "can_focus": true,
        "children": [
          {
            "class": "Label",
            "name": "lblTexto",
            "align": "client",
            "margins": [8, 0]
          }
        ]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmVirtualListLog;

/// Quantas linhas o registro tem.
const LINHAS: i64 = 100_000;

/// O texto da linha `i` (num app, viria dos dados).
fn linha(i: i64) -> String {
    format!("{:06} · evento {}", i + 1, if i % 10 == 0 { "de aviso" } else { "normal" })
}

impl FrmVirtualListLog {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        self.vlRegistro.set_item_count(ui, LINHAS);
    }

    pub fn vl_registro_bind(&mut self, ui: &mut Ui, _sender: crate::generated::VirtualList, indice: i64) {
        if let Some(row) = self.vlRegistro_row(ui, indice as usize) {
            row.lblTexto.set_text(ui, linha(indice));
        }
    }

    pub fn vl_registro_item_click(&mut self, ui: &mut Ui, _sender: crate::generated::VirtualList, indice: i64) {
        self.lblLinha.set_text(ui, format!("Escolhida: {}", linha(indice)));
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `item_height` | Altura do item | número | A altura de cada item, em pontos (na vertical). |
| `item_width` | Largura do item | número | Na horizontal: a largura de cada item. |
| `sizes` | Tamanhos da câmera | lista de números (separados por `;`) | Tamanhos próprios dos itens, em ordem (`80;120;80`; os que faltam usam `item_height` ou `item_width`). Só na lista (uma coluna). |
| `scroll_bar` | Barra de rolagem | um de: `none`, `auto`, `always` | A barra de rolagem: `none` (como antes), `auto` ou `always`. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `overscroll` | Fim da rolagem | um de: `auto`, `glow`, `stretch`, `bounce`, `none` | O efeito de fim da rolagem no toque (`auto`: o do sistema; veja `aylis_core::overscroll`). |
| `item_count` | Quantidade de itens | inteiro | Quantos itens (com uma fonte, vem dela). |
| `item_form` | Form de cada item | nome de um form do projeto | Um form do projeto como modelo (vazio: o primeiro filho da lista). |
| `item_bindings` | Ligações do item | lista de `ItemBinding` | O que cada componente do modelo mostra da fonte: a lista de `ITEM_BINDING` em JSON (`[{"component": "lblNome", "field": "nome"}, {"component": "pinEstado", "property": "fill", "field": "cor"}]`). Sem `property`: o texto, a imagem, o valor ou a marca (a primeira que o componente tiver). |
| `swipe_actions` | Ações ao deslizar | texto | As ações que aparecem ao deslizar uma linha para a esquerda com o dedo (`Arquivar;Excluir`; vazio: sem). O toque numa dispara `on_swipe_action`. |
| `selection` | Seleção | um de: `none`, `single`, `multiple` | Quantas linhas dá para escolher (`none`: nenhuma, como antes). |
| `kinds` | Modelos dos itens | lista de textos (`["a", "b"]`) | O modelo de cada item, pelo nome do filho (`["pnlMusica", "pnlMusica", "pnlSecao"]`; o que falta e o nome desconhecido: o primeiro). Como o `sizes`, uma lista por item. |
| `kind_field` | Campo do modelo | texto | O campo da fonte (o `DataRepeater`) com o nome do modelo de cada item, no lugar de `kinds`. |
| `anchor` | Âncora | um de: `start`, `end` | Quando a lista começa a mostrar os itens: `start` (o normal) ou `end` (o chat: abre no fim e fica no fim quando chegam itens, se já estava lá). |
| `load_more_at` | Carregar mais em | um de: `end`, `start`, `both` | De que lado pede mais itens: `end` (o `on_load_more`, o normal), `start` (o `on_load_previous`, as mensagens antigas de um chat) ou `both`. |
| `measure_items` | Medir os itens | lógico | Mede cada linha que aparece pelo `auto_size` (a altura que o conteúdo pede na largura do item), depois do `on_bind`; os itens ainda não medidos ficam com o `item_height`. Com `set_sizer`, vale o sizer. Só na lista vertical de uma coluna. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `item_index` | Item escolhido | inteiro | O item escolhido (-1: nenhum); com `multiple`, o último escolhido. |
| `selected` | Escolhidos | lista de números (separados por `;`) | Com `multiple`, os itens escolhidos, em ordem (`2;5;7`). |

### Posição e tamanho

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `orientation` | Orientação | um de: `vertical`, `horizontal` | Para onde a lista rola: `vertical` (um embaixo do outro) ou `horizontal` (lado a lado). |
| `columns` | Colunas | inteiro | Grade: quantos itens lado a lado (na horizontal, um embaixo do outro). 1 = lista. |
| `min_column_width` | Largura mínima da coluna | número | Grade que se ajusta (0 = desligada): a largura mínima de cada coluna, em pontos. Cabem quantas colunas a largura permitir (pelo menos uma), esticadas por igual para preenchê-la; o `columns` não conta. Só na vertical. Quantas couberam: o `column_count`. |
| `item_aspect_ratio` | Proporção do item | número | A altura de cada item pela largura dele (0 = desligada, vale o `item_height`): a largura dividida pela altura, como o `aspect_ratio` (`1.7778` = 16:9). Só na vertical; um tamanho próprio (`sizes`, o sizer, o medido) vence. |
| `item_extra_height` | Altura extra do item | número | Com `item_aspect_ratio`, a altura fixa somada à da proporção: o rodapé com o nome. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `scroll_offset` | número | Quanto a lista está rolada, em pontos. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_bind` | — | — |  |
| `on_load_more` | — | — |  |
| `on_load_previous` | — | — |  |
| `on_scroll` | — | — |  |
| `on_swipe_action` | o toque numa ação da linha deslizada (`swipe_actions`): o item (`index`) e a ação (`action`) | — |  |
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_item_click` | — | — |  |
| `on_item_dbl_click` | — | — |  |
| `on_item_activate` | — | — |  |

## Em código

No form, o `VirtualList1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "VirtualList", "name": "VirtualList1", "on_bind": "virtual_list1_bind" }
```

E o handler, um método do form (`self.VirtualList1` já é um `VirtualList`):

```rust
impl FrmPrincipal {
    pub fn virtual_list1_bind(&mut self, _ui: &mut Ui, _sender: crate::generated::VirtualList, valor: i64) {
        println!("{valor}");
    }
}
```

## Mais sobre o VirtualList

### Preencher a linha no `on_bind`

O `on_bind` chega com o índice do item que entrou na tela. A linha é uma cópia do modelo (os
componentes de dentro da lista), e o acesso tipado gera uma struct com as peças dela:

```rust
pub fn lstMusicas_bind(&mut self, ui: &mut Ui, _sender: VirtualList, index: i64) {
    let musica = &self.data.musicas[index as usize];
    if let Some(row) = self.lstMusicas_row(ui, index as usize) {
        row.lblTitulo.set_text(ui, &musica.titulo);
        row.lblDuracao.set_text(ui, &musica.duracao);
    }
}
```

Sem a struct, peça a peça: `VirtualList::part(ui, self.lstMusicas.id, i, self.lblTitulo.id)`
devolve a cópia do `lblTitulo` na linha `i`.

### Achar o item no clique

Um clique numa peça da linha chega com ela em `sender`: `self.lstMusicas_row_of(ui, sender.id)`
devolve a linha (o `index` dela), ou `VirtualList::index_of(ui, self.lstMusicas.id, sender.id)`
só o índice.

### Escolher, teclado e barra

Com `selection` = `single` (ou `multiple`), o clique escolhe a linha (também com um modelo que
não pega o mouse, como um `Label`), as setas, Page Up/Down e Home/End andam (na grade, ←/→ andam
um item e ↑/↓ uma linha; na horizontal, ←/→ andam) e o Enter dispara o `on_item_activate` (que o duplo clique também dispara: o
"tocar esta música"). Os eventos chegam com o índice: `on_item_click`, `on_item_dbl_click`,
`on_item_activate` e `on_change` (a escolha mudou). A linha escolhida fica no estado `checked`
do tema: um `Panel` com `interactive` (ou com `selected_fill`) mostra a cor. `scroll_bar` =
`auto` mostra a barra quando os itens passam da área.

O que é do app (a música que toca) o app desenha no `on_bind`; quando muda, `refresh_item(i)`
refaz só aquela linha.

### Vários modelos de linha

Cada filho direto da lista é um modelo. `kinds` diz, por item, o nome do modelo
(`pnlSecao;pnlMusica;pnlMusica`; o que falta usa o primeiro), `kind_field` lê do campo do
registro (no `DataRepeater`) e, no Rust, `VirtualList::set_kind(ui, lista, |i| ...)`. Cada
item tem a altura do modelo dele (sem `sizes`). No acesso tipado, um método por modelo:
`self.lstMusicas_pnlMusica(ui, i)` devolve `None` no item de outro modelo.

### Animações nas linhas

O modelo pode ter `FloatAnimation` e `ColorAnimation`; cada linha leva uma cópia delas. Como as
linhas são reaproveitadas ao rolar, a lista cuida de que a animação acompanhe o item, e não a
linha:

- a linha que vai para outro item para as animações e volta cada propriedade ao valor de antes
  delas (a animação pela metade não passa para a música seguinte);
- o estado do item chega pronto, sem animar: o item escolhido que volta à tela já aparece no fim
  da animação `checked`;
- o `appear` roda uma vez por item: o que entra rolando anima, e o que já apareceu volta pronto.
  O `refresh` e uma lista com menos itens (filtro, recarga) fazem todos valerem de novo;
- pelo código, a animação de um item é a da linha dele: `self.lstMusicas_pnlMusica(ui, i)` e o
  `start` (o `stop` deixa o valor onde está). Fora da tela, o item não tem linha e não há o que
  animar.

Para o mouse em qualquer lugar da linha (no título, no ícone), use o gatilho `hover_within`; o
`hover` é só o controle debaixo do mouse. Não anime uma propriedade que o `on_bind` grava (a
cor que vem do item, por exemplo): um sobrescreve o outro.

### Cabeçalho

O `ListHeader` é opcional e fica à parte: ele alinha cada título a um componente do modelo pelo
nome (`part`), sem obrigar as linhas a terem as mesmas colunas.

### A galeria que se ajusta à largura

Com `min_column_width`, o número de colunas sai da largura: cabem quantas tiverem ao menos essa
medida, e elas dividem o que sobra. `item_aspect_ratio` dá a altura pela largura (1 = quadrado, 1,5 =
uma foto deitada), e `item_extra_height` soma um rodapé fixo, como o nome da foto. Nos três, 0
desliga. Vale na lista vertical, e no `DataRepeater` também.

```json
{ "class": "VirtualList", "min_column_width": 160, "item_aspect_ratio": 1.0, "item_extra_height": 28 }
```

Ao redimensionar, o item do começo continua à vista. `column_count` diz quantas colunas há agora.

### Mudar uma peça de uma linha

`VirtualList::set_part_prop(ui, lista, índice, "lblNome", "text", "Ana")` muda uma propriedade de uma
peça sem procurar a linha. Devolve `false` se a linha não está à vista: ela recebe o valor novo quando
voltar, no `on_bind`.
