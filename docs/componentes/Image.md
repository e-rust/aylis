### Arquivo do disco e bytes

A propriedade `image` é um arquivo do projeto (`assets/images/logo.png`): o form não aponta
para uma pasta da máquina de quem desenhou. Um arquivo do disco ou uma imagem na memória (a
capa embutida numa música, uma foto baixada) vêm pelo código:

```rust
self.imgCapa.set_image_file(ui, "/home/ana/Música/capa.jpg")?;
self.imgCapa.set_image_bytes(ui, &bytes);
let fundo = self.imgCapa.dominant_color(ui)?; // a cor mais comum, para o degradê
```

Pelo nome (o `invoke` dos roteiros e do MCP), o `set_image_bytes` recebe os bytes em base64. Um `image` que não está
no projeto avisa na saída da IDE (no app compilado para depurar).

### Imagens só na memória, pelo caminho

Uma imagem colada, baixada ou gerada, que nunca vira arquivo, pode ganhar um caminho na memória
do app. Daí em diante, todo controle que lê esse caminho como arquivo do projeto mostra os
bytes guardados: o `image` deste componente, a imagem de um `Markdown` (`![](anexos/1.png)`), o
`AnimatedImage`.

```rust
ui.put_resource("anexos/1.png", bytes);   // antes de pôr o caminho no controle
self.imgAnexo.set_image(ui, "anexos/1.png");
// ...
ui.remove_resource("anexos/1.png");       // quando a conversa fecha
```

A memória é do app: o Aylis não tira sozinho o que foi guardado.
Para trocar uma imagem que já está na tela, use outro caminho (o controle guarda a que já leu).

### Desenhar por cima da imagem

`set_overlay` recebe uma função que desenha em **pixels da imagem**: o canto de cima, à esquerda, é o
(0, 0). O `fit`, o zoom e o deslocamento já vêm aplicados, e uma marca fica no mesmo lugar da foto
quando a pessoa aproxima ou arrasta.

```rust
ImageView::set_overlay(ui, self.imgFoto.id, |canvas, ctx, space| {
    let line = 2.0 / space.scale.x; // dois pontos da tela em qualquer zoom
    canvas.stroke_rect(RectF::new(120.0, 80.0, 60.0, 40.0), 0.0, &Stroke::new(ctx.theme.color("primary"), line));
});
```

Mudou o que a função desenha: `ui.damage(self.imgFoto.id)`. Para o clique, `to_image` leva um ponto do
controle para a imagem, e `to_view` traz de volta; `image_rect` é o lugar que ela ocupa. O
`on_transform` avisa do zoom e do deslocamento, para acompanhar com outro controle.
