# WebView

![WebView](img/WebView.png)

Navegador embutido. `url` abre um endereço; sem ele, `html` mostra o texto dado.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `skeleton` | Skeleton ao carregar | lógico | Com o app rodando, enquanto a página carrega, um skeleton no lugar (blocos no tom do fundo): a vista nativa fica por cima dele quando a página aparece. Sem ele, a reserva do designer (a barra de endereço e o aviso). |
| `background_color` | Cor de fundo | cor | A cor da vista antes da primeira pintura da página (sem ela, branca: o clarão num app escuro). O relatório do Tabernáculo, W07. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allowed_origins` | Origens permitidas | texto | Origens que podem mandar mensagens (`https://pagamento.exemplo.com`), separadas por vírgula ou espaço; vazia, a origem do `url` (com `html`, só o próprio conteúdo). |
| `allowed_navigation` | Navegação permitida | texto | Para onde a página pode navegar (origens ou prefixos, separados por vírgula ou espaço); vazia, qualquer lugar. Um endereço fora vira `on_blocked`. |
| `data_dir` | Pasta de dados | texto | A pasta de dados do navegador (cookies, cache); vazia, a do sistema. Um app instalado em `Program Files` precisa de uma pasta gravável (a do usuário). |
| `browser_args` | Argumentos do navegador | texto | Argumentos do navegador do sistema (o WebView2 no Windows), como `--autoplay-policy=no-user-gesture-required`. Valem ao criar a vista; o WebView2 recusa argumentos diferentes na mesma pasta de dados. A depuração remota não é aceita aqui: é o `remote_debugging_port`. |
| `devtools` | Ferramentas de inspeção | lógico | As ferramentas de inspeção da página (o F12 e o "Inspecionar" do botão direito) também no app publicado; num app de depuração, elas já estão ligadas. **Cuidado:** com elas, quem usa o app vê e altera a página e os dados dela, o login guardado inclusive. Vale ao criar a vista. No Windows e no Linux; no macOS, só no app de depuração (a Apple não publica na loja um app com elas). |
| `remote_debugging_port` | Porta da depuração remota | inteiro | A porta da depuração remota (o protocolo do DevTools, CDP), para outro programa deste computador controlar a página: `http://127.0.0.1:<porta>/json`. 0 (o padrão): fechada. **Cuidado:** a porta não tem senha. Enquanto ela está aberta, qualquer programa deste computador lê os cookies e age com o login do usuário. Ligue só quando precisar, e com uma `data_dir` própria: todos os `WebView` da mesma pasta de dados usam a mesma porta, e o WebView2 não abre uma vista com outra opção nela. Vale ao criar a vista. Só no Windows. |
| `sandbox` | Restrições do iframe (sandbox) | texto | O atributo `sandbox` do `<iframe>` no navegador (`allow-scripts allow-forms`...). |
| `scripts` | JavaScript da página | lógico | O JavaScript da página (ligado por padrão). Desligado, a página de outra pessoa (um anexo `.html`) não roda script: no WebView2, no WebKit e no Android pelo próprio navegador; no navegador, o `sandbox` do `<iframe>` sem o `allow-scripts`. Sem script, o `post_message` e o `on_message` da página também não funcionam. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `url` | Endereço (URL) | texto | O endereço aberto (`https://...`); vazio: mostra o `html`. |
| `html` | Conteúdo (HTML) | texto | O HTML mostrado quando não há `url`. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `message_url` | texto | A URL de quem mandou a última mensagem (vale dentro do `on_message`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_load` | — | — |  |
| `on_navigate` | — | — |  |
| `on_blocked` | — | — |  |
| `on_message` | — | — |  |
| `on_devtools_result` | a resposta de um `devtools_call`, em JSON: `{"id": 1, "result": {...}}` ou `{"id": 1, "error": "..."}` | — |  |
| `on_devtools_event` | um evento ligado pelo `devtools_subscribe`, em JSON: `{"method": "Network.requestWillBeSent", "params": {...}}` | — |  |

## Em código

No form, o `WebView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "WebView", "name": "WebView1", "on_load": "web_view1_load" }
```

E o handler, um método do form (`self.WebView1` já é um `WebView`):

```rust
impl FrmPrincipal {
    pub fn web_view1_load(&mut self, _ui: &mut Ui, _sender: crate::generated::WebView, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o WebView

### Os métodos

`eval` (o script), `back`, `forward` e `reload` valem no código e pelo nome, no `invoke`.

### O protocolo do DevTools sem porta

No Windows, o app comanda a página pelo protocolo do DevTools (CDP) pela própria vista, sem
abrir o `remote_debugging_port` (que deixa qualquer programa da máquina entrar). Serve para ler o
console e a rede, achar elementos, clicar e digitar, como as ferramentas de desenvolvedor:

```rust
// Os eventos de um domínio só chegam depois do `enable` dele.
let _ = self.webPagina.devtools_subscribe(ui, "Runtime.consoleAPICalled");
let _ = self.webPagina.devtools_subscribe(ui, "Network.requestWillBeSent");
let _ = self.webPagina.devtools_call(ui, "Runtime.enable", "");
let _ = self.webPagina.devtools_call(ui, "Network.enable", "");
let numero = self.webPagina.devtools_call(ui, "Runtime.evaluate", r#"{"expression": "document.title"}"#);
```

- `devtools_call(método, parâmetros)` devolve o número da chamada; a resposta chega no
  `on_devtools_result` como `{"id": n, "result": {...}}` ou `{"id": n, "error": "..."}`.
- `devtools_subscribe(evento)` liga um evento, que chega no `on_devtools_event` como
  `{"method": "...", "params": {...}}`.
- Fora do Windows (o WebKit do Linux e do macOS, o WebView do Android e o navegador não têm esse
  canal), a resposta do `devtools_call` é um erro, e o `devtools_subscribe` não faz nada.
- O exemplo `webview_devtools` do `aylis-platform-winit` mostra tudo junto.
