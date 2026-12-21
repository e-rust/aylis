### O quadro

Pelo nome (o `invoke` dos roteiros e do MCP): `set_frame_bytes(dados, x, y, largura, altura)` (PNG ou JPEG em base64),
`clear_frame` e `set_shift(dx, dy)`, que já repintam. No Rust, depois de `set_frame`, chame
`ui.damage(id)`.
