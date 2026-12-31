# Avatar

![Avatar](img/Avatar.png)

Foto ou iniciais de uma pessoa, redondo (ou quadrado arredondado com a variante `square`), com a presença no canto. Sem foto, as iniciais de `display_name` sobre uma cor tirada do próprio nome (a mesma pessoa tem sempre a mesma cor).

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `display_name` | Nome exibido | texto | Nome da pessoa (as iniciais e a cor saem dele). Não é o `name` do componente. |
| `image` | Imagem | texto | Foto do aplicativo (`assets/...`); vazio = iniciais. |
| `presence` | Presença | um de: `none`, `online`, `away`, `busy`, `offline` | A bolinha de presença no canto: online, ausente, ocupado ou offline; `none`: sem bolinha. |
| `initials` | Iniciais | um de: `two`, `one` | Quantas iniciais sem foto: `two` (a do primeiro e a do último nome) ou `one`. |
| `image_quality` | Qualidade das imagens | um de: `auto`, `fast` | `fast`: a foto reduzida sai pelo filtro linear, mais barato e serrilhado na redução forte; `auto` (o padrão) segue o `image_quality` do form. |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `has_picture` | lógico | Tem uma foto para mostrar: a posta por código ou a de `image` que carregou (o `image` gravado por nome carrega na hora; mudado só pelo Rust, carrega na pintura e até lá conta como foto). |

## Em código

No form, o `Avatar1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Avatar", "name": "Avatar1" }
```

E o handler, um método do form (`self.Avatar1` já é um `Avatar`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let has_picture = self.Avatar1.has_picture(ui);
        println!("has_picture: {has_picture}");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
