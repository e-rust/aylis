# ApiFiles

Os arquivos de um site, entregues pela própria API como num nginx: o navegador abre o endereço e recebe o `index.html`, os scripts e as imagens. Com a tela e a API no mesmo endereço, não é preciso configurar o CORS nem publicar duas coisas.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `path` | Caminho | texto | O começo do endereço, fora do `base_path`; `/`: o site inteiro. |
| `source` | Origem | um de: `folder`, `project`, `memory` | De onde vêm os arquivos. |
| `folder` | Pasta | texto | A pasta: com `source = folder`, um caminho do computador (um relativo vale ao lado do executável); com `project`, uma dentro dos `assets` (`assets/site`). |
| `index_page` | Página inicial | texto | A página que abre numa pasta. |
| `single_page` | Página única | lógico | O site é uma página só, que monta as telas pelo endereço (React, Vue, Angular): um caminho que não é arquivo (`/clientes/7`) abre o `index_page` da raiz, em vez de um 404. |
| `enabled` | Habilitado | lógico | Desligado, os arquivos não saem. |

### Cache

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `cache_browser` | Guardar no navegador por | duração (ms) | Por quanto tempo o navegador usa um arquivo sem perguntar se mudou; 0: pergunta sempre, e o que não mudou não vem de novo. As páginas HTML perguntam sempre. Use um tempo quando o nome do arquivo muda com o conteúdo (`app.3f9c2a.js`). |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `content_security_policy` | Política de conteúdo (CSP) | texto | O que o navegador pode carregar e executar no site (o cabeçalho `Content-Security-Policy`): `default-src 'self'; script-src 'self' 'wasm-unsafe-eval' {scripts}`. O `{scripts}` vira os códigos dos scripts escritos na própria página, como o que abre um app web do Aylis: só eles rodam, sem o `'unsafe-inline'`. Vazio: sem o cabeçalho. |

## Em código

No form, o `ApiFiles1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiFiles", "name": "ApiFiles1" }
```

E o handler, um método do form (`self.ApiFiles1` já é um `ApiFiles`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiFiles1.path(ui);
        self.ApiFiles1.set_path(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
