# FolderWatcher

Observa a pasta `path` (com as de dentro, se `recursive`) enquanto `enabled`, e avisa no `on_change` (`FolderChangeEvent`) as mudanças juntadas: um aviso ~200 ms depois da última mudança de uma rajada, com todas, uma por arquivo (criado e alterado na mesma rajada é `created`; criado e apagado não aparece; apagado e criado de novo é `modified`).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `path` | Caminho | texto | A pasta observada (relativa à pasta atual do app, ou completa). |
| `recursive` | Incluir subpastas | lógico | Observa também as pastas de dentro. |
| `enabled` | Habilitado | lógico | Observando; desligado, não gasta nada. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `active` | lógico | Está observando de verdade. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |

## Em código

No form, o `FolderWatcher1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FolderWatcher", "name": "FolderWatcher1", "on_change": "folder_watcher1_change" }
```

E o handler, um método do form (`self.FolderWatcher1` já é um `FolderWatcher`):

```rust
impl FrmPrincipal {
    pub fn folder_watcher1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let active = self.FolderWatcher1.active(ui);
        println!("active: {active}");
    }
}
```
