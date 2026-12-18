### Arquivo do disco e bytes

A propriedade `image` é um arquivo do projeto (`assets/images/logo.png`): o form não aponta
para uma pasta da máquina de quem desenhou. Um arquivo do disco ou uma imagem na memória (a
capa embutida numa música, uma foto baixada) vêm pelo código:

```rust
self.imgCapa.set_image_file(ui, "/home/ana/Música/capa.jpg")?;
self.imgCapa.set_image_bytes(ui, &bytes);
let fundo = self.imgCapa.dominant_color(ui)?; // a cor mais comum, para o degradê
```

Nas outras linguagens, o `set_image_bytes` recebe os bytes em base64. Um `image` que não está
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

Nas outras linguagens, `put_resource(caminho, bytes)` e `remove_resource(caminho)` do cliente
(`putResource`/`PutResource`). A memória é do app: o Aylis não tira sozinho o que foi guardado.
Para trocar uma imagem que já está na tela, use outro caminho (o controle guarda a que já leu).
