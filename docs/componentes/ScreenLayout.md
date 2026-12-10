### As telas

`screens` é a lista das telas (id, nome, posição, tamanho, `enabled` e `camera`), que vem do
JSON, do protocolo ou do código (`set_screens` no Rust). A miniatura de cada uma chega por
`set_image_bytes(id, dados)` (PNG ou JPEG em base64) ou `set_image_file(id, caminho)`.

### Teclado

Com foco, as setas e Home/End escolhem a tela e Espaço liga ou desliga a escolhida (com
`locked`, não muda).
