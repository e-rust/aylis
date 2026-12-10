### Muitas linhas

A tabela não rola sozinha: as linhas que não cabem na altura ficam de fora. Para uma tabela
que cresce com os dados, ligue o `auto_size` (a altura acompanha as linhas) e ponha a tabela
dentro de um `ScrollBox`. Para muitos dados (centenas de linhas, ordenar, editar), use o
`DataGrid`, que é virtualizado.
