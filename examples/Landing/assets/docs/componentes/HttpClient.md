# HttpClient

Um cliente HTTP (componente não visual). `base_url` é o começo dos endereços relativos; `headers` vão em todo pedido (o `Authorization`, o `Accept`); `request_timeout` (o pedido inteiro), `connect_timeout` (só conectar), `max_response_size` e `max_redirects` são os limites; `allow_http` aceita `http://` para fora deste computador (desligado: só `https://`).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `base_url` | Endereço base | texto | O começo dos endereços relativos (`https://api.exemplo.com/v1`). |
| `headers` | Cabeçalhos | lista de `HttpHeader` | Os cabeçalhos de todo pedido (a lista de `{name, value}`). |
| `request_timeout` | Prazo do pedido | duração (ms) | O prazo de cada pedido, em milissegundos (0: sem prazo). |
| `connect_timeout` | Tempo limite para conectar | duração (ms) | O prazo só para conectar ao servidor, em milissegundos (0: só o `request_timeout`): o servidor fora do ar falha logo, sem encurtar o download grande. |
| `max_response_size` | Maior resposta | inteiro | A maior resposta aceita, em bytes. |
| `max_redirects` | Máximo de redirecionamentos | inteiro | Quantos redirecionamentos seguir (0: nenhum). |
| `allow_http` | Aceitar HTTP sem TLS | lógico | Aceita `http://` sem TLS para fora deste computador. |
| `cancel_on_close` | Cancelar ao fechar o form | lógico | Ao fechar o form, cancela os pedidos que esperam resposta (nem o `on_response` nem o `on_error` chegam). Desligado, eles chegam com o form fechado. Não vale para o `fetch`. |
| `resume_downloads` | Continuar downloads | lógico | Continua um `download` interrompido, em vez de começar de novo: o que já chegou fica em `<arquivo>.part`. Não vale no navegador nem com um provedor do app. |
| `proxy` | Proxy | um de: `system`, `none`, `custom` | Por onde os pedidos saem (o proxy do sistema, direto ou o do `proxy_url`). |
| `proxy_url` | Endereço do proxy | texto | O endereço do proxy do `proxy: custom` (`http://10.0.0.1:3128`; com `usuário:senha@` se ele pedir). |
| `provider` | Provedor | componente | O provedor (vazio: o do Aylis). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `busy` | lógico | Há pedidos esperando resposta. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_response` | a resposta chegou inteira (também a de erro do servidor: confira o status) | — |  |
| `on_error` | o pedido não chegou ao servidor ou a resposta não veio (sem rede, o prazo), com o motivo | Ao falhar |  |
| `on_progress` | o andamento mudou | — |  |

## Em código

No form, o `HttpClient1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "HttpClient", "name": "HttpClient1", "on_response": "http_client1_response" }
```

E o handler, um método do form (`self.HttpClient1` já é um `HttpClient`):

```rust
impl FrmPrincipal {
    pub fn http_client1_response(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let busy = self.HttpClient1.busy(ui);
        println!("busy: {busy}");
    }
}
```

## Mais sobre o HttpClient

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
