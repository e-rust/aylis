# Permissions

Consulta e pede as permissões do aparelho (câmera, microfone, localização, notificações, fotos, contatos, agenda, bluetooth).

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `permissions` | Permissões | lista de textos (`["a", "b"]`) | As permissões que o app usa (`["camera", "location"]`): a publicação as declara e o `request_all` pede todas. |
| `reasons` | Motivos | lista de `PermissionReason` | Por que o app usa cada uma (o iOS mostra ao pedir), em JSON (`PERMISSION_REASON`): `[{"permission": "camera", "reason": "Para a foto do perfil"}]`. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_result` | o usuário respondeu o pedido: cada permissão com a resposta | — |  |

## Em código

No form, o `Permissions1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Permissions", "name": "Permissions1", "on_result": "permissions1_result" }
```

E o handler, um método do form (`self.Permissions1` já é um `Permissions`):

```rust
impl FrmPrincipal {
    pub fn permissions1_result(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Permissions1: on_result");
    }
}
```
