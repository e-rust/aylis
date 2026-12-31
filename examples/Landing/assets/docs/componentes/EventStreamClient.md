# EventStreamClient

Uma conexão de eventos do servidor (SSE, componente não visual), com reconexão. `url` é o endereço; com o `http_client`, ele pode ser só o caminho, e a conexão usa o `base_url`, os cabeçalhos (a credencial) e o provedor daquele `HttpClient`, relidos a cada reconexão.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `url` | Endereço (URL) | texto | O endereço dos eventos; com o `http_client`, pode ser só o caminho. |
| `http_client` | Cliente HTTP | componente | O `HttpClient` de onde vêm o começo do endereço, a credencial e o provedor. |
| `headers` | Cabeçalhos | lista de `HttpHeader` | Outros cabeçalhos (a lista de `{name, value}`); vencem os do `http_client`. |
| `active` | Ativo | lógico | Conecta (fora do designer); desligado, fecha. |
| `auto_reconnect` | Reconectar sozinho | lógico | Reconecta sozinho quando a conexão cai. |
| `reconnect_delay` | Espera para reconectar | duração (ms) | A primeira espera para reconectar, em milissegundos. |
| `reconnect_max_delay` | Maior espera para reconectar | duração (ms) | A maior espera para reconectar, em milissegundos. |
| `connect_timeout` | Tempo limite para conectar | duração (ms) | O prazo para o servidor responder, em milissegundos (0: sem prazo). |
| `idle_timeout` | Fechar a parada após | duração (ms) | Sem chegar nada por este tempo, a conexão é dada como perdida, em milissegundos (0: espera para sempre). Os servidores mandam um sinal de vida a cada 15 a 30 segundos. |
| `max_message_size` | Maior mensagem | inteiro | O maior evento aceito, em bytes (acima disso a conexão fecha). |
| `allow_http` | Aceitar HTTP sem TLS | lógico | Aceita `http://` sem TLS para fora deste computador (o `http_client` também pode aceitar). |
| `last_event_id` | Último evento recebido | texto | O `id` do último evento recebido. Guarde-o para continuar de onde parou em outra execução. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `connected` | lógico | A conexão está aberta. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_open` | o servidor aceitou a conexão | Ao abrir |  |
| `on_event` | chegou um evento do servidor | — |  |
| `on_close` | o form fechou | Ao fechar |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `EventStreamClient1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "EventStreamClient", "name": "EventStreamClient1", "on_open": "event_stream_client1_open" }
```

E o handler, um método do form (`self.EventStreamClient1` já é um `EventStreamClient`):

```rust
impl FrmPrincipal {
    pub fn event_stream_client1_open(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let connected = self.EventStreamClient1.connected(ui);
        println!("connected: {connected}");
    }
}
```
