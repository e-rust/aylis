### O formato é texto

O `format` é texto, e não uma lista fixa, porque quem decide os formatos é o provedor ligado
em `provider`: o padrão do Aylis sabe `code128`, `ean13`, `ean8`, `upca`, `code39`, `itf` e
`qr`, e outro provedor pode trazer outros. Um formato que o provedor não conhece aparece como
erro no próprio controle, com a lista dos que ele sabe.
