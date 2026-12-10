### Excluir pergunta antes, e o teclado

O botão Excluir pergunta antes ("Excluir o registro atual?"); com `confirm_delete` desligado, exclui direto. O `before_action` vem antes da pergunta.
O `press` chamado por código não pergunta.

Como o `TDBNavigator`, o navegador nasce sem o foco: clicar num botão deixa o foco no campo que
está sendo editado (o Gravar grava o que foi digitado). Com `can_focus` e `tab_stop` ligados, o
Tab chega nele, as setas (ou Home e End) escolhem o botão e Enter ou Espaço o aciona. Apertar num botão e soltar em outro não aciona nenhum. Para leitores de tela,
cada botão aparece com o nome ("Primeiro", "Próximo", "Excluir"...) e desligado quando não se
aplica ao registro atual.

Com o `DataSource` desligado (`enabled = false`), todos os botões se desligam, e os controles
ligados ficam sem dados até ele voltar.
