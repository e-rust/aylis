### Apagar pelo teclado

Delete (ou Backspace) apaga o que está selecionado. Num cabo, ele sai e o `on_cable_delete`
avisa. Num nó, o `on_node_delete` pergunta antes, com o id do nó: se o handler recusar
(`ui.refuse`), o nó fica; se aceitar (ou não houver handler), o nó sai com os cabos dele.
