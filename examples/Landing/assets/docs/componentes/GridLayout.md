# GridLayout

![GridLayout](img/GridLayout.png)

Grade: os filhos em colunas de mesma largura (ou nas do `column_widths`), linha a linha. Com `columns` = 0 a quantidade de colunas acompanha a largura (cada uma com pelo menos `min_column_width`): a grade responsiva dos cartões. A altura da linha é a do filho mais alto dela (ou `row_height`, se > 0), nunca menos que `min_row_height`; com `fill_rows`, as linhas dividem a altura da grade.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Posição e tamanho

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `columns` | Colunas | inteiro | Quantas colunas; 0: as que couberem na largura (cada uma com `min_column_width`). |
| `min_column_width` | Largura mínima da coluna | número | A menor largura de uma coluna quando `columns` é 0. |
| `column_widths` | Largura das colunas | lista de números (separados por `;`) | A largura de cada coluna, em pontos, separadas por `;`; 0 (ou coluna sem número) divide com as outras o que sobra: `120;0` é uma coluna de 120 e outra com o resto. Vazio: todas iguais. Com `columns` 0, há uma coluna por número. |
| `gap` | Espaço entre itens | número | Espaço entre as colunas e entre as linhas. |
| `row_height` | Altura da linha | número | Altura fixa de cada linha; 0: a do filho mais alto dela. |
| `fill_rows` | Linhas preenchem a altura | lógico | As linhas dividem por igual a altura da grade (menos os `gap`), como as colunas dividem a largura; desligado (o padrão), cada linha tem a altura do conteúdo. |
| `min_row_height` | Altura mínima da linha | número | A menor altura de uma linha (0: sem mínimo). Com `fill_rows`, a grade baixa demais passa da altura em vez de espremer as linhas. |

## Em código

No form, o `GridLayout1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "GridLayout", "name": "GridLayout1" }
```

E o handler, um método do form (`self.GridLayout1` já é um `GridLayout`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("GridLayout1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
