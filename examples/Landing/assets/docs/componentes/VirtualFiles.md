# VirtualFiles

Arquivos para colar ou soltar em outro programa sem gravá-los antes: o app diz os nomes e os tamanhos, e o conteúdo só é lido quando a pessoa cola ou solta. Serve para o que está noutra máquina, num zip ou num banco, e para dar outro nome ou outra pasta a arquivos do disco.

**Paleta:** System · **componente não visual**

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `files` | Arquivos | lista de `VirtualFileItem` | Os arquivos do disco a oferecer, em JSON: `[{"path": "relatório.pdf", "source": "C:/tmp/r1.pdf"}]`. Sem `path`, o nome do próprio arquivo. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `VirtualFiles1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "VirtualFiles", "name": "VirtualFiles1", "on_error": "virtual_files1_error" }
```

E o handler, um método do form (`self.VirtualFiles1` já é um `VirtualFiles`):

```rust
impl FrmPrincipal {
    pub fn virtual_files1_error(&mut self, _ui: &mut Ui, _sender: crate::generated::VirtualFiles, valor: String) {
        println!("{valor}");
    }
}
```
