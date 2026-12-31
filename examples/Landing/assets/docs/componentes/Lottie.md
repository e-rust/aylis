# Lottie

![Lottie](img/Lottie.png)

Animação Lottie (o JSON do After Effects/Bodymovin). Desenha vetor: nítida em qualquer tamanho, em qualquer renderizador.

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `source` | Origem | texto | A animação: `"noto:fogo"` (do pacote de animações da IDE) ou um caminho no projeto (`assets/lottie/carregando.json`). |
| `fit` | Ajuste | um de: `contain`, `cover`, `stretch`, `center`, `original` | Como a animação ocupa o controle: caber inteira, cobrir, esticar... |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `playing` | Tocando | lógico | A animação anda; desligado, fica parada na `position`. |
| `repeat` | Repetir | lógico | Recomeça ao chegar ao fim; desligado, toca uma vez e para no último quadro. |
| `speed` | Velocidade | número | Velocidade (1 = normal, 2 = o dobro). |
| `position` | Posição | número | O ponto da animação, em segundos: onde ela fica parada e de onde começa a tocar. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_end` | a animação chegou ao fim, sem o `repeat`: ela para no último quadro | — |  |
| `on_error` | a `source` não existe no projeto ou não é uma animação Lottie, com o motivo (uma vez por `source`) | Ao falhar |  |

## Em código

No form, o `Lottie1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Lottie", "name": "Lottie1", "on_end": "lottie1_end" }
```

E o handler, um método do form (`self.Lottie1` já é um `Lottie`):

```rust
impl FrmPrincipal {
    pub fn lottie1_end(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.Lottie1.position(ui);
        self.Lottie1.set_position(ui, atual + 1.0);
    }
}
```

## Mais sobre o Lottie

### Tocar e parar

Desligar o `playing` deixa a animação onde está: a `position` passa a ser esse ponto, e ligar
de novo continua dali. Sem `repeat`, no fim o `playing` desliga, a `position` fica no último
quadro e o `on_end` avisa (para encadear animações ou fechar uma tela de abertura).
