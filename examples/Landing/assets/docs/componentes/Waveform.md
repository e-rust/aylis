# Waveform

![Waveform](img/Waveform.png)

Onda de um áudio (mensagem de voz, gravação): barras com a intensidade de cada trecho, a parte já tocada em destaque. Arrastar dispara `on_change` (a posição nova, a cada passo); soltar, ou clicar, `on_seek` (em segundos), como no `SeekBar`. Com o foco, ← e → andam 5 s (com Shift, 10), Home e End vão às pontas.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `seek_bar` | Barra de posição | lógico | Barra de busca de player: trilho fino com o polegar e a onda embaixo, discreta (sem ela, a onda inteira é a barra, pintada até a posição). |
| `paused` | Pausado | lógico | Com `seek_bar`: pausado, o trilho e o polegar saem na cor do texto em vez do destaque. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `position` | Posição | número | A posição tocada, em segundos: a onda fica em destaque até ela. |
| `duration` | Duração | número | A duração do áudio, em segundos (a largura inteira da onda); 0: nada tocado em destaque. |
| `peaks` | Picos | lista de números (separados por `;`) | As intensidades de 0 a 1, uma por barra, separadas por `;` (`0.2;0.8;0.5`). Vazio: no designer, uma onda de exemplo; em execução, nada (até o app passar a verdadeira). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_seek` | o usuário soltou o arraste ou andou pelo teclado, com os segundos escolhidos, se a posição mudou | — |  |

## Em código

No form, o `Waveform1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Waveform", "name": "Waveform1", "on_change": "waveform1_change" }
```

E o handler, um método do form (`self.Waveform1` já é um `Waveform`):

```rust
impl FrmPrincipal {
    pub fn waveform1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::Waveform, valor: f64) {
        println!("{valor}");
    }
}
```

## Mais sobre o Waveform

### Os picos

`peaks` é a lista dos picos (0 a 1, separados por `;`), que vem do JSON ou do
código (`set_peaks`, `set_samples`). Sem picos, o designer mostra uma onda de exemplo e
o app em execução não desenha nada.

### Arrastar e teclado

`on_change` sai durante o arraste, a cada posição nova; `on_seek` sai uma vez, ao soltar (ou
no clique), e só se a posição mudou. Um arraste cancelado volta à posição de antes.

Com foco, ← e → andam 5 s (10 s com Shift), Home e End vão às pontas.
