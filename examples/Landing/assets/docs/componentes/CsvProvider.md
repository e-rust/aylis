# CsvProvider

CSV (o padrão do `Export`): `separator` entre as colunas (`;`, o que o Excel em português abre direto), a vírgula decimal (`decimal_comma`) e o BOM do UTF-8 (para o Excel mostrar os acentos). Um número com o separador dentro (a vírgula decimal com `separator` = `,`) sai entre aspas; NaN e infinito saem como célula vazia.

**Paleta:** Providers · **componente não visual**

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `separator` | Separadores | texto | O que vai entre as colunas (`;`, o que o Excel em português abre direto; `,`; `\t`, a tabulação). |
| `decimal_comma` | Vírgula decimal | lógico | Os números com vírgula decimal (`1234,5`); desligado, com ponto. |
| `bom` | Marca BOM (UTF-8) | lógico | Começa o arquivo com o BOM do UTF-8, para o Excel mostrar os acentos. |
| `header` | Linha de títulos | lógico | A primeira linha com os títulos. |
| `escape_formulas` | Escapar fórmulas | lógico | O texto que começa com `=`, `+`, `-` ou `@` ganha um `'` na frente, para a planilha não o executar como fórmula (a injeção de CSV). Ligado por padrão; desligado, o texto sai exatamente como está. |

## Em código

No form, o `CsvProvider1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CsvProvider", "name": "CsvProvider1" }
```

E o handler, um método do form (`self.CsvProvider1` já é um `CsvProvider`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.CsvProvider1.separator(ui);
        self.CsvProvider1.set_separator(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o CsvProvider

### O que sai no arquivo

O `separator` aceita `\t` digitado (no Object Inspector ou no JSON) como a tabulação. Um número
com o separador dentro sai entre aspas (`1,5` com `separator` = `,` e a vírgula decimal ligada
vira `"1,5"`), e NaN e infinito saem como célula vazia.

Com `escape_formulas` (ligado por padrão), o texto que começa com `=`, `+`, `-` ou `@` ganha um
`'` na frente: a planilha mostra o texto em vez de executar uma fórmula vinda dos dados (a
injeção de CSV). Desligue para exportar o texto exatamente como está, quando o arquivo não vai
para uma planilha.
