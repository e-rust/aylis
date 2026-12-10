### Os preços pelo backend

O método `update` (`symbol`, `last`, `change_pct`) muda o preço de um ativo, em qualquer
linguagem. Um ativo que não estava na lista entra nela e no `symbols`.

### Rolar e teclado

A roda rola a lista. Com o foco, ↑, ↓, PgUp, PgDn, Home e End escolhem o ativo e disparam o
`on_select`.
