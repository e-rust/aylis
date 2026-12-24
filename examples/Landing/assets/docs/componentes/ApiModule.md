# ApiModule

Um assunto da API (Clientes, Pedidos), com as rotas (`ApiRoute`) como filhas. Fica num DataModule, que é o fonte dos handlers.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `title` | Título | texto | O nome na tela de rotas e na documentação (vazio: o do componente). |
| `path` | Caminho | texto | O começo do caminho das rotas (`/clientes`). |
| `enabled` | Habilitado | lógico | Desligado, nenhuma rota dele responde (404). |
| `case_insensitive_paths` | Caminho sem diferenciar maiúsculas | um de: `inherit`, `yes`, `no` | O caminho das rotas dele sem diferenciar maiúsculas: como o servidor diz, ou ligado ou desligado só neste módulo. |
| `case_insensitive_params` | Parâmetros sem diferenciar maiúsculas | um de: `inherit`, `yes`, `no` | O nome dos parâmetros sem diferenciar maiúsculas: como o servidor diz, ou só neste módulo. |
| `compression` | Compactação | um de: `inherit`, `gzip`, `brotli`, `none` | A compactação das respostas das rotas dele: como o servidor, ou outra só aqui. |
| `compress_responses` | Compactar respostas | um de: `inherit`, `yes`, `no` | Compacta as respostas das rotas dele: como o servidor diz, ou só aqui. |

### Documentação

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `description` | Descrição | texto | Sobre o assunto do módulo, na documentação. |

## Em código

No form, o `ApiModule1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiModule", "name": "ApiModule1" }
```

E o handler, um método do form (`self.ApiModule1` já é um `ApiModule`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiModule1.title(ui);
        self.ApiModule1.set_title(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
