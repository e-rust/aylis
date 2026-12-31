# ApiServer

O servidor HTTP da API (console e serviço). Com `active`, atende as rotas de todos os `ApiModule` dos DataModules abertos.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Liga o servidor (fora do designer); desligado, ele termina os pedidos em andamento e para. |
| `port` | Porta | inteiro | A porta; 0: uma livre (o endereço fica em `url`). |
| `allow_network` | Atender a rede | lógico | Ouve na rede. Desligado (o padrão), só este computador alcança a API. |
| `address` | Endereço | texto | O IP em que ouve; vazio: `127.0.0.1` ou, com `allow_network`, todos. |
| `base_path` | Começo do caminho | texto | O começo de todos os caminhos (`/api/v1`). |
| `case_insensitive_paths` | Caminho sem diferenciar maiúsculas | lógico | Acha a rota sem diferenciar maiúsculas na parte fixa do caminho (`/tsmecm/t07u` acha `/TSMECM/T07U`); o valor de um `{parâmetro}` chega como veio. Cada módulo pode mudar. |
| `case_insensitive_params` | Parâmetros sem diferenciar maiúsculas | lógico | O nome dos parâmetros da query e do formulário sem diferenciar maiúsculas (`?TOP=` vale pelo `top`). Cada módulo e cada parâmetro podem mudar. |
| `compression` | Compactação | um de: `gzip`, `brotli`, `none` | Como vão as respostas de texto a partir de 1 KB, para quem aceita: `gzip`, `brotli` (menor; quem não o aceita recebe gzip) ou `none`. Vale para o site do `ApiFiles`, com os arquivos já compactados na publicação (`app.js.br`, ao lado do original), e para as rotas. O navegador só aceita o Brotli por HTTPS e no próprio computador. O módulo, a rota e a tabela podem mudar. |
| `compress_responses` | Compactar respostas | lógico | Compacta também as respostas das rotas, e não só o site. O módulo, a rota e a tabela podem mudar. |
| `health_path` | Caminho da saúde | texto | O caminho em que o Docker ou o balanceador pergunta se está tudo bem (`/health`), fora do `base_path`: 200, ou 503 com um dos bancos fora do ar. `/health/live` diz só se o programa está de pé. Não conta no limite nem no registro. Vazio: não há. |
| `metrics` | Contar métricas | lógico | Conta os pedidos, os tempos e os bytes de cada rota (o `ctx.metrics()` e o `metrics_path`). |
| `metrics_path` | Caminho das métricas | texto | O caminho em que as métricas saem no formato do Prometheus (`/metrics`), fora do `base_path`; vazio: não saem. Sem o `metrics_token_env`, só este computador as lê. |
| `metrics_days` | Guardar métricas por (dias) | inteiro | Guarda as métricas de cada minuto no banco por estes dias (as tabelas `aylis_api_metrics` e `aylis_api_statements`); 0: não guarda. Precisa do `metrics` e do `database`. |
| `multi_instance` | Várias cópias no ar | lógico | Várias cópias do programa atendem a mesma API (o Docker com réplicas): as travas, os limites das rotas, os pedidos repetidos e as sessões passam a valer entre todas, pelo banco. |
| `on_error_response` | Formatar os erros | texto | A função do fonte que escreve as respostas de erro no formato do app (`fn(&ApiError, &ApiContext) -> Result<ApiResponse, ApiError>`): as do próprio Aylis (os parâmetros, 401, 403, 404, 405, 413, 415, 429, 503, 504) e os `Err` dos handlers. O `ApiError` diz o status, a mensagem, o tipo (`kind()`) e cada parâmetro errado com a regra que falhou. Vazia: o `application/problem+json`. Se ela falhar, vai o `problem+json`, e a falha vai para o log. |
| `stats_path` | Caminho das estatísticas | texto | O caminho da página das estatísticas (`/stats`), fora do `base_path`: os pedidos, os tempos, os erros e os comandos do banco. Precisa do `metrics`. Quem a vê é o `stats` que diz. Vazio: não há página. |
| `stats_page` | Pasta da página das estatísticas | texto | A página das estatísticas feita por você, como no `docs_page` (`assets/stats`). Vazio: a pronta. |
| `stats_file` | Arquivo das estatísticas | texto | O arquivo SQLite em que as estatísticas ficam guardadas, ao lado do executável. Vazio: `data/<programa>-stats.db`. No Docker, ponha-o num volume. |
| `stats_days` | Dias de estatísticas | inteiro | Por quantos dias as estatísticas ficam guardadas (os números, e as chamadas com o IP e o usuário); 0: nada é gravado, e a página mostra só o que houve desde que a API ligou. |
| `stats_calls` | Chamadas guardadas por rota | inteiro | Quantas chamadas de cada rota ficam guardadas, as últimas, com o IP, o usuário e o tempo; 0: nenhuma. |
| `log` | Registrar os pedidos | lógico | Escreve uma linha por pedido na saída do programa (método, caminho, status, tempo). Num pico que o terminal não acompanha, as linhas a mais são contadas e não escritas. |

