### Baixar para um arquivo

`download(url, path)` grava o corpo da resposta em `path`, por partes, sem passar o arquivo
inteiro pela memória. O `on_response` chega com o `file` preenchido e o `body` vazio. O arquivo só
aparece completo (até lá, ele é um `.part` ao lado), e só com uma resposta 2xx: num 404, o `body`
traz o texto do erro e nada é gravado. O `max_response_size` vale também aqui. No navegador não há
onde gravar, e o método devolve erro.

Em Rust, `aylis::platform::app_data_dir()` e `app_cache_dir()` dão as pastas do app em cada
sistema; pelo nome, são os métodos `data_dir()` e `cache_dir()` do `LocalStorage`.

### Os pedidos de uma tela que fechou

Com o `cancel_on_close`, fechar o form esquece os pedidos dele que esperam resposta: os handlers
não rodam mais. O servidor pode já ter recebido o pedido.
