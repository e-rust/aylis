### Os métodos

`eval` (o script), `back`, `forward` e `reload` valem em todas as linguagens, pelo `invoke`.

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
