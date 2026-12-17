# ApiOpenId

Um provedor de login externo (OpenID Connect): Google, Microsoft Entra, Keycloak, Auth0... Quem já entrou nele chama a API com o token que recebeu, no `Authorization: Bearer`, ao lado dos modos do `auth` do `ApiServer`. Um componente por provedor, no mesmo DataModule ou em outro.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `enabled` | Habilitado | lógico | Desligado, os tokens deste provedor são recusados. |

### Segurança

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `issuer` | Provedor (endereço) | texto | O endereço do provedor, como no `iss` dos tokens (`https://accounts.google.com`). |
| `audience` | Código do app no provedor | lista de textos (separados por `;`) | O código do seu aplicativo no provedor (o `aud` dos tokens); vários, separados por `;`. Obrigatório: sem ele, um token dado a outro site serviria aqui. |
| `permissions_claim` | Campo das permissões | texto | O campo do token com as permissões: uma lista ou um texto com espaços. Com ponto, um campo dentro de outro (`realm_access.roles`, no Keycloak). Vazio: nenhuma. |
| `user_prefix` | Prefixo do usuário | texto | O começo do código do usuário (`google:1234`): separa os do provedor dos seus. |

## Em código

No form, o `ApiOpenId1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "ApiOpenId", "name": "ApiOpenId1" }
```

E o handler, um método do form (`self.ApiOpenId1` já é um `ApiOpenId`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.ApiOpenId1.issuer(ui);
        self.ApiOpenId1.set_issuer(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
