# McpServer

Liga o app a agentes de IA pelo MCP. `active` liga (fora do designer); `port` 0 escolhe uma porta livre (o endereço fica em `url`). Nasce aceitando só conexões deste computador, com o token. `allow_network` atende também os outros aparelhos da rede, e `require_token` desligado dispensa o token. **O risco:** o agente faz pelo app tudo o que o `expose_ui` e as ferramentas deixarem, e o tráfego vai sem cifra (HTTP). Na rede, com o token, quem escuta a rede pode lê-lo; na rede e sem o token, qualquer aparelho dela comanda o app. Use só numa rede de confiança, de preferência com `read_only` e com `forms`. Páginas de outros sites são recusadas sempre.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `active` | Ativo | lógico | Liga o servidor (fora do designer); desligado, ele para. |
| `port` | Porta | inteiro | A porta em `127.0.0.1`; 0: uma porta livre (o endereço fica em `url`). |
| `token_env` | Variável do token | texto | O nome da variável de ambiente que traz o token (vazio: nenhuma). Com a variável ausente ou vazia, não liga (o `on_error`), em vez de um token que o agente não sabe. |
| `server_name` | Nome do servidor | texto | O nome que o agente vê (vazio: o nome do componente). |
| `server_version` | Versão do servidor | texto | A versão que o agente vê (`serverInfo.version`); vazia: a do app (a da publicação). |
| `instructions` | Instruções | texto | O que o agente lê ao conectar: para que serve o app e como usar as ferramentas. |
| `expose_ui` | Expor a tela | lógico | Dá ao agente as ferramentas genéricas de tela (ler a árvore, mexer em propriedades, clicar, os dados). |
| `read_only` | Somente leitura | lógico | Das ferramentas de tela, só as que leem (nenhuma muda a tela nem os registros). |
| `forms` | Forms liberados | texto | Os forms que o agente alcança, por nome separados por vírgula; vazio: todos. |
| `call_timeout` | Tempo limite da chamada | duração (ms) | Quanto uma chamada pode demorar, em milissegundos (vale ao ligar). |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allow_network` | Atender a rede | lógico | Atende também os outros aparelhos da rede. Desligado (o padrão), só este computador. |
| `require_token` | Exigir token | lógico | Só atende quem manda o token (o padrão). Desligado, qualquer programa que alcance a porta comanda o app; com `allow_network`, qualquer aparelho da rede. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `url` | texto | O endereço dos clientes (vazio: parado). |
| `running` | lógico | O servidor está no ar. |
| `last_error` | texto | A falha da última tentativa de ligar (vazia: nenhuma). |
| `token` | texto | O segredo que o agente precisa mandar (só em execução, nunca no form gravado); vazio: o da variável `token_env` ou, sem ela, um aleatório gerado ao ligar. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_call` | — | — | sim (recusar com a exceção) |
| `on_result` | — | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `McpServer1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "McpServer", "name": "McpServer1", "on_call": "mcp_server1_call" }
```

E o handler, um método do form (`self.McpServer1` já é um `McpServer`):

```rust
impl FrmPrincipal {
    pub fn mcp_server1_call(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let url = self.McpServer1.url(ui);
        let running = self.McpServer1.running(ui);
        let last_error = self.McpServer1.last_error(ui);
        println!("url: {url}, running: {running}, last_error: {last_error}");
    }
}
```
