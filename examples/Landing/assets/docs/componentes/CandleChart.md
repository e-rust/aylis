# CandleChart

![CandleChart](img/CandleChart.png)

Gráfico de candles (OHLC) com volume, indicadores e ferramentas de desenho.

**Paleta:** Trader · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `lower` | Indicador de baixo | um de: `none`, `volume`, `rsi`, `macd` | O painel de baixo: `none`, `volume`, `rsi` ou `macd`. |
| `volume_profile` | Perfil de volume | lógico | Mostra o volume por faixa de preço, em barras da direita para dentro. |
| `decimals` | Casas decimais | inteiro | Casas decimais dos preços. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `indicators` | Indicadores | lista de `PriceIndicator` | Os indicadores sobre o preço, em JSON (`PRICE_INDICATOR`): `[{"kind": "sma", "period": 20}]`. |
| `draw_mode` | Modo de desenho | um de: `pan`, `trend`, `fibonacci` | O que arrastar faz: `pan` (anda no tempo), `trend` (desenha uma linha de tendência) ou `fibonacci` (desenha uma retração). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `data` | lista de `Candle` | O último JSON dado ao `data` (`CANDLE`); depois de um `push`, o `get_prop("data")` refaz o texto a partir dos candles. |
| `drawings` | lista de `CandleDrawing` | Os desenhos feitos sobre o gráfico (linhas, retas, Fibonacci), em JSON: grave este texto e devolva-o para mostrá-los de novo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_drawing` | — | — |  |

## Em código

No form, o `CandleChart1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CandleChart", "name": "CandleChart1", "on_drawing": "candle_chart1_drawing" }
```

E o handler, um método do form (`self.CandleChart1` já é um `CandleChart`):

```rust
impl FrmPrincipal {
    pub fn candle_chart1_drawing(&mut self, _ui: &mut Ui, _sender: crate::generated::CandleChart, valor: i64) {
        println!("{valor}");
    }
}
```

## Mais sobre o CandleChart

### Os candles e os desenhos

O `data` lido dá os candles de agora, inclusive os que chegaram pelo `push`. O método `push`
(`time`, `open`, `high`, `low`, `close`, `volume`) acrescenta um candle ou atualiza o último,
quando o `time` é o mesmo. Esvaziar o `data` limpa o gráfico.

Os desenhos do usuário (linhas de tendência e retrações de Fibonacci) ficam em `drawings`, em
JSON (`[{"kind": "trend", "from_index": 10, "from_price": 30.5, "to_index": 40, "to_price":
32}]`), e `clear_drawings` apaga todos.
