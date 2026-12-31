# CalamineSheets

As planilhas pelo `calamine`, como componente: o provedor de planilhas padrão do `DocViewer` (sem provedor ligado, o visualizador já usa este).

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `CalamineSheets1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "CalamineSheets", "name": "CalamineSheets1" }
```

E o handler, um método do form (`self.CalamineSheets1` já é um `CalamineSheets`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("CalamineSheets1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o CalamineSheets

### CSV

O CSV abre em UTF-8 (com ou sem o BOM) ou, não sendo, em Windows-1252, o que o Excel em
português grava. O separador é o que mais aparece na primeira linha fora das aspas (`;`, `,` ou
a tabulação; no empate, `;`). Uma aspa que não fecha leva o resto do arquivo para a mesma
célula, como fazem as planilhas, sem erro.