### Cache

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `cache_size` | Memória do cache (bytes) | inteiro | A memória para as respostas guardadas (o `cache_time` das rotas), em bytes, em cada cópia do programa. Cheia, saem as usadas há mais tempo; uma resposta de mais de um quarto dela não é guardada. 0: nada fica guardado. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `database` | Banco de dados | componente | O banco das rotas (o `ctx.db()`), das métricas guardadas e do `multi_instance`. Vazio, com um `Database` só nos DataModules abertos, é ele. |

### Documentação

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | O nome da API na documentação (vazio: o do componente). |
| `version` | Versão | texto | A versão da API na documentação (vazia: 1.0.0). |
| `description` | Descrição | texto | O texto do alto da documentação: o que a API faz e como começar. |
| `error_schema` | Esquema dos erros | texto | O JSON Schema do corpo dos erros na documentação (o formato do `on_error_response`, como `application/json`). Vazio: o do `problem+json`. |
| `docs` | Quem vê a documentação | um de: `local`, `public`, `off` | Quem vê a página da documentação, com todas as rotas e o teste delas. Nasce só para este computador. |
| `docs_path` | Caminho da documentação | texto | O caminho da página, fora do `base_path`; o OpenAPI (Swagger) fica em `openapi.json` dentro dele. Vazio: não há página. |
| `docs_page` | Pasta da página da documentação | texto | A página da documentação feita por você: a pasta dos `assets` com o projeto web publicado (`assets/docs`). Vazio: a pronta. |

