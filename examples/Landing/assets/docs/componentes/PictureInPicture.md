# PictureInPicture

Picture-in-Picture: o app numa janela pequena por cima dos outros, como a chamada de vídeo que continua ao sair do app. `active` deixa o app ir para a janela pequena (ligue durante a chamada e desligue ao encerrar); com `auto_enter`, ele vai sozinho quando o usuário sai do app (o botão de início, o gesto); `enter()` vai na hora. A janela tem a proporção `aspect_width`:`aspect_height` (um dos dois em 0: a da janela; o Android aceita de 1:2,39 a 2,39:1, e o que passar disso fica no limite).

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | O app pode ir para a janela pequena (ligue durante a chamada ou o vídeo). |
| `auto_enter` | Entrar ao sair do app | lógico | Vai sozinho para a janela pequena quando o usuário sai do app. |
| `aspect_width` | Proporção: largura | inteiro | A largura da proporção da janela pequena (16 de 16:9); 0: a proporção da janela. |
| `aspect_height` | Proporção: altura | inteiro | A altura da proporção da janela pequena (9 de 16:9); 0: a proporção da janela. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `entered` | lógico | Está na janela pequena agora. |
| `supported` | lógico | O aparelho tem a janela pequena (sabido depois de o componente aplicar, no primeiro timer). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `PictureInPicture1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "PictureInPicture", "name": "PictureInPicture1", "on_change": "picture_in_picture1_change" }
```

E o handler, um método do form (`self.PictureInPicture1` já é um `PictureInPicture`):

```rust
impl FrmPrincipal {
    pub fn picture_in_picture1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::PictureInPicture, valor: bool) {
        println!("{valor}");
    }
}
```
