# Svg

![Svg](img/Svg.png)

Imagem SVG desenhada como vetor. `source` é o arquivo no projeto (`assets/images/logo.svg`); `color` é o `currentColor` (sem ela, a cor de texto do tema: ícones em SVG acompanham o tema claro e o escuro).

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `source` | Origem | texto | O arquivo SVG no projeto (`assets/images/logo.svg`). |
| `color` | Cor | cor | A cor do `currentColor` do SVG; sem cor, a cor de texto do tema. |
| `fit` | Ajuste | um de: `contain`, `cover`, `stretch`, `center`, `original` | Como a imagem ocupa o controle: caber inteira, cobrir, esticar... |
| `highlight` | Destacar | lista de textos (`["a", "b"]`) | Os `id` dos elementos pintados com `highlight_color`; vazio: nenhum. |
| `highlight_color` | Cor de destaque da área | cor | A cor dos elementos do `highlight`; sem cor, a cor de destaque do tema. |
| `zoom_to` | Aproximar até | texto | O `id` do elemento cuja área é mostrada (o município dentro do mapa); vazio: o SVG inteiro. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `loaded` | lógico | Há uma imagem para mostrar: a do `set_svg` ou o arquivo do `source`, que já abriu. O arquivo é lido na primeira vez que o controle aparece: antes disso, `false`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `Svg1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Svg", "name": "Svg1", "on_error": "svg1_error" }
```

E o handler, um método do form (`self.Svg1` já é um `Svg`):

```rust
impl FrmPrincipal {
    pub fn svg1_error(&mut self, _ui: &mut Ui, _sender: crate::generated::Svg, valor: String) {
        println!("{valor}");
    }
}
```
