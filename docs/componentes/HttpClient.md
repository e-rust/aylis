### Baixar para um arquivo

`download(url, path)` grava o corpo da resposta em `path`, por partes, sem passar o arquivo
inteiro pela memória. O `on_response` chega com o `file` preenchido e o `body` vazio. O arquivo só
aparece completo (até lá, ele é um `.part` ao lado), e só com uma resposta 2xx: num 404, o `body`
traz o texto do erro e nada é gravado. O `max_response_size` vale também aqui. No navegador não há
onde gravar, e o método devolve erro.

Com o `resume_downloads`, um download interrompido continua de onde parou na próxima vez que você o pedir.
Se o arquivo mudou no servidor, ou se o servidor não sabe continuar, ele recomeça do zero sozinho.

Em Rust, `aylis::platform::app_data_dir()` e `app_cache_dir()` dão as pastas do app em cada
sistema; pelo nome, são os métodos `data_dir()` e `cache_dir()` do `LocalStorage`.

### Por que falhou

O `error_kind` do resultado diz o tipo da falha, para o código decidir sem ler a mensagem: `network` (sem
rede), `timeout` (demorou), `tls` (o certificado), `status` (o servidor respondeu com erro), `cancelled`,
`too_large`, `invalid` ou `file`. Em Rust, `fetch` e `http` devolvem um `HttpError` com o mesmo tipo.

### Montar o endereço

Não junte textos à mão: um espaço, um `&` ou um acento no valor quebraria o endereço. O
`build_url(url, params)` escreve os parâmetros do jeito certo, e o `percent_encode(texto)`, um pedaço só.

### Os pedidos de uma tela que fechou

Com o `cancel_on_close`, fechar o form esquece os pedidos dele que esperam resposta: os handlers
não rodam mais. O servidor pode já ter recebido o pedido.
