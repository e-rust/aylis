# SeekBar

![SeekBar](img/SeekBar.png)

Barra de reprodução de mídia: posição, trecho já carregado (`buffered`), marcas (`markers`, em segundos: "12.5;30") e, sob o mouse, o horário naquele ponto. Arrastar dispara `on_change` (posição nova, a cada movimento) e soltar `on_seek`.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_time` | Mostra o tempo | lógico | Mostra, sob o mouse, o horário daquele ponto. |
| `show_labels` | Mostrar os tempos | lógico | O tempo atual à esquerda e o total à direita da barra (todo player mostra; antes eram dois `Label` à parte; o relatório do player de música, 21/11). Desligado: como antes. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `position` | Posição | número | Em segundos. |
| `duration` | Duração | número | A duração da mídia, em segundos: o fim da barra. |
| `buffered` | Carregado | número | Até onde a mídia já carregou, em segundos (o trecho mais claro); 0: nada. |
| `markers` | Marcadores | lista de números (separados por `;`) | Marcas na barra, em segundos, separadas por `;` (`12.5;30`); vazio: nenhuma. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_seek` | o usuário soltou o arraste ou andou pelo teclado, com os segundos escolhidos: busque no player aqui | — |  |

## Em código

No form, o `SeekBar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SeekBar", "name": "SeekBar1", "on_change": "seek_bar1_change" }
```

E o handler, um método do form (`self.SeekBar1` já é um `SeekBar`):

```rust
impl FrmPrincipal {
    pub fn seek_bar1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::SeekBar, valor: f64) {
        println!("{valor}");
    }
}
```
