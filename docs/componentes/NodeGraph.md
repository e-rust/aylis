### Apagar pelo teclado

Delete (ou Backspace) apaga o que está selecionado. Num cabo, ele sai e o `on_cable_delete`
avisa. Num nó, o `on_node_delete` pergunta antes, com o id do nó: se o handler recusar
(`ui.refuse`), o nó fica; se aceitar (ou não houver handler), o nó sai com os cabos dele.

### Receber a lista nova sem perder o lugar

`sync(nodes, cables)` compara a lista nova com a de agora: entra o que é novo, sai o que sumiu, e o
resto continua com a posição, a seleção, o nível e o arrasto em andamento. É o que usar quando os nós
vêm de um servidor ou do sistema a cada poucos segundos. Trocar as propriedades `nodes` e `cables`
recomeça do zero.
