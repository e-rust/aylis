# TimeAndSales

![TimeAndSales](img/TimeAndSales.png)

Times & trades: os negócios do mais novo para o mais velho, verde na compra e vermelho na venda, em negrito a partir de `big_size`. O método `add` acrescenta e `clear` limpa (pelo nome; no Rust, também `TimeAndSales::add`). A roda, as setas, PgUp, PgDn, Home e End percorrem a lista; o clique e o Enter disparam o `on_trade_click` com o negócio. Enquanto a lista está rolada, os negócios novos não tiram do lugar o que se está lendo.

**Paleta:** Trader · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `big_size` | Volume grande | número | A partir desta quantidade o negócio aparece em negrito. |
| `decimals` | Casas decimais | inteiro | Casas decimais dos preços. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_rows` | Máximo de linhas | inteiro | Quantos negócios a lista guarda; os mais velhos saem. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_trade_click` | o clique num negócio, ou Enter com ele escolhido, com o negócio | Ao clicar no negócio |  |

## Em código

No form, o `TimeAndSales1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TimeAndSales", "name": "TimeAndSales1", "on_trade_click": "time_and_sales1_trade_click" }
```

E o handler, um método do form (`self.TimeAndSales1` já é um `TimeAndSales`):

```rust
impl FrmPrincipal {
    pub fn time_and_sales1_trade_click(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TimeAndSales1: on_trade_click");
    }
}
```

## Mais sobre o TimeAndSales

### Os negócios pelo código

O método `add` (`time`, `price`, `size`, `buy`) acrescenta um negócio no topo, e `clear` limpa
a lista. Os mais velhos saem depois de `max_rows`.
