# BottomSheet

![BottomSheet](img/BottomSheet.png)

Folha que sobe do rodapé (o `v-bottom-sheet`, a "sheet" do iOS): um contêiner com cantos de cima arredondados e a alça; aparece com `open` (na altura `sheet_height`). Com `detents` (alturas: frações do pai, como `0.4;0.9`, ou pontos), arrastar a alça muda a altura e solta encaixando na mais perto; puxar bem para baixo fecha (`on_close`). Coloque os controles dentro.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `open` | Aberto | lógico | Aberta (aparece); fechada, some. |
| `detents` | Alturas de parada | lista de números (separados por `;`) | As alturas de encaixe ao arrastar a alça, separadas por `;`: até 1 é fração do pai (`0.4;0.9`), acima são pontos. Vazio: a alça não muda a altura. |
| `light_dismiss` | Fecha com clique fora | lógico | Aberta, fecha também com o clique fora dela (a folha modal); o Esc fecha sempre que o foco está nela. Desligado por padrão. |
| `modal` | Modal | lógico | Aberta, fica por cima do form inteiro, com o fundo escurecido, em vez de encaixada embaixo do conteúdo (o que está atrás não recebe o clique nem o foco). Com `light_dismiss`, o clique no fundo e o Esc fecham. |
| `animated` | Animado | lógico | Entra e sai deslizando. |

### Posição e tamanho

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `sheet_height` | Altura da folha | número | A altura da folha aberta, em pontos. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_close` | o form fechou | Ao fechar |  |

## Em código

No form, o `BottomSheet1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "BottomSheet", "name": "BottomSheet1", "on_close": "bottom_sheet1_close" }
```

E o handler, um método do form (`self.BottomSheet1` já é um `BottomSheet`):

```rust
impl FrmPrincipal {
    pub fn bottom_sheet1_close(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.BottomSheet1.open(ui);
        self.BottomSheet1.set_open(ui, !atual);
    }
}
```
