# Export

Exporta os registros de um `DataSource` (na ordem e com o filtro que a tela mostra).

**Paleta:** Data · **componente não visual**

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `data_source` | Fonte de dados | componente | O `DataSource` dos registros exportados (na ordem e com o filtro da tela). |
| `provider` | Provedor | componente | Quem grava o arquivo (um provedor de exportação); sem ele, CSV. |
| `fields` | Campos | lista de textos (separados por `;`) | Os campos, separados por `;` (vazio: os visíveis, na ordem do dataset). |
| `sheet_name` | Nome da aba | texto | O nome da aba (onde o formato tem abas). No XLSX, os caracteres que o Excel não aceita (`[ ] : * ? / \`) viram `_` e o nome fica com até 31 caracteres. |
| `display_text` | Texto da tela | lógico | Os campos com texto próprio na tela (`on_get_text`, `edit_mask`, o lógico com `display_values`) saem como a tela mostra (`Masculino`, `123.456.789-01`, `Ativo`); desligado, sai o valor gravado (`M`, `12345678901`, `1`), para reimportar. |

## Em código

No form, o `Export1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Export", "name": "Export1" }
```

E o handler, um método do form (`self.Export1` já é um `Export`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Export1.sheet_name(ui);
        self.Export1.set_sheet_name(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o Export

### O que vai para o arquivo

Os registros saem na ordem e com o filtro da tela. Com `display_text` (ligado por padrão), os
campos com texto próprio na tela saem como a pessoa vê: o `on_get_text`, a `edit_mask`
(`123.456.789-01`) e o lógico com `display_values` ("Ativo"/"Inativo"); desligado, sai o
valor gravado, bom para reimportar. O campo `timestamp` sai no horário local, como a tela
mostra.

No XLSX, o que a planilha não guarda não derruba o arquivo: a data fora de 1900–9999 vai como
texto (`1850-01-01`), o texto com mais de 32.767 caracteres (o limite do Excel) é cortado, e o
`sheet_name` troca os caracteres que o Excel não aceita (`[ ] : * ? / \`) por `_` e fica com até
31 caracteres.
