# ApiTable

Uma tabela do banco na API, sem escrever as rotas: a lista por partes, um registro, e a gravação do que mudou num `ClientDataSet` (o delta do `apply_updates`), com mestre e detalhe. Fica num `ApiModule` e usa o `database` do `ApiServer`.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `path` | Caminho | texto | O caminho depois do módulo; vazio: o do módulo. Num detalhe, depois do registro do mestre; vazio: o nome da tabela. |
| `handler` | Handler | texto | A função no fonte do DataModule que roda antes de gravar cada registro, na mesma transação: ela muda os valores, ou recusa com um erro (`fn(&mut ApiChange, &Db, &ApiContext) -> Result<(), ApiError>`). |
| `compression` | Compactação | um de: `inherit`, `gzip`, `brotli`, `none` | A compactação das respostas das rotas dela: como o módulo, ou outra só aqui. |
| `compress_responses` | Compactar respostas | um de: `inherit`, `yes`, `no` | Compacta as respostas das rotas dela: como o módulo diz, ou só aqui. |
| `enabled` | Habilitado | lógico | Desligada, responde 404. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `table` | Tabela | texto | A tabela, com o esquema se preciso (`vendas.pedidos`). |
| `key_fields` | Campos chave | lista de textos (`["a", "b"]`) | As colunas da chave. Uma só, com o valor vazio ou negativo num registro novo, é a que o banco gera. |
| `fields` | Campos | lista de textos (`["a", "b"]`) | As colunas que a API entrega e grava; `*`: todas, também as que a tabela ganhar depois. |
| `read_only_fields` | Campos só leitura | lista de textos (`["a", "b"]`) | As que saem e nunca são gravadas pelo que veio de quem chama (o `handler` ainda pode). |
| `filter_fields` | Campos que filtram | lista de textos (`["a", "b"]`) | As colunas que filtram a lista, cada uma num parâmetro (`?cidade=Recife`, `?nome=Ana%`). |
| `order_by` | Ordem | lista de textos (`["a", "b"]`) | A ordem de quando ninguém pede outra (`["nome", "total desc"]`); vazia: a da chave. |
| `master_fields` | Campos mestre | lista de textos (`["a", "b"]`) | Num detalhe, a ligação com o mestre: `pedido_id=id`. |
| `data_set` | Conjunto de dados | texto | Num detalhe, o nome do `ClientDataSet` dele no app; vazio: o da tabela ou deste componente. |

### Limites

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `page_size` | Registros por resposta | inteiro | O maior número de registros por resposta. |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `scope` | Alcance | lista de textos (`["a", "b"]`) | Só os registros de quem chama: `empresa_id=@user.empresa`. Vale na leitura e na gravação, e o registro novo já nasce com o valor. Também `@user`. |
| `actions` | Ações | vários de: `read`, `insert`, `update`, `delete` | O que se pode fazer. |
| `access` | Acesso | um de: `authenticated`, `public` | Nasce protegida; `public` deixa qualquer um chamar. Num detalhe, vale a do mestre. |
| `permission` | Permissão | lista de textos (`["a", "b"]`) | As permissões para ler. Num detalhe, valem as do mestre. |
| `write_permission` | Permissão para gravar | lista de textos (`["a", "b"]`) | As que gravar também pede. |

## Em código

No form, o `ApiTable1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiTable", "name": "ApiTable1" }
```

E o handler, um método do form (`self.ApiTable1` já é um `ApiTable`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiTable1.table(ui);
        self.ApiTable1.set_table(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
