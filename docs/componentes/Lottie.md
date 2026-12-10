### Tocar e parar

Desligar o `playing` deixa a animação onde está: a `position` passa a ser esse ponto, e ligar
de novo continua dali. Sem `repeat`, no fim o `playing` desliga, a `position` fica no último
quadro e o `on_end` avisa (para encadear animações ou fechar uma tela de abertura).