### Limites

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_body` | Maior corpo (bytes) | inteiro | O maior corpo aceito, em bytes. |
| `request_timeout` | Prazo do pedido | duração (ms) | Quanto um pedido pode demorar, com a leitura do corpo e a espera na fila. No envio e no recebimento de arquivos, quanto a conexão pode ficar sem andar. |
| `max_connections` | Máximo de conexões | inteiro | Conexões abertas ao mesmo tempo; as outras esperam. |
| `max_sockets` | Máximo de conexões abertas | inteiro | Conexões das rotas que ficam abertas (WebSocket e eventos) ao mesmo tempo, em cada cópia do programa; passando disso, 503. Não contam no `max_connections`. |
| `sockets_per_user` | Conexões abertas por usuário | inteiro | Conexões abertas ao mesmo tempo de cada usuário, em cada cópia; 0: sem limite. Numa rota pública não há usuário: só o `max_sockets` vale. |
| `socket_ping` | Conferir as conexões abertas a cada | duração (ms) | De quanto em quanto tempo conferir se quem está ligado ainda está lá. Mantém viva também a conexão que passa por um proxy: deixe menor que o prazo dele (60 segundos, no nginx). |
| `workers` | Handlers ao mesmo tempo | inteiro | Handlers ao mesmo tempo; 0: pelo número de núcleos (no mínimo 16). |
| `rate_limit` | Pedidos por minuto | inteiro | Pedidos por minuto de cada endereço; 0: sem limite. Atrás de um proxy, diga-o no `trusted_proxies`, ou todos contam juntos. Com o `multi_instance`, a conta é de todas as cópias. |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `auth` | Autenticação | vários de: `jwt`, `api_key`, `basic`, `custom` | Como quem chama pode se identificar: um modo ou vários ao mesmo tempo (as pessoas com `jwt` e os sistemas com `api_key`). Os provedores externos são do `ApiOpenId`. |
| `auth_handler` | Função que autentica | texto | A função do fonte que confere as credenciais (`fn(&ApiCredentials, &ApiContext) -> Result<ApiUser, ApiError>`), de todos os modos. Obrigatória no `api_key`, no `basic` e no `custom`; um token já chega a ela conferido. |
| `api_key_header` | Cabeçalho da chave | texto | O cabeçalho da chave no modo `api_key`. |
| `secret_env` | Variável do segredo | texto | A variável de ambiente com o segredo do JWT (32 bytes ou mais). Vazia, só sem `allow_network`: um segredo sorteado a cada execução (os tokens caem ao reiniciar). |
| `token_issuer` | Emissor do token | texto | Quem emite o token (`iss`); preenchido, os de outro emissor são recusados. |
| `token_lifetime` | Validade do token | duração (ms) | Por quanto tempo vale o token de acesso (o do `issue_token` e o das sessões). |
| `session_lifetime` | Validade da sessão | duração (ms) | Por quanto tempo uma sessão (`open_session`) dura sem ser renovada. |
| `cors_origins` | Sites permitidos (CORS) | lista de textos (`["a", "b"]`) | Os sites que podem chamar a API pelo navegador (o CORS): o protocolo, o domínio e a porta, sem caminho (`["https://loja.com", "http://localhost:5173"]`). `*`: qualquer um; vazio: nenhum. O site que a própria API entrega (o `ApiFiles`) não precisa. |
| `cors_headers` | Outros cabeçalhos (CORS) | lista de textos (`["a", "b"]`) | Os cabeçalhos que os sites do `cors_origins` podem mandar além do `Authorization`, do `Content-Type`, da chave da API e dos declarados nas rotas (`X-Empresa`). `*`: os que o navegador pedir. Vazio: nenhum a mais. |
| `tls_cert` | Certificado HTTPS | texto | O certificado do HTTPS, em PEM (o `fullchain.pem`); vazio: só HTTP, com o HTTPS no proxy da frente. Um caminho relativo é ao lado do executável. Trocado no disco (a renovação), vale em menos de um minuto, sem reiniciar. Com ele, a API fala também HTTP/2. |
| `tls_key` | Chave do certificado | texto | A chave do certificado, em PEM (o `privkey.pem`). Fica no servidor, nunca no projeto. |
| `trusted_proxies` | Proxies confiáveis | lista de textos (`["a", "b"]`) | Os proxies na frente da API (nginx, Caddy, o balanceador): um IP ou uma rede (`["10.0.0.2", "172.16.0.0/12"]`). Só deles se aceita o endereço de quem chamou (o `X-Forwarded-For`) e o número do pedido. Vazio: o `rate_limit` e o registro veem o endereço do proxy. |
| `decode_slashes` | %2F como barra | lógico | O `%2F` (a barra codificada) vale como barra para achar a rota: `/pasta%2Farquivos` acha `/pasta/arquivos`. Nasce desligado: um proxy ou uma regra por caminho na frente da API pode ver outro endereço que ela, e dar passagem ao que não devia. O valor de um `{parâmetro}` continua podendo trazer o `%2F`. |
| `block_after` | Bloquear após | inteiro | Bloqueia por um tempo o endereço que insiste depois de recusado: com esta quantidade de respostas 401, 403 e 429 no `block_window`, ele passa a receber só 429. 0 (o padrão): ninguém é bloqueado. Num IPv6, vale para a rede dele (/64). Atrás de um proxy, diga-o no `trusted_proxies`, ou todos são bloqueados juntos. Cada cópia do programa tem a sua lista. |
| `block_window` | Janela do bloqueio | duração (ms) | Em quanto tempo as recusas do `block_after` contam. |
| `block_time` | Tempo de bloqueio | duração (ms) | Por quanto tempo o endereço fica bloqueado. |
| `metrics_token_env` | Variável do token das métricas | texto | A variável de ambiente com o token de quem lê as métricas pela rede (`Bearer`). |
| `stats` | Quem vê as estatísticas | um de: `auto`, `local`, `public`, `off` | Quem vê a página das estatísticas. `auto`: com o `metrics_token_env`, quem tem o token; sem ele, só este computador. `public` a abre, sem token, para quem alcança a API: use numa rede de confiança. O `metrics_path` não muda. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `url` | texto | O endereço da API com o `base_path` (vazio: parada). |
| `docs_url` | texto | O endereço da documentação (vazio: parada ou sem a página). |
| `stats_url` | texto | O endereço da página das estatísticas (vazio: parada ou sem a página). |
| `running` | lógico | O servidor está no ar. |
| `last_error` | texto | A falha da última tentativa de ligar (vazia: nenhuma). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_request` | um pedido foi atendido: o método, o caminho, o status, o tempo e o usuário | — |  |
| `on_error` | o servidor não ligou (a porta em uso, o segredo que falta, duas rotas iguais), com o motivo | Ao falhar |  |
| `on_block` | — | — |  |

## Em código

No form, o `ApiServer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiServer", "name": "ApiServer1", "on_request": "api_server1_request" }
```

E o handler, um método do form (`self.ApiServer1` já é um `ApiServer`):

```rust
impl FrmPrincipal {
    pub fn api_server1_request(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let url = self.ApiServer1.url(ui);
        let docs_url = self.ApiServer1.docs_url(ui);
        let stats_url = self.ApiServer1.stats_url(ui);
        println!("url: {url}, docs_url: {docs_url}, stats_url: {stats_url}");
    }
}
```
