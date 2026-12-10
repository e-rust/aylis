### O item clicado vira o registro atual

Com `move_cursor` (ligado por padrão), clicar num item faz dele o registro atual do dataset
(os controles ligados ao mesmo `DataSource` acompanham), e a lista rola para mostrar o registro
atual quando o cursor anda por outro controle. Com o foco, as setas, Home e End andam pelos
registros. Desligado, o clique só chega no `on_item_click`, com o índice.

Os campos de `item_bindings` aparecem como o campo exibe: o `display_format`, o lógico pelo
`display_values` ("Sim"/"Não") e a data no formato do idioma.
