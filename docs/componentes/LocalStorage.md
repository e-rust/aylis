### Métodos

| Método | O que faz |
|---|---|
| `read(key, default)` | O texto guardado em `key`, ou `default` se não houver. |
| `write(key, value)` | Guarda `value` em `key`, já gravado (o app pode fechar logo depois). |
| `remove(key)` | Apaga `key`. |
| `contains(key)` | Se há algo guardado em `key`. |
| `keys()` | As chaves deste componente (sem o `prefix`), em ordem alfabética. |
| `clear()` | Apaga as chaves deste componente (todas as do app, com o `prefix` vazio). |
| `data_dir()` | A pasta de dados do app neste sistema, criada se preciso (no navegador, vazio). |
| `cache_dir()` | A do que pode ser baixado de novo: o sistema pode apagar. |

O `prefix` que termina em letra ou número ganha um `.` na frente das chaves (`app` grava
`app.idioma`): assim o `clear` do `app` não apaga as chaves do `app2`. A chave não pode ser vazia
nem ter `;` (o separador da lista do `keys`).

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
