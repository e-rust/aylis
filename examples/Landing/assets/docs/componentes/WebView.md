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

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_load` | — | — |  |
| `on_navigate` | — | — |  |
| `on_blocked` | — | — |  |
| `on_message` | — | — |  |

## Em código

No form, o `WebView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "WebView", "name": "WebView1", "on_load": "web_view1_load" }
```

E o handler, um método do form (`self.WebView1` já é um `WebView`):

```rust
impl FrmPrincipal {
    pub fn web_view1_load(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.WebView1.url(ui);
        self.WebView1.set_url(ui, format!("{atual}!"));
    }
}
```

## Mais sobre o WebView

### Os métodos

`eval` (o script), `back`, `forward` e `reload` valem em todas as linguagens, pelo `invoke`.
