# ApiRoute

Uma rota da API: filha de um `ApiModule`. O servidor confere o acesso, a permissão e os parâmetros antes de chamar o `handler`.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `kind` | Tipo | um de: `request`, `websocket`, `events` | Um pedido com resposta, ou uma conexão que fica aberta: `websocket` (mensagens nos dois sentidos) ou `events` (só do servidor para quem chama). |
| `methods` | Métodos | vários de: `get`, `post`, `put`, `patch`, `delete` | Os métodos HTTP que a rota atende: quase sempre um; vários (ou `any`, todos) para uma rota antiga que responde igual a GET e a POST, com o mesmo handler (o `ctx.method()` diz qual veio). Uma rota que fica aberta é só GET. |
| `path` | Caminho | texto | O caminho depois do módulo (`/{id}`); vazio: o do módulo. |
| `handler` | Handler | texto | A função no fonte do DataModule (`fn(XRequest, &ApiContext) -> Result<ApiResponse, ApiError>`). |
| `params` | Parâmetros | lista de `ApiParam` | Os parâmetros do caminho, da query, dos cabeçalhos e do corpo (JSON). |
| `rules` | Regras de validação | lista de `ApiRule` | As regras entre os parâmetros (JSON): `one_of` (exatamente um), `any_of` (ao menos um), `exclusive` (no máximo um) e `all_or_none`, com grupos `a+b` que vão juntos. O servidor recusa com 400, dizendo a regra; a documentação a mostra na rota. |
| `stream_body` | Receber aos pedaços | lógico | O corpo chega aos pedaços ao handler (`ctx.reader()`), sem passar inteiro pela memória: para receber arquivos. O `request_timeout` vira o tempo sem chegar nada, e não o do envio todo. |
| `compression` | Compactação | um de: `inherit`, `gzip`, `brotli`, `none` | A compactação das respostas dela: como o módulo, ou outra só aqui. |
| `compress_responses` | Compactar respostas | um de: `inherit`, `yes`, `no` | Compacta as respostas dela: como o módulo diz, ou só aqui. |
| `enabled` | Habilitado | lógico | Desligada, responde 404. |

### Cache

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `cache_time` | Guardar a resposta por | duração (ms) | Guarda a resposta (200, de um GET) na memória por este tempo: os pedidos iguais a recebem sem rodar o handler, e os que chegam juntos esperam o primeiro. O acesso, a permissão e os limites continuam conferidos em cada pedido. São iguais os de mesmo caminho, query e parâmetros: um cabeçalho que muda a resposta precisa estar no `params`. 0: não guarda. |
| `cache_by` | De quem é a guardada | um de: `caller`, `everyone` | De quem é a resposta guardada. Nasce separada por usuário. |
| `cache_names` | Nomes no cache | lista de textos (`["a", "b"]`) | Os nomes com que o `cache_clear` e o `ctx.clear_cache` limpam o que esta rota guardou; entre chaves, o valor de um parâmetro (`["clientes", "cliente {id}"]`). |
| `cache_browser` | Guardar no navegador por | duração (ms) | Por quanto tempo quem recebeu (o navegador, o app) usa a resposta sem perguntar de novo: limpar não alcança essa cópia. 0: pergunta sempre, e o que não mudou volta como 304, sem o corpo. |
| `cache_clear` | Limpa no cache | lista de textos (`["a", "b"]`) | Os nomes que esta rota limpa quando dá certo (`["clientes", "cliente {id}"]`, ou `*` para todos): a que grava limpa o que as de leitura guardaram. Com o `multi_instance`, também nas outras cópias, em menos de um segundo. |

### Documentação

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `summary` | Resumo | texto | Uma frase sobre o que a rota faz. |
| `description` | Descrição | texto | Os detalhes da rota, na documentação. |
| `replies` | Respostas | lista de `ApiReply` | O que ela responde, na documentação: o status, quando e um exemplo. As recusas do servidor (400, 401, 403, 409, 429) já entram sozinhas. |
| `deprecated` | Em desuso | lógico | Em desuso: continua atendendo, e a documentação avisa para não começar a usar. |

### Limites

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `max_body` | Maior corpo (bytes) | inteiro | O maior corpo desta rota, em bytes; 0: o `max_body` do servidor. |
| `max_concurrent` | Pedidos ao mesmo tempo | inteiro | Pedidos que a rota atende ao mesmo tempo; 1: um por vez; 0: sem limite. |
| `lock_by` | Um por vez para | lista de textos (`["a", "b"]`) | Um pedido por vez para o mesmo valor: os parâmetros que formam a chave (`pedido`). Também `@user` (quem chama), `@user.campo` (um dado dele, como a empresa) e `@address`. Com o parâmetro ausente, não trava. |
| `lock_name` | Trava dividida | texto | Divide a trava do `lock_by` com as rotas que têm o mesmo nome aqui (faturar e cancelar o mesmo pedido); vazio: a trava é só desta rota. |
| `when_busy` | Ocupada | um de: `reject`, `wait` | O que fazer com quem chega com a rota ou o valor ocupado: recusar ou deixar esperando a vez. |
| `rate_limit` | Pedidos por minuto | inteiro | Pedidos por minuto nesta rota; 0: sem limite. Conta também o `rate_limit` do servidor. |
| `rate_by` | Por minuto, contar por | um de: `caller`, `address`, `everyone` | De quem são os pedidos que o `rate_limit` conta. |
| `repeat` | Repetir | um de: `off`, `key`, `key_required`, `content` | Como reconhecer o pedido repetido (a rede caiu, o clique duplo): ele recebe a resposta do primeiro, sem rodar o handler de novo. Só a que deu certo é guardada. |
| `repeat_window` | Tempo do repetido | duração (ms) | Por quanto tempo um repetido é reconhecido; 0: um dia pela chave, 10 segundos pelo conteúdo. |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `access` | Acesso | um de: `authenticated`, `public` | Nasce protegida; `public` deixa qualquer um chamar. |
| `permission` | Permissão | lista de textos (`["a", "b"]`) | As permissões que quem chama precisa ter, todas. |

## Em código

No form, o `ApiRoute1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiRoute", "name": "ApiRoute1" }
```

E o handler, um método do form (`self.ApiRoute1` já é um `ApiRoute`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiRoute1.path(ui);
        self.ApiRoute1.set_path(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
