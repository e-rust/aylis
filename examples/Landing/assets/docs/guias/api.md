# Criar uma API

Um projeto **console** ou **serviço** pode atender uma API HTTP. As rotas são componentes:
você cadastra método, caminho, acesso, permissão e parâmetros numa tela, e escreve só a função que
recebe o pedido e devolve a resposta.

| Componente | O que faz |
|---|---|
| `ApiServer` | O servidor: porta, prefixo dos caminhos, autenticação, limites. Um por projeto |
| `ApiModule` | Agrupa as rotas de um assunto, com o mesmo começo de caminho |
| `ApiRoute` | Uma rota, dentro do módulo: método, caminho, acesso, permissão, parâmetros, limites e o handler |
| `ApiOpenId` | O login por um provedor externo (Google, Microsoft, Keycloak). Opcional |
| `ApiFiles` | Os arquivos de um site: a API entrega também o frontend. Opcional |
| `ApiTable` | Uma tabela do banco na API, sem escrever as rotas. Opcional |
| `ApiTask` | Uma tarefa agendada, com o mesmo acesso das rotas ao banco. Opcional |
| `Database` | A conexão com o banco de dados. Opcional |

## Começando

Em **Arquivo → Novo projeto**, escolha o tipo Console ou Serviço e o modelo **API**. Pela linha de
comando:

```text
aylis-tool new <pasta> Loja --kind service --template api
```

O projeto nasce com o `ApiServer` no DataModule principal e o `dmStatus`, com uma rota pública de
exemplo. Execute, e `GET http://127.0.0.1:8080/api/status` responde 501 (rota ainda não
implementada) até você escrever o handler.

O `examples/Anexos`, do repositório, é um servidor completo: usuários e permissões, envio e
download de arquivos grandes, um site que usa a API e o teste pela rede.

## A tela Rotas da API

**Projeto → Rotas da API…** mostra as rotas do projeto inteiro, separadas por módulo. No projeto de
API (um console ou um serviço com um `ApiServer`), ela fica numa aba fixa, a primeira do centro, e o
projeto abre nela; a paleta mostra só os componentes não visuais, com os da API e do banco à frente.
Num app com janela, nada da API aparece: nem o item do menu, nem as classes da API e do banco.

**+ Novo** abre o menu do que criar:

- **Módulo** cria o `ApiModule`. O DataModule indicado guarda os handlers; o que não existe é
  criado na hora.
- **Rota** cria a rota no módulo escolhido. O nome do handler é sugerido pelo método e pelo
  caminho (`GET /{id}` vira `obter`), e os parâmetros do caminho entram sozinhos.
