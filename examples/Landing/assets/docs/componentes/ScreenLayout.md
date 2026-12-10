# ScreenLayout

![ScreenLayout](img/ScreenLayout.png)

As telas na posição real (como o "Configurações de vídeo" do sistema), escaladas para caber na caixa, cada uma com a prévia e a marca no canto: o clique marca ou desmarca e dispara `on_change` com o `id` da tela (`ScreenLayout::is_enabled` diz o novo estado). `locked` não deixa mudar (durante a gravação).

**Paleta:** Media · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `locked` | Travado | lógico | Travado: o clique não marca nem desmarca as telas (durante a gravação). |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `screens` | Telas | lista de `ScreenRecord` | As telas, em JSON: `[{"id", "name", "x", "y", "width", "height", "enabled", "camera"}]` (pixels da área de trabalho). Marcar uma tela com o mouse atualiza o `enabled` daqui. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `ScreenLayout1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ScreenLayout", "name": "ScreenLayout1", "on_change": "screen_layout1_change" }
```

E o handler, um método do form (`self.ScreenLayout1` já é um `ScreenLayout`):

```rust
impl FrmPrincipal {
    pub fn screen_layout1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ScreenLayout1.locked(ui);
        self.ScreenLayout1.set_locked(ui, !atual);
    }
}
```

## Mais sobre o ScreenLayout

### As telas

`screens` é a lista das telas (id, nome, posição, tamanho, `enabled` e `camera`), que vem do
JSON, do protocolo ou do código (`set_screens` no Rust). A miniatura de cada uma chega por
`set_image_bytes(id, dados)` (PNG ou JPEG em base64) ou `set_image_file(id, caminho)`.

### Teclado

Com foco, as setas e Home/End escolhem a tela e Espaço liga ou desliga a escolhida (com
`locked`, não muda).
