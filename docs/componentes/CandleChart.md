### Os candles e os desenhos em todas as linguagens

O `data` lido dá os candles de agora, inclusive os que chegaram pelo `push`. O método `push`
(`time`, `open`, `high`, `low`, `close`, `volume`) acrescenta um candle ou atualiza o último,
quando o `time` é o mesmo. Esvaziar o `data` limpa o gráfico.

Os desenhos do usuário (linhas de tendência e retrações de Fibonacci) ficam em `drawings`, em
JSON (`[{"kind": "trend", "from_index": 10, "from_price": 30.5, "to_index": 40, "to_price":
32}]`), e `clear_drawings` apaga todos.
