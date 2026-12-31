# HelperProcess

Um programa auxiliar do app, que acaba junto com ele: `start()` abre o `program` com os `arguments` (sem janela e sem shell), `stop()` encerra o programa e tudo o que ele abriu, e soltar o componente ou fechar o app faz o mesmo. Cada linha escrita pelo programa chega no `on_output` (a saída) ou no `on_error_output` (a saída de erros), e o fim, no `on_exit`, com o código de saída (-1 quando foi encerrado à força).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `program` | Programa | texto | O executável: o caminho ou um nome do PATH. |
| `arguments` | Argumentos | lista de textos (`["a", "b"]`) | Os argumentos, um por item (cada um chega inteiro ao programa, com espaços e aspas). |
| `directory` | Pasta de trabalho | texto | A pasta em que ele roda; vazia, a do app. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `running` | lógico | O programa está rodando. |
| `pid` | inteiro | O número do processo (0: parado). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_output` | — | — |  |
| `on_error_output` | — | — |  |
| `on_exit` | — | — |  |

## Em código

No form, o `HelperProcess1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "HelperProcess", "name": "HelperProcess1", "on_output": "helper_process1_output" }
```

E o handler, um método do form (`self.HelperProcess1` já é um `HelperProcess`):

```rust
impl FrmPrincipal {
    pub fn helper_process1_output(&mut self, _ui: &mut Ui, _sender: crate::generated::HelperProcess, valor: String) {
        println!("{valor}");
    }
}
```
