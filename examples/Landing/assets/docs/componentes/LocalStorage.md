# LocalStorage

Pares de chave e texto que ficam de uma execução para a outra. Com `prefix`, as chaves deste componente ficam separadas das de outro (`prefs.` e `cache.`, por exemplo): `read`, `write`, `keys` e `clear` só veem as dele.

**Paleta:** System · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `prefix` | Prefixo | texto | Vai na frente de toda chave deste componente. |

## Em código

No form, o `LocalStorage1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "LocalStorage", "name": "LocalStorage1" }
```

E o handler, um método do form (`self.LocalStorage1` já é um `LocalStorage`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.LocalStorage1.prefix(ui);
        self.LocalStorage1.set_prefix(ui, format!("{atual}!"));
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o LocalStorage

### Métodos

| Método | O que faz |
|---|---|
| `read(key, default)` | O texto guardado em `key`, ou `default` se não houver. |
| `write(key, value)` | Guarda `value` em `key`, já gravado (o app pode fechar logo depois). |
| `remove(key)` | Apaga `key`. |
| `contains(key)` | Se há algo guardado em `key`. |
| `keys()` | As chaves deste componente (sem o `prefix`), em ordem alfabética. |
| `clear()` | Apaga as chaves deste componente (todas as do app, com o `prefix` vazio). |

Os valores são texto: um número ou uma escolha vão como texto (`"2"`, `"en"`), e o que tem
mais partes, em JSON.

### Onde fica guardado

| Plataforma | Onde |
|---|---|
| Navegador | o `localStorage` da página, por endereço do site (as chaves levam `aylis.app:` na frente) |
| Windows, Linux, macOS | `storage.json` na pasta de dados do app (`%LOCALAPPDATA%\<app>` no Windows), a mesma do `remember_placement` |
| Android, iOS | `storage.json` na pasta interna do app |

Nada é cifrado: não guarde senha nem token. Para muitos dados, use um `ClientDataSet`.

### Exemplo

O idioma escolhido num seletor, para a próxima visita abrir nele:

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let idioma = self.stoPreferencias.read(ui, "idioma", "pt-BR")?;
        aylis::Application::set_language(ui, &idioma);
        Ok(())
    }

    pub fn cbx_idioma_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<(), String> {
        let i = self.cbxIdioma.item_index(ui).max(0) as usize;
        let idioma = self.cbxIdioma.items(ui).get(i).cloned().unwrap_or_default();
        self.stoPreferencias.write(ui, "idioma", &idioma)
    }
}
```