- **Tabela** cria o `ApiTable`, que [põe uma tabela na API](#uma-tabela-pronta-na-api) sem código.
- **Tarefa** cria o `ApiTask`, uma [tarefa agendada](#tarefas-agendadas).
- **Site** cria o `ApiFiles`, que [entrega o frontend](#entregar-o-frontend).

Os outros botões:

- **Código** grava, gera a função que faltar e abre o fonte nela.
- No cadastro da rota, da tabela ou da tarefa, o **→** ao lado do handler faz o mesmo, como no
  inspetor de objetos: grava o cadastro e abre o fonte na função.
- **Testar…** manda um pedido à API em execução e mostra a resposta. Uma rota que fica aberta abre na
  página da documentação, que a testa.
- **Estatísticas…** diz [o que a API guarda e mostra dos próprios números](#a-página-das-estatísticas).
- **CORS…** diz [quais sites podem chamar a API](#chamar-a-api-de-outro-site-cors).
- **Documentação…** mostra e exporta a [página da documentação](#a-documentação-da-api).
- Uma rota com ⚠ tem algo a acertar, como um caminho repetido ou a falta do handler. O motivo
  aparece embaixo da lista.

As rotas também aparecem no designer e no Object Inspector do DataModule, como qualquer componente.
A mesma lista sai no terminal:

```text
aylis-tool routes Loja.aylisproj
aylis-tool routes Loja.aylisproj --call dmClientes.obter id=7 --credential <token>
aylis-tool routes Loja.aylisproj --openapi api.json
```

### Importar uma API que já existe

**Importar OpenAPI…** lê um documento OpenAPI 3 em JSON (o do Swagger) e cadastra as rotas dele: um DataModule
por grupo, com os parâmetros, as respostas e a descrição. Os handlers nascem vazios, para você escrever.
No terminal:

```powershell
aylis-tool routes Loja.aylisproj --import openapi.json
```

A importação mostra o que ficou de fora e o que conferir. Uma rota que o documento não diz se é protegida
nasce **autenticada**.

## O handler

Cada rota chama uma função do fonte do DataModule dela. Os parâmetros chegam num tipo próprio, já
conferidos:

```rust
impl DmClientes {
    /// `GET /clientes/{id}`
    pub fn obter(req: crate::generated::api::clientes::ObterRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
        let banco = ctx.state::<Banco>()?;
        let cliente = banco.cliente(req.id)?.ok_or_else(|| ApiError::not_found("cliente"))?;
        Ok(ApiResponse::json(&cliente))
    }
}
```

Um parâmetro obrigatório ou com valor padrão chega no tipo dele (`i64`); os outros, como `Option`.
Um pedido fora do cadastro é recusado com 400 antes de chegar ao handler.

**Os handlers rodam em paralelo**, em várias threads, e por isso não recebem o `self` nem o `Ui`. O
que eles usam em comum (um cache, uma fila) é registrado uma vez, no `on_create` do
DataModule principal:

```rust
aylis::api::set_state(ui, Banco::conectar()?);
```

Para o banco de dados, use o componente [`Database`](#o-banco-de-dados).

Para mexer num componente, `ctx.post(|ui| ...)` roda na thread deles.

**O handler é síncrono, como num servidor Indy.** Cada pedido roda numa thread do servidor (o
`workers` é o tamanho desse grupo de threads, como o `MaxConnections` do pool do Indy), do começo
ao fim. O banco e o arquivo são chamados direto, e a thread espera a resposta: não há thread nova
nem `async` para escrever. Para uma biblioteca que só tem a versão `async` (um SDK, um cliente
HTTP), `ctx.block_on(futuro)` espera nela mesma, com o runtime do próprio servidor:

```rust
pub fn cotacao(req: CotacaoRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
    let valor = ctx.block_on(sdk::cotacao(&req.moeda)).map_err(ApiError::internal)?;
    Ok(ApiResponse::json(&valor))
}
```

Enquanto espera, a thread fica ocupada. Ponha no `workers` mais do que os pedidos lentos que podem
chegar juntos (com 64 threads e consultas de 50 ms, o teto é de 1.280 pedidos por segundo), e o pool
do banco do mesmo tamanho, para nenhuma thread ficar esperando conexão.

### Os parâmetros

Cada parâmetro diz o lugar (caminho, query, cabeçalho ou corpo), o tipo, se é obrigatório, o padrão,
os limites e os valores aceitos, e o servidor confere tudo antes do handler.

- **Um objeto com campos.** Um `object` (ou uma `list` de objetos) do corpo pode ter `fields`: os
  campos dele, conferidos como os parâmetros, com os obrigatórios, os limites e os padrões, e outros
  campos dentro. No handler, cada objeto tem um tipo próprio (`req.pedido.cliente.nome`,
  `req.pedido.itens[0].qtd`), também no cliente gerado. O erro diz o campo
  (`pedido.itens[1].qtd: mínimo: 1`). No editor dos parâmetros, o `fields` abre o mesmo editor.
- **Nomes de formulário.** Na query e no corpo, o nome pode ter ponto e colchetes, como o de um
  formulário antigo (`area.left`, `itens[0]`, `filtro[nome]`). No pedido e na documentação ele vai
  como está; no código, o ponto e os colchetes viram `_` (`req.area_left`). Dois nomes que dariam o
  mesmo campo são acusados.
- **Regras entre os parâmetros** (`rules` da rota, na linha **Regras** do cadastro): `one_of`
  (exatamente um), `any_of` (ao menos um), `exclusive` (no máximo um) e `all_or_none` (todos ou
  nenhum). Os nomes vão separados por `;`, e um grupo que vem junto, com `+`: `cpf;cnpj;nome+nascimento`
  pede o CPF, o CNPJ ou o nome com o nascimento. Um valor padrão não conta como enviado. O servidor
  recusa com 400, com a regra ou a `message` dela, e a documentação a mostra na rota.

**Vários métodos numa rota.** O `methods` é um conjunto: quase sempre um, e mais de um para uma rota
que responde igual a GET e a POST, com o mesmo handler (no cadastro, a linha **Também atende**;
`any` são todos). `ctx.method()` diz qual veio. A conferência acusa o mesmo método no mesmo caminho
em dois componentes, e a documentação e o cliente gerado têm uma operação por método.

### Uma API que já existe

Para trocar o servidor de uma API em uso sem mudar os clientes, o que um servidor antigo aceitava
pode ser ligado (tudo nasce desligado):

- `case_insensitive_paths` no `ApiServer`, e no `ApiModule` para valer só nele (`inherit`, `yes` ou
  `no`): o caminho sem diferenciar maiúsculas (`/TSMECM/T07U` é o `/tsmecm/t07u`). Só a parte fixa
  do caminho: o valor de um `{id}` chega como veio. A conferência acusa duas rotas que só diferem
  nas maiúsculas, e a documentação mostra o caminho como foi cadastrado.
- `case_insensitive_params` no `ApiServer` e no `ApiModule`, e o `case_insensitive` de cada
  parâmetro: o nome na query e no formulário sem diferenciar maiúsculas (`?TOP=10` vale pelo `top`).
- `decode_slashes` no `ApiServer`: o `%2F` da parte fixa do caminho conta como barra
  (`/pasta%2Farquivos` acha `/pasta/arquivos`); no valor de um `{id}`, continua sendo parte do valor.
  **Cuidado:** com um proxy na frente que libera ou bloqueia por caminho, `/admin%2Fusuarios` passa
  por ele como outro caminho e chega aqui como `/admin/usuarios`. Ligue só se o proxy não decide
  nada pelo caminho, ou se ele também decodifica o `%2F`.

### Responder

| Resposta | Para |
|---|---|
| `ApiResponse::json(&valor)` | 200 com JSON (qualquer tipo `Serialize`) |
| `ApiResponse::created(&valor)` | 201 |
| `ApiResponse::no_content()` | 204 |
| `ApiResponse::text("...")`, `bytes("image/png", dados)` | texto ou binário |
| `.with_status(202)`, `.with_header("X-Total", "10")` | mudar o status ou pôr um cabeçalho |

### Enviar e receber arquivos

Um arquivo passa aos pedaços nos dois sentidos, e a memória não cresce com o tamanho dele:

```rust
/// `GET /anexos/{id}`
pub fn baixar(req: BaixarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
    let anexo = ctx.state::<Banco>()?.anexo(req.id)?;
    Ok(ApiResponse::file(&anexo.caminho)?.with_download(&anexo.nome))
}

/// `POST /anexos` (a rota com `stream_body` ligado)
pub fn enviar(_req: EnviarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
    let anexo = ctx.state::<Banco>()?.novo_anexo()?;
    let mut arquivo = std::fs::File::create(&anexo.parcial)?;
    std::io::copy(&mut ctx.reader()?, &mut arquivo)?;
    std::fs::rename(&anexo.parcial, &anexo.caminho)?;
    Ok(ApiResponse::created(&anexo.id))
}
```

- **Enviar ao cliente:** `ApiResponse::file(caminho)`; `stream(tipo, tamanho, leitor)` para o que
  vem de outro servidor. O `file` continua um download interrompido (`Range`) e não manda de novo
  o que não mudou (`ETag`).
- **Receber:** ligue o `stream_body` na rota e diga o maior tamanho no `max_body` dela. O corpo é o
  arquivo puro, e os dados dele vão no caminho, na query ou nos
  cabeçalhos. O `request_timeout` passa a contar o tempo sem chegar nada, e não o do envio todo.
- **Grave com outro nome e renomeie no fim**, como acima: um envio interrompido é um erro no
  `copy`, e o arquivo pela metade nunca aparece como pronto.
- **Um formulário** (`multipart/form-data`, o `<form>` de uma página): cadastre um parâmetro do corpo do
  tipo `file`. A rota passa a receber um formulário, e cada arquivo chega com `name`, `content_type` e
  `bytes`, na memória, até o `max_body`. O tipo `files` recebe vários. Para arquivos grandes, ligue o
  `stream_body` e leia uma parte por vez com o `ctx.form()?`.
- **O caminho nunca vem do pedido:** ache-o pelo código, no banco. E use o `with_download` no que
  outras pessoas enviaram, para um HTML não abrir como se fosse do seu site.

### Recusar

| Erro | Status |
|---|---|
| `ApiError::bad_request("...")`, `invalid("campo", "...")` | 400 |
| `ApiError::unauthorized()`, `forbidden()` | 401, 403 |
| `ApiError::not_found("cliente")` | 404 |
| `ApiError::conflict("...")` | 409 |
| `ApiError::internal(erro)`, ou um `String` pelo `?` | 500 |

A resposta de erro é `application/problem+json`. Num 500, quem chama recebe só "Erro interno do
servidor": o detalhe vai para o log, para não mostrar por fora o que falhou por dentro.

Toda resposta leva o número do pedido no cabeçalho `X-Request-Id`, e o log tem o mesmo número: com ele, a
reclamação de um cliente vira uma busca no log. No código, é o `ctx.request_id()`.

## Conexões que ficam abertas: WebSocket e eventos

Para avisar a tela na hora, sem ela perguntar, a rota tem outros dois tipos. No **Método** da rota (a
propriedade `kind`), escolha:

- **WebSocket** (`websocket`): mensagens nos dois sentidos. Um chat, a edição em conjunto, um jogo.
- **Eventos** (`events`, o SSE): só do servidor para quem está ligado. Um pedido novo, o andamento de
  uma tarefa. É HTTP comum: passa por qualquer proxy, e o navegador liga de novo sozinho.

O caminho, os parâmetros, o acesso e a permissão são os das outras rotas, conferidos **antes** de a
conexão abrir. Uma rota WebSocket tem três funções no código:

```rust
/// Alguém ligou. Um erro aqui recusa a conexão, com o status dele.
pub fn conversar(req: ConversarRequest, socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
    socket.join(&format!("pedido {}", req.id));
    Ok(())
}

/// Chegou uma mensagem. Um erro volta como mensagem, e a conexão continua.
pub fn conversar_message(req: ConversarRequest, message: ApiMessage, socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
    let texto = message.as_text()?;
    ctx.sockets(&format!("pedido {}", req.id)).send(ApiMessage::json(&json!({ "de": ctx.user()?.id, "texto": texto })));
    Ok(())
}

/// A conexão acabou.
pub fn conversar_close(req: ConversarRequest, socket: &ApiSocket, ctx: &ApiContext) -> Result<(), ApiError> {
    Ok(())
}
```

A rota de eventos só tem a primeira.

### Mandar

- `socket.send(mensagem)`: só para esta conexão.
- `ctx.sockets("pedido 7").send(mensagem)`: para todos do grupo, **de qualquer rota**. O `POST` que
  grava um pedido avisa quem o está vendo.
- `ctx.user_sockets("ana").send(mensagem)`: para todas as conexões de um usuário.
- `aylis::api::sockets(ui, "pedido 7")`: o mesmo, de um evento de componente (um `Timer`).

A mensagem é `ApiMessage::json(&valor)`, `text(...)` ou `bytes(...)`. Com `.with_event("pedido")` e
`.with_id(42)`, ela leva um nome e um número. Nos eventos, quem volta depois de uma queda manda o último
número no cabeçalho `Last-Event-ID` (`ctx.header("last-event-id")`), e a rota pode mandar o que faltou.

O que é mandado a quem não está ligado se perde: guarde no banco o que não pode faltar, e use o aviso só
para a tela buscar de novo. Numa transação, avise depois dela.

### Ligar de uma página

O botão **JavaScript** da [documentação](#a-documentação-da-api) mostra o código pronto. O navegador não
deixa a página escolher os cabeçalhos de um WebSocket, então o token vai no segundo parâmetro, e nunca
no endereço, que fica gravado em logs:

```js
const socket = new WebSocket("wss://api.loja.com/api/pedidos/7/conversa", ["bearer", token]);
const outra = new WebSocket(endereco, ["api-key", encodeURIComponent(chave)]);
```

O `EventSource` do navegador não manda o token: ele serve para as rotas públicas. Nas protegidas, leia os
eventos com o `fetch`, como no código que a documentação mostra. Sem HTTP/2 no proxy, o navegador abre
no máximo 6 conexões de eventos por endereço, somando as abas.

Só a página do mesmo endereço da API e as do `cors_origins` abrem um WebSocket.

### Limites

| Propriedade do `ApiServer` | Padrão | O que faz |
|---|---|---|
| `max_sockets` | 10.000 | Conexões abertas ao mesmo tempo. Passando, 503. Não contam no `max_connections`. |
| `sockets_per_user` | 20 | Por usuário. Passando, 429. |
| `socket_ping` | 25 s | Confere se quem está ligado ainda está lá. Deixe menor que o prazo do proxy (60 s no nginx). |

- A maior mensagem recebida é o `max_body` da rota, ou o do servidor.
- As mensagens de uma conexão são atendidas uma por vez, na ordem. Uma conexão parada não ocupa thread.
- Quem não lê, e junta 4 MB à espera, é desligado: os outros não esperam por ele.
- A conexão acaba quando o token vence. Aberta com uma sessão, ela segue enquanto a sessão durar, e o
  `close_session` a encerra na hora.
- Com o [`multi_instance`](#várias-instâncias-docker), o aviso chega também a quem está ligado nas outras
  cópias, pelo banco, em até uns 200 milissegundos. O `max_sockets`, o `sockets_per_user` e o `count()`
  são de cada cópia.
- No nginx, a rota WebSocket pede `proxy_http_version 1.1` e os cabeçalhos `Upgrade` e `Connection`.

Para testar sem servidor, o `ApiSocket::for_test()` guarda o que foi mandado a ele: `socket.sent()`.

## Entregar o frontend

O `ApiFiles` entrega os arquivos de um site pela própria API, como um nginx: quem abre
`http://servidor:8080/` recebe o `index.html`, e a página chama `/api/...` no mesmo endereço, sem
`cors_origins`. Crie um em **Rotas da API → + Novo → Site**. Pode haver vários, cada um no seu `path` (`/` e
`/admin`, por exemplo).

| `source` | De onde vêm os arquivos | Para |
|---|---|---|
| `folder` | de uma pasta do computador (`folder`), a cada pedido | trocar o site sem publicar o programa |
| `project` | de uma pasta dos `assets` do projeto (`assets/site`) | um executável só: eles vão dentro dele e atendem da memória, sem pasta no servidor |
| `memory` | só do código | um site montado em execução |

Nos três, o código pode pôr arquivos na memória. Eles valem mais que os de mesmo nome da pasta ou do
projeto, e a mudança já vale no próximo pedido:

```rust
self.siteApp.put_text(ui, "config.js", "window.API = '/api';")?;

// Com bytes, de qualquer thread. Guardado no `set_state`, uma rota também muda o site.
let arquivos = aylis::api::files(ui, self.siteApp.id)?;
arquivos.put("logo.png", bytes)?;
arquivos.remove("logo.png");
```

- **`index_page`** é a página que abre numa pasta (`index.html`). `/ajuda` vira `/ajuda/` quando a pasta
  tem uma.
- **`single_page`** é para React, Vue e Angular: um endereço sem arquivo (`/clientes/7`) abre a página
  inicial, e o código dela monta a tela. Um `.js` que falta continua sendo 404.
- **`cache_browser`** é por quanto tempo o navegador usa um arquivo sem perguntar se mudou. Em 0, ele
  pergunta sempre, e o que não mudou não vem de novo. O HTML sempre pergunta. Use um tempo quando o nome
  do arquivo muda a cada versão (`app.3f9c2a.js`).
- Textos, scripts e estilos vão [compactados](#compactação), e um vídeo pode ser pedido em partes.
- **`content_security_policy`** diz ao navegador de onde o site pode carregar scripts, imagens e o resto
  (`default-src 'self'; script-src 'self' {scripts}`). O `{scripts}` vira a permissão dos scripts escritos
  dentro das suas páginas, sem você calcular nada.

O que vale quando os caminhos se encontram: primeiro as rotas, as métricas e a documentação; depois, o
site de caminho mais longo. Um endereço errado dentro do `base_path` continua sendo o 404 da API, e não
uma página. **Com um site na raiz, deixe o `base_path` preenchido** (`/api`).

Cuidados:

- **Os arquivos são públicos.** O que é só de quem entrou sai por uma rota.
- Nunca saem: nomes que começam com ponto (`.env`, `.git`), o que está fora da pasta (nem por um atalho)
  e a lista dos arquivos. Uma pasta que contém o próprio programa é recusada.
- Os arquivos não contam no `rate_limit`. Nas métricas, cada site é uma linha só (`GET /*`).
- Uma `folder` relativa vale ao lado do executável. Na pasta do projeto só entram `assets/<pasta>`.
- Mudar os arquivos do `assets` pede compilar de novo; enquanto desenvolve o site, use `folder`.

## Autenticação e permissão

Toda rota nasce **autenticada**. A marcada como **pública** (o login, a consulta de status) não
pede nada. Em **Permissão** vão as exigidas, (`clientes.ler`): sem elas, 403.

O `auth` do `ApiServer` diz como quem chama se identifica. Dá para ligar vários modos ao mesmo tempo:
as pessoas com o token e os sistemas com a chave, por exemplo.

| `auth` | Como |
|---|---|
| `jwt` (o padrão) | `Authorization: Bearer <token>`, assinado com o segredo do servidor |
| `api_key` | uma chave no cabeçalho `X-Api-Key` (o `api_key_header`) |
| `basic` | usuário e senha |
| `custom` | a sua função lê o pedido |

No `jwt`, a rota de login emite o token:

```rust
let usuario = ApiUser::new("ana", &["clientes.ler", "clientes.gravar"]);
Ok(ApiResponse::json(&ctx.issue_token(&usuario)?))
```

Nos outros três, preencha o `auth_handler` com o nome de uma função do DataModule do servidor; o
"Gerar código" cria o esqueleto:

```rust
pub fn autenticar(credentials: &ApiCredentials, ctx: &ApiContext) -> Result<ApiUser, ApiError>
```

No handler, `ctx.user()?` é quem chama: o código (`id`), as permissões e os dados que você pôs com o
`with("empresa", 7)`.

### Sessões: sair e trocar a senha

O token do `issue_token` vale até vencer, e não dá para cancelar. Para isso, use uma sessão:

| Chamada | Para |
|---|---|
| `ctx.open_session(&usuario)?` | o login: devolve o token de acesso e o de renovação, prontos para o JSON |
| `ctx.renew_session(&token, \|usuario\| ...)?` | trocar o de renovação por tokens novos. A função relê o usuário no banco; se ela recusar, a sessão é fechada |
| `ctx.close_session()?` | sair: os tokens da sessão param de valer na hora |
| `ctx.close_user_sessions("ana")?` | a senha mudou, o usuário foi bloqueado |

A rota que renova é pública, porque o token de acesso já venceu. Um token de renovação usado pela
segunda vez fecha a sessão: alguém o copiou. As sessões ficam na memória e acabam com o programa; com
o `multi_instance`, ficam no banco. Para outro lugar, use o `aylis::api::set_session_store`.

### Entrar com Google, Microsoft ou Keycloak

Ponha um `ApiOpenId` no DataModule do servidor, com o endereço do provedor (`issuer`) e o código do
seu aplicativo nele (`audience`). O site ou o app faz o login no provedor e chama a API com o token
que recebeu. O servidor confere a assinatura, o emissor, o destino e a validade.

**Estar no provedor não é ser seu usuário:** no Google, qualquer conta do mundo passa. Exija uma
permissão nas rotas e dê as permissões no `auth_handler`, depois de procurar a pessoa no seu banco:

```rust
ApiCredentials::OpenId { user, .. } => buscar_usuario(&user.id, ctx),
```

No Keycloak e no Microsoft Entra, as permissões podem vir no token: diga o campo no
`permissions_claim` (`realm_access.roles`).

### As senhas

Nunca guarde a senha: guarde a marca dela.

| Função (em `aylis::api`) | Para |
|---|---|
| `hash_password(&senha)?` | a marca para gravar no banco |
| `verify_password(&senha, marca.as_deref())` | conferir. Sem usuário, passe `None`: leva o mesmo tempo, e ninguém descobre quem existe |
| `password_is_outdated(&marca)` | a marca é de antes de uma mudança no cálculo: grave uma nova no próximo login |
| `new_key()?`, `key_mark(&chave)` | uma chave de API nova, para mostrar uma vez só, e a marca dela para guardar |

Conferir uma senha custa uma fração de segundo, de propósito. Ponha um `rate_limit` na rota de login.

### O segredo

O segredo do JWT vem de uma variável de ambiente, cujo nome vai no `secret_env`. Ele nunca fica no
projeto, e precisa de 32 caracteres ou mais. Nos segredos do Docker, ponha o caminho do arquivo na
variável com `_FILE` no fim (`LOJA_JWT_SECRET_FILE`). Sem `secret_env`, o servidor sorteia um a cada
execução: serve para desenvolver, mas os tokens caem ao reiniciar. Para atender a rede, o
`secret_env` é obrigatório.

## Chamar a API de outro site (CORS)

O navegador só deixa uma página ler a resposta de outro endereço se a API permitir. Diga os sites
permitidos em **Rotas da API → CORS…**, um por linha, ou na lista `cors_origins` do `ApiServer`:

```text
https://app.exemplo.com
http://localhost:5173
```

A lista vale para todas as rotas e para os WebSockets. Vazia, nenhum outro site lê as respostas. Um `*`
libera qualquer site: deixe-o para uma API pública.

Escreva a origem como o navegador a manda: o protocolo, o domínio e a porta, sem caminho.
`http://localhost:5173` e `http://127.0.0.1:5173` são sites diferentes. Um endereço que nunca bateria, como
`https://app.exemplo.com/loja` ou `*.exemplo.com`, é um erro na verificação do projeto e ao ligar.

O resto é automático:

- **No pedido**, a página pode mandar a credencial (`Authorization` ou a chave de API) e os parâmetros de
  cabeçalho cadastrados na rota. Outros vão no `cors_headers` (**CORS… → Outros cabeçalhos**),
  ou `*` para os que o navegador pedir. Um que não está em nenhum dos dois é barrado pelo
  navegador.
- **Na resposta**, ela lê todos os cabeçalhos que a rota manda, como um `X-Total`, o nome do arquivo no
  `Content-Disposition` e o `Retry-After`.

Quando não é preciso:

- **O site é entregue pela própria API** ([`ApiFiles`](#entregar-o-frontend)): o endereço é o mesmo.
- **Quem chama não é uma página**: app de desktop, de celular ou outro servidor. O CORS não protege a API
  deles; quem protege é a autenticação.

O login por cookie entre sites não existe: mande o token no `Authorization`.

## Limites por rota

No **Editar…** da rota, em **Limites**:

| Propriedade | O que faz |
|---|---|
| `max_concurrent` | Quantos pedidos a rota atende ao mesmo tempo. `1`: um de cada vez |
| `lock_by` | Um pedido por vez para o mesmo valor. `id` trava o pedido 7 sem travar o 8. Aceita vários (`["empresa", "numero"]`), `@user` (quem chama) e `@user.empresa` (um dado dele) |
| `lock_name` | O mesmo nome em duas rotas divide a trava entre elas (faturar e cancelar) |
| `when_busy` | Quem chega com a rota ocupada é recusado (409 ou 429) ou espera a vez |
| `rate_limit`, `rate_by` | Pedidos por minuto, contados por quem chama, pelo endereço ou todos juntos |
| `repeat` | O pedido repetido recebe a resposta do primeiro, sem rodar o handler de novo |

Quando o valor só aparece no meio do handler, trave por ele: `let _trava = ctx.lock("pedido 7")?;`.

**Chamadas duplicadas.** A rede cai depois de gravar, e o app manda de novo. Com `repeat: key`, quem
chama manda um código próprio no cabeçalho `Idempotency-Key`, e o segundo pedido com o mesmo código
recebe a resposta guardada. `key_required` recusa o pedido sem o código, e `content` reconhece pelo
conteúdo igual, por 10 segundos (o clique duplo). Só a resposta que deu certo é guardada. Não ligue na
rota de login: a resposta guardada tem o token.

### Bloquear quem insiste

Um endereço que recebe muitas recusas (senha errada, token inválido, limite passado) costuma ser alguém
tentando adivinhar. Com o `block_after` no `ApiServer`, ele fica de fora por um tempo:

| Propriedade | O que diz |
|---|---|
| `block_after` | quantas recusas bloqueiam o endereço (0, o padrão: nunca bloqueia) |
| `block_window` | em quanto tempo elas contam (60 segundos) |
| `block_time` | quanto dura o bloqueio (15 minutos) |

O bloqueado recebe 429 com o `Retry-After`, e o `on_block` avisa o seu código. `blocked_addresses()` lista
os bloqueados, e `unblock_address(endereço)` solta um. O caminho do health responde sempre.

**Com um proxy na frente, preencha antes o `trusted_proxies`.** Sem ele, todos parecem vir do proxy, e
uma pessoa errando a senha bloquearia todo mundo. Cada cópia do programa conta as suas recusas.

## Compactação

As respostas de texto a partir de 1 KB vão menores para quem aceita. O `compression` escolhe como:

| `compression` | Tamanho de um app web de 3,7 MB | Quando usar |
|---|---|---|
| `gzip` (o padrão) | 1,29 MB | serve para quase tudo |
| `brotli` | 0,93 MB | sites e apps web, que se baixam uma vez e se abrem muitas |
| `none` | 3,7 MB | quando o proxy da frente já compacta |

A escolha do `ApiServer` vale para tudo. O `ApiModule`, a `ApiRoute` e a `ApiTable` herdam (`inherit`) ou
trocam só para eles. O `compress_responses` desligado deixa só o site compactado, e as respostas das rotas
saem como são.

- **No Brotli, a publicação já deixa prontos** os arquivos do site que vão dentro do programa, no nível
  máximo, e a API só os entrega. O resto é compactado na hora, num nível médio.
- Quem não aceita Brotli recebe gzip. Os navegadores só o pedem por HTTPS ou no próprio computador.
- O Brotli acrescenta 1,2 MB ao programa, e a IDE só o inclui quando você o escolhe.
- **Numa resposta pequena e muito pedida, meça antes:** numa de 21 KB, cada pedido leva 0,3 ms sem
  compactar, 0,5 ms com gzip e 1,5 ms com Brotli.
- **Desligue na rota que devolve um segredo junto com um texto que quem chama mandou.** Pelo tamanho da
  resposta compactada, dá para adivinhar o segredo aos poucos (o ataque BREACH).

Para um app web publicado em outro servidor, `aylis-tool publish … --target web --brotli` grava os
arquivos `.br` ao lado dos originais.

## Cache das respostas

Uma rota `GET` pode guardar a resposta: os pedidos iguais a recebem sem rodar o handler. O acesso, a
permissão e o `rate_limit` continuam conferidos em cada pedido. No **Editar…** da rota, em **Cache**:

| Propriedade | O que faz |
|---|---|
| `cache_time` | Por quanto tempo guardar. Vazio: não guarda |
| `cache_by` | `caller` (o padrão): cada usuário tem a sua. `everyone`: uma para todos os que podem chamar a rota |
| `cache_names` | Os nomes para limpar. Aceita um parâmetro da rota: `["clientes", "cliente {id}"]` |
| `cache_browser` | Por quanto tempo o navegador usa a resposta sem perguntar de novo. Vazio: pergunta sempre |
| `cache_clear` | Os nomes que **esta** rota limpa quando dá certo. É a propriedade das rotas que gravam; `*` limpa tudo |

O comum é a rota `GET /clientes` com `cache_time` de um minuto e `cache_names: clientes`, e a
`POST /clientes` com `cache_clear: clientes`. Quem grava e lê em seguida já encontra o novo.

**Use `everyone` só se a resposta não muda com quem chama.** Com ele, o que o primeiro usuário recebeu vai
para os outros.

No código, limpe com `ctx.clear_cache("cliente 7")`:

- depois da transação, e não dentro dela: um pedido no meio guardaria de novo o valor antigo;
- antes de avisar quem está ligado (`ctx.sockets`): o `cache_clear` só limpa no fim do handler.

O que conta como o mesmo pedido: o caminho, a query e os parâmetros do cadastro. Se a resposta muda com um
cabeçalho, declare-o nos parâmetros da rota.

- **Pedidos iguais juntos** rodam o handler uma vez, e os outros esperam essa resposta.
- **O navegador** recebe um `ETag`, e o que não mudou volta como 304, sem o corpo. A cópia que ele guarda
  pelo `cache_browser` não é alcançada pela limpeza.
- **Não são guardados:** o que não é 200, os arquivos e os `stream`, e a resposta com `Set-Cookie`, `Vary`
  ou `Cache-Control: no-store`.
- **A memória** é a do `cache_size` do `ApiServer` (64 MB). Cheia, saem as usadas há mais tempo, e uma
  resposta com mais de um quarto dela não entra.
- **Com várias instâncias**, cada cópia tem o seu cache, e limpar numa limpa nas outras em menos de um
  segundo (com o `multi_instance`).

O cabeçalho `Cache-Status` diz se a resposta veio do cache, e as métricas contam quantas (`cached`).

## Várias instâncias (Docker)

Com mais de uma cópia do programa no ar, ligue o `multi_instance` do `ApiServer`. As travas, o
`rate_limit` das rotas, os pedidos repetidos, as sessões, a limpeza do cache e os avisos às conexões
abertas passam a valer entre todas, pelo banco do `Database`. Ele exige:

- um `Database` (ou o seu próprio lugar, pelo `set_shared_store` e pelo `set_session_store`);
- o `secret_env`, com o mesmo segredo em todas, se a API usa JWT.

As tabelas `aylis_api_*` são criadas sozinhas. Se o usuário do banco não puder criar tabelas, rode o
programa uma vez com um que possa. Uma cópia que cai solta as travas dela sozinha. O `rate_limit` do
**servidor**, por endereço, também passa a ser de todas.

## Saber se está no ar

O `health_path` do `ApiServer` (`/health`) é o endereço que o Docker, o Kubernetes ou o balanceador
pergunta: 200 com tudo certo, 503 com um dos bancos fora do ar. O `/health/live` diz só se o programa está
de pé. Os dois não contam no `rate_limit` nem no registro.

```text
HEALTHCHECK CMD curl -f http://127.0.0.1:8080/health || exit 1
```

## Tarefas agendadas

O `ApiTask` roda uma função do DataModule enquanto o servidor está ligado: limpar o que venceu, mandar o
resumo do dia.

- **`every`**: de quanto em quanto tempo. De hora em hora roda na hora cheia.
- **`at`**: as horas do dia, no fuso do computador (`["03:00", "15:30"]`).

```rust
pub fn limpar(ctx: &ApiContext) -> Result<(), ApiError> {
    ctx.db()?.execute("delete from codigos where vence < :agora", &[("agora", &agora())])?;
    Ok(())
}
```

Com o `multi_instance`, cada hora roda uma vez só, numa das cópias. Uma tarefa que ainda não terminou pula
a hora seguinte, e a hora que passou com o programa desligado não é refeita. A que falha vai para o log e
para as métricas.

## Métricas

Ligue o `metrics` do `ApiServer`: ele conta os pedidos, os erros, os tempos e os bytes de cada rota, e
as conexões abertas e as mensagens das que ficam abertas.

- **No código:** `ctx.metrics()`.
- **No Prometheus:** dê um `metrics_path` (`/metrics`). Sem o `metrics_token_env`, só este computador lê.
- **Guardadas:** o `metrics_days` grava cada minuto no banco, pelos dias que você disser, nas tabelas
  `aylis_api_metrics` e `aylis_api_statements` (os comandos SQL, por rota). Com o banco fora do ar, até
  uma hora de medidas espera na memória.

### A página das estatísticas

Na tela Rotas, **Estatísticas…** → **Mostrar a página das estatísticas**. Com a API no ar, ela abre em
`http://127.0.0.1:8080/stats` e mostra, por período:

- **Os pedidos, as recusas e as falhas.** De 10 em 10 segundos nas últimas 24 horas, ou agrupados por 1,
  5, 15 ou 30 minutos ou por hora, até os 30 dias. Arraste sobre o gráfico para aproximar.
- **A rede** (enviado e recebido, contando o conteúdo, sem os cabeçalhos) e **o tempo médio**.
- **As rotas.** Dois cliques numa delas mostram as últimas chamadas: quando, o IP, o usuário que se
  identificou, o status, o tempo e o tamanho.

Os números ficam num arquivo SQLite, sem precisar de um `Database`:

| Propriedade do `ApiServer` | Para |
|---|---|
| `stats_path` | o endereço da página (vazio: desligada) |
| `stats_days` | por quantos dias guardar (30); 0: só os números de agora, sem arquivo |
| `stats_calls` | quantas chamadas guardar de cada rota (10.000); 0: nenhuma |
| `stats_file` | o arquivo; vazio: `data/<programa>-stats.db`, ao lado do programa |
| `stats` | quem vê a página: `auto` (o padrão: com o `metrics_token_env`, quem tem o token; sem ele, só este computador), `local` (só este computador, sem token), `public` (quem alcança a API, sem token) ou `off` |
| `metrics_token_env` | a variável com o token que a página pede no `auto`; sem ela, só este computador abre |

- **Dados pessoais.** O IP e o usuário de cada chamada ficam nesse arquivo. Diminua o `stats_days` ou
  ponha `stats_calls` em 0 se a sua empresa não pode guardá-los. O conteúdo, o endereço com os valores
  da pesquisa e o token nunca são gravados.
- **No Docker**, aponte o `stats_file` para um volume; senão, os números somem com o contêiner. Com várias
  cópias, cada uma tem o seu arquivo e mostra só o que atendeu: para juntar todas, use o `metrics_days`.
- **O custo** de guardar ficou entre 1% e 4% dos pedidos por segundo na nossa medição (cerca de 90 mil
  por segundo). O que ainda não foi gravado quando o programa cai são até 10 segundos.

## O banco de dados

Ponha um `Database` no DataModule, com o provedor do seu banco (`PostgresDriver`, `MySqlDriver`, que
vale também para o MariaDB, `SqlServerDriver`, `FirebirdDriver`, `OracleDriver` ou `SqliteDriver`, que só precisa do arquivo), o endereço e o usuário. A senha vem da variável de
ambiente do `password_env`; o `url_env` aceita o endereço inteiro numa variável só.

O banco vê o programa pelo nome do executável. Se uma regra de logon ou o monitor do banco espera outro
nome, diga-o no `application_name`: assim, mudar o nome do executável não muda nada no banco.

```rust
pub fn listar(req: ListarRequest, ctx: &ApiContext) -> Result<ApiResponse, ApiError> {
    let db = ctx.db()?;
    let clientes: Vec<Cliente> = db.query_as("select id, nome from clientes where nome like :nome", &[("nome", &req.nome)])?;
    Ok(ApiResponse::json(&clientes))
}
```

| Chamada | Para |
|---|---|
| `query_as`, `first_as` | as linhas (ou a primeira) numa `struct` com `Deserialize` ou numa tupla |
| `query`, `first` | o mesmo, sem tipo: `linha.get::<String>("nome")?` |
| `value` | um valor só (`count(*)`, o código de um `returning`) |
| `execute` | `insert`, `update`, `delete`: quantas linhas mudou |
| `each` | uma linha por vez, para um relatório grande |
| `script` | vários comandos, sem parâmetros |

Os parâmetros são `:nome` em todos os bancos, e vão sempre separados do texto: um valor nunca vira SQL.
Os erros viram a resposta certa: um cadastro repetido é 409, o banco fora do ar é 503, e o texto do
banco vai só para o log. Com dois bancos, `ctx.db_named("dbEstoque")?`.

### Transações

```rust
ctx.transaction(|db| {
    db.execute("update contas set saldo = saldo - :v where id = :de", &[("v", &req.valor), ("de", &req.de)])?;
    db.execute("update contas set saldo = saldo + :v where id = :para", &[("v", &req.valor), ("para", &req.para)])?;
    Ok(ApiResponse::no_content())
})
```

Um erro, pelo `?` ou por um pânico, desfaz tudo. Uma transação dentro de outra desfaz só a parte dela.
O `db.transaction_retry` refaz a que o banco derrubou por um deadlock.

### Criar e atualizar as tabelas

Ponha os scripts numa pasta dos `assets` e diga qual é no `migrations` do `Database`
(`assets/migrations`). O `ApiServer` roda os que faltam antes de atender, e cada um roda uma vez só:

```text
assets/migrations/0001_clientes.sql
assets/migrations/0002_pedidos.sql
assets/migrations/0002_pedidos.mysql.sql    (só no MySQL, no lugar do geral)
```

- Com várias cópias subindo juntas, uma atualiza, e as outras esperam.
- Um script que falha não deixa a API ligar, e o motivo vai para o log.
- **Não mude um script que já rodou:** escreva o seguinte. Uma diferença é um erro ao ligar.

### Uma tabela pronta na API

O `ApiTable`, dentro de um módulo, põe uma tabela na API sem código:

| Rota | Faz |
|---|---|
| `GET /clientes?limit=50&offset=0&sort=nome` | a lista, em `rows`; o `has_more` diz se há mais |
| `GET /clientes/{id}` | um registro |
| `POST /clientes/changes` | grava o que mudou num `ClientDataSet` |

Ela conversa direto com o `ClientDataSet`: o `rows` entra pelo `load_json`, o delta do `apply_updates` vai no
corpo do `changes`, e a resposta volta pelo `reconcile_json`, com as chaves que o banco criou. A gravação é tudo ou
nada, e um registro que outra pessoa mudou depois da carga é recusado.

- **`fields`** diz as colunas que saem e entram. Nada sai sem estar nela, e o `read_only_fields` só sai.
- **`scope`** prende cada um aos registros dele: `empresa_id=@user.empresa`.
- **`filter_fields`** são as colunas que filtram a lista (`?nome=Ana%`).
- **`permission`** é para ler; gravar pede também o `write_permission`. O `actions` tira o que não pode.
- **`handler`** é a sua função que roda antes de gravar cada registro, na mesma transação: muda um valor ou
  recusa com um erro.

```rust
pub fn conferir(change: &mut ApiChange, db: &Db, ctx: &ApiContext) -> Result<(), ApiError> {
    if change.value("limite").and_then(|v| v.as_f64()) > Some(10_000.0) {
        return Err(ApiError::forbidden());
    }
    Ok(())
}
```

Um detalhe, como os itens de um pedido, é outro `ApiTable` dentro do mestre, com o `master_fields`
(`pedido_id=id`): ele ganha a rota `GET /pedidos/{id}/itens` e é gravado no mesmo delta.

### O usuário nas triggers

O `session_variables` do `Database` grava na conexão quem está chamando, antes de cada uso. É uma
lista: `app.user=@user`, `app.empresa=@user.empresa`, `app.ip=@address`. A trigger lê:

| Banco | Na trigger |
|---|---|
| PostgreSQL | `current_setting('app.user', true)` |
| MySQL e MariaDB | `` @`app.user` `` |
| SQL Server | `SESSION_CONTEXT(N'app.user')` |
| Firebird | `rdb$get_context('USER_SESSION', 'app.user')` |
| Oracle | `aylis_session.get_value('app.user')` |

No Oracle, o `aylis_session` é um pacote pequeno que o Aylis cria no usuário da conexão na primeira vez que o
`session_variables` é usado (ou antes, quando você quiser criar a trigger: ligue a API uma vez). Esse usuário
precisa do `create procedure`.

A conexão volta limpa ao pool: o usuário de um pedido nunca aparece no seguinte.

### O pool

`pool_size` é o máximo de conexões de **cada cópia** do programa: com 4 cópias e 20, são até 80 no
banco. O `pool_wait` diz quanto esperar por uma livre; passou disso, o pedido recebe 503. Uma conexão
que caiu é trocada sozinha. As conexões são da API: a mudança de uma propriedade do `Database` vale ao
religar o servidor.

### Ver o que rodou

O `log_statements` escreve os comandos no log: os lentos e os que falham (o padrão; lento é a partir do
`slow_statement`), todos ou nenhum. O `on_statement` avisa cada um no seu código. O `ctx.statements()` soma
por comando e por rota (vezes, tempo, linhas, erros), e os totais saem nas métricas. Os valores dos
parâmetros nunca aparecem.

### Cuidados

- O PgBouncer em modo transação não serve: ele troca a conexão no meio, e a variável do usuário se
  perde. Use o modo sessão.
- No MySQL, no MariaDB e no Oracle, criar ou alterar uma tabela confirma a transação aberta. No Firebird, a
  tabela criada numa transação só pode ser usada depois do `commit`.
- Para fora deste computador, a conexão é cifrada e o certificado é conferido (`tls: auto`). Com um
  certificado próprio, aponte o `ca_file`.

### Firebird

- Vale do Firebird 3 em diante; o conferido é o 5. As tabelas prontas da API (várias cópias, métricas) pedem o 4 ou mais novo.
- O `database` é o caminho do arquivo **no servidor** ou o apelido dele no `databases.conf`. Num endereço, o
  caminho do Linux leva duas barras: `firebird://usuario@servidor:3050//var/dados/loja.fdb`.
- Não há certificado: a conexão é cifrada com uma chave que nasce da senha, e o `tls` exige essa cifra. O
  `ca_file` é recusado. Quem conecta não confirma a identidade do servidor: pela internet, use uma VPN.
- Um texto que vai para uma coluna de data pode vir como no JSON (`2026-12-16T10:20:30`).
- Um script aceita o `SET TERM`, mas não precisa dele: os corpos das triggers e das procedures são
  reconhecidos.
- As colunas do tipo array não são lidas.

### Oracle

- Vale do Oracle 12.2 em diante; o conferido é o 26ai.
- O driver usa o **Instant Client** da Oracle, que não vai no seu programa: instale o pacote Basic ou o Basic
  Light no servidor (é grátis), numa pasta do `PATH` no Windows ou do `LD_LIBRARY_PATH` no Linux. Sem ele, a
  conexão falha com uma mensagem que diz isso.
- O `database` é o nome do serviço (`FREEPDB1`). Um SID vai com `sid:` na frente.
- Fora deste computador, a conexão usa o TCPS (porta 2484, se o `port` ficar vazio), e o `ca_file` é a pasta da
  carteira (wallet). Um servidor sem o TCPS pede `tls: off`, só numa rede fechada.
- **O texto vazio é nulo:** grave `""` e leia com `Option<String>`. Numa coluna `not null`, ele é recusado.
- O `date` tem hora, e não há um tipo só de hora: use o `interval day to second`.
- Uma coluna `JSON` sai pelo `json_serialize(coluna)`.
- O `insert ... returning id` funciona como nos outros, sem o `into`.
- Um script aceita a `/` sozinha na linha depois de um bloco. Ela só é obrigatória num bloco com
  procedures dentro dele.

## A documentação da API

A API no ar mostra uma página com todas as rotas, como a do Swagger: em
`http://127.0.0.1:8080/docs`. Ela lista os parâmetros, os limites e as respostas, e testa a rota ali
mesmo (o **Identificar-se** guarda o token só enquanto a página está aberta). O documento OpenAPI 3.0,
para o Postman e os geradores de cliente, fica em `/docs/openapi.json`. Um WebSocket também se testa na
página, mas o OpenAPI não tem como descrevê-lo: lá, ele é um GET com uma observação (`x-aylis-kind`).

Quase tudo sai do cadastro das rotas. O que falta, você escreve na tela **Rotas da API**:

- **Documentação…**, no alto: o título, a versão e a descrição da API, e quem vê a página. **Ver** abre
  a página como está na tela, sem executar o programa, e **Exportar…** grava um `.html` ou um `.json`.
- **Editar…** de uma rota: o resumo e, em **Documentação**, a descrição, as respostas (o status, quando
  e um exemplo) e o aviso de que ela está em desuso.
- **Editar…** de um módulo: a descrição do assunto.

A página nasce visível só neste computador (`docs: local`), mesmo com um proxy na frente. Com `public`,
quem alcança a API vê todas as rotas, inclusive as protegidas, mas continua precisando se identificar
para usá-las. `off` desliga.

### Uma página com a sua cara

A página da documentação e a das estatísticas são projetos web do Aylis, e vão prontas dentro do
programa. Para mudar uma delas, em **Documentação…** ou **Estatísticas…** escolha **Página →
Personalizada**:

1. **Abrir o projeto** copia o projeto da página para `pages/ApiDocs` (ou `pages/ApiStats`), dentro do
   seu, e o abre noutra janela da IDE. Mude o que quiser: ele é seu.
2. **Publicar** compila a página para `assets/docs` (ou `assets/stats`).
3. Compile a API: ela leva a sua página no lugar da pronta.

Sem a IDE, `aylis-tool api-pages Loja.aylisproj docs` (ou `stats`) faz os três passos, menos compilar a
API. Para voltar à pronta, escolha **A pronta do Aylis** (o `docs_page` ou o `stats_page` vazio). A
página também pode ser um site qualquer, com um `index.html` na pasta: os dados vêm do
`openapi.json`, ao lado da documentação, e do `data.json`, do `history.json` e do `calls.json`, ao lado
das estatísticas.

## Usar a API num app

Um app do Aylis não precisa escrever endereço, JSON nem cabeçalho para chamar a API. Em **Projeto → APIs
usadas…**, clique em **+ API…** e escolha o `.aylisproj` dela. A IDE gera um cliente com uma função por
rota, e a tela mostra um exemplo pronto para copiar. Com um `HttpClient` no form, e a origem da API
(`http://127.0.0.1:8080`) no `base_url` dele:

```rust
use crate::generated::clients::Anexos;
use crate::generated::clients::anexos::anexos::ListarRequest;

let api = Anexos::new(self.httpApi.id);
let pedido = ListarRequest { search: Some("nota".into()), ..Default::default() };
api.anexos().listar(ui, pedido).then(ui, self.form.id, |ui, resposta| match resposta {
    Ok(pagina) => { /* pagina.items[0].name, pagina.items[0].size... */ }
    Err(erro) => { aylis::prelude::show_message(ui, &erro.message); }
});
```

- **Os tipos** do pedido vêm da struct da rota, e os da resposta, do **exemplo** que você escreve em
  **Editar… → Documentação**. Sem exemplo, a resposta chega como `HttpResponse`.
- **Entrar:** `api.sign_in(ui, &token)` manda o token em todos os pedidos daquele `HttpClient`, e
  `api.sign_out(ui)` o esquece.
- **A recusa** chega no `Err`, com o `status`, o texto (`message`) e os campos com problema (`fields`).
- **Baixar um arquivo:** a rota com a resposta em bytes ganha também a função `_to`, que grava direto no
  disco, aos pedaços.
- **WebSocket:** `api.anexos().conversar(ui, self.wsConversa.id, pedido)?` liga o `WebSocketClient` na
  rota. As mensagens chegam no `on_message` dele.
- **Eventos (SSE):** `api.anexos().acompanhar(ui, self.evtAvisos.id)?` liga o
  [`EventStreamClient`](rede.md#eventstreamclient). Os eventos chegam no `on_event` dele, e ele volta
  sozinho se a conexão cair.

O cliente acompanha a API. A cada **Gerar código**, a IDE relê o projeto dela, e uma rota que mudou vira
erro de compilação no app. Uma cópia da documentação fica em `apis/<nome>.json`, no projeto: quem não tem
a API na máquina compila do mesmo jeito. No lugar do `.aylisproj`, também serve o OpenAPI em JSON de uma
API que não é do Aylis.

O cliente fica em `generated/clients`: não edite esses arquivos, eles são refeitos a cada **Gerar
código**.

Quem faz o pedido é a tela, pelo `HttpClient`. A resposta fica na memória: o `max_response_size` do
`HttpClient` limita o tamanho (16 MB, se você não mudar). Para um arquivo grande, use a função que grava
(`baixar_to`): ele vai direto para o disco, aos pedaços (o `max_response_size` também vale). No navegador,
ela é o download dele: vale só o nome do arquivo, que vai para a pasta de downloads.

**Numa página da web**, fora do Aylis, use o cliente em TypeScript. É um arquivo só, sem dependências, e
também recebe os eventos (SSE). Ele sai em **Rotas da API → Documentação… → Exportar…**, escolhendo `.ts`:

```ts
const api = new Anexos("https://api.exemplo.com");
api.signIn((await api.conta.entrar({ user, password })).token);
const pagina = await api.anexos.listar({ search: "nota" });
await api.anexos.acompanhar((aviso) => console.log(aviso.event, aviso.data));
```

No terminal:

```powershell
aylis-tool api-client MeuApp.aylisproj --add ../Anexos/Anexos.aylisproj
aylis-tool routes Anexos.aylisproj --client anexos.ts
```

O `examples/AnexosApp` é um app completo feito assim.

## Publicar

- O servidor só atende este computador até você ligar o `allow_network`.
- **Com um proxy na frente** (nginx, Caddy, IIS), o HTTPS fica com ele, e o `allow_network`, desligado se
  ele está no mesmo computador. Diga o endereço dele no `trusted_proxies` (`127.0.0.1`), para o
  `rate_limit`, o registro e o `ctx.remote()` verem quem chamou, e não o proxy.
- **Sem proxy,** dê o certificado e a chave em PEM no `tls_cert` e no `tls_key`: a API fala HTTPS e HTTP/2.
  Um certificado renovado no disco vale em menos de um minuto, sem reiniciar.
- Os [sites que chamam a API pelo navegador](#chamar-a-api-de-outro-site-cors) vão no `cors_origins`.
- `max_body`, `request_timeout`, `max_connections`, `workers` e `rate_limit` limitam o que cada
  pedido gasta.
- As respostas vão [compactadas](#compactação), e o `block_after` [bloqueia quem insiste](#bloquear-quem-insiste).
- Uma conexão que fica parada pelo `request_timeout`, sem receber ou sem mandar nada, é fechada.
- Cada handler ocupa uma das `workers` threads enquanto roda ([como no Indy](#o-handler)). Se os
  seus esperam um banco, aumente esse número: com 64 e consultas de 50 ms, o teto é de 1.280 pedidos
  por segundo. Enviar arquivos não ocupa nenhuma delas, e receber usa até 1.024 threads próprias.
- No Linux, cada conexão é um arquivo aberto. O serviço gerado já pede 65.536; num programa de
  console, confira o `ulimit -n`.
- Ao parar o serviço, os pedidos em andamento têm 10 segundos para terminar.

O `on_request` avisa cada pedido atendido (método, caminho, status, tempo, usuário), e o `on_error`,
a falha ao ligar.

## Testar o handler

A função é comum, e o teste a chama direto:

```rust
let ctx = ApiContext::for_test(Some(ApiUser::new("ana", &[]))).with_state(Banco::de_teste());
let resposta = DmClientes::obter(ObterRequest { id: 7 }, &ctx).unwrap();
assert_eq!(resposta.status, 200);
```

## O que ainda não existe

- Os bancos Oracle e Firebird no `Database`.
