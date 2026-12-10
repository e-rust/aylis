# ColorEdit

![ColorEdit](img/ColorEdit.png)

Campo de cor (o `v-color-input`): amostra, o `#rrggbb` e a seta.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `alpha` | Transparência (alfa) | lógico | O seletor que abre mostra a faixa de transparência (sem ela, a cor fica opaca). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `color` | Cor | cor | A cor escolhida. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ColorEdit1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ColorEdit", "name": "ColorEdit1", "on_change": "color_edit1_change" }
```

E o handler, um método do form (`self.ColorEdit1` já é um `ColorEdit`):

```rust
impl FrmPrincipal {
    pub fn color_edit1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ColorEdit1.alpha(ui);
        self.ColorEdit1.set_alpha(ui, !atual);
    }
}
```

## Mais sobre o ColorEdit

### O seletor, o teclado e o `#hex`

- O clique no campo abre o `ColorPicker` embaixo dele. Sem lugar embaixo, abre em cima; sem lugar
  inteiro em nenhum dos lados, fica do lado com mais lugar, deslizado para dentro da janela
  (cobrindo o campo). Na horizontal, também fica dentro da janela.
- Fecha ao clicar de novo no campo, ao clicar fora (no fundo do form, num rótulo) e ao sair do
  campo.
- **Teclado:** Enter, Espaço, F4 e Alt+↓ abrem; Enter e Alt+↑ fecham com a cor escolhida; Esc
  fecha e volta à cor de quando o seletor abriu.
- **Digitar a cor:** o `#hex` do campo é editável. Digite ou cole `#RRGGBB`, `#RGB` e, com
  `alpha`, `#RRGGBBAA` (o `#` é opcional). O valor vale ao teclar Enter, ao abrir o seletor e ao
  sair do campo; um texto que não é cor não muda nada e volta ao valor de antes.
- O `on_change` só vem quando a cor muda, com o `#hex` (o Esc que volta à cor de antes também
  avisa, com a cor de volta).
