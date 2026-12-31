# DataRepeater

![DataRepeater](img/DataRepeater.png)

Lista virtual de registros: `data_source` dá a quantidade e os valores; `item_bindings` (`"lblNome=nome;lblPreco=preco"`) liga os componentes do modelo aos campos. Com o foco, as setas, Home e End andam pelos registros.

**Paleta:** Data Controls · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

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
| `move_cursor` | Mover o cursor | lógico | O clique num item (e o teclado) faz dele o registro atual, e a lista acompanha o cursor do dataset. Desligado, o item clicado só chega no `on_item_click`. |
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
| `data_source` | Fonte de dados | componente | O `DataSource` dos registros: um item por registro, com os campos de `item_bindings`. |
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
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |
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

No form, o `DataRepeater1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DataRepeater", "name": "DataRepeater1", "on_error": "data_repeater1_error" }
```

E o handler, um método do form (`self.DataRepeater1` já é um `DataRepeater`):

```rust
impl FrmPrincipal {
    pub fn data_repeater1_error(&mut self, _ui: &mut Ui, _sender: crate::generated::DataRepeater, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o DataRepeater

### O item clicado vira o registro atual

Com `move_cursor` (ligado por padrão), clicar num item faz dele o registro atual do dataset
(os controles ligados ao mesmo `DataSource` acompanham), e a lista rola para mostrar o registro
atual quando o cursor anda por outro controle. Com o foco, as setas, Home e End andam pelos
registros. Desligado, o clique só chega no `on_item_click`, com o índice.

Os campos de `item_bindings` aparecem como o campo exibe: o `display_format`, o lógico pelo
`display_values` ("Sim"/"Não") e a data no formato do idioma.
