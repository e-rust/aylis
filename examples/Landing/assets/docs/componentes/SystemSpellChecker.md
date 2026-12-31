# SystemSpellChecker

O corretor do sistema como componente (o `NSSpellChecker` no macOS, o `UITextChecker` no iOS, o do Android, o do Windows, o Enchant no Linux; no navegador, o padrão posto pelo app). Sem provedor ligado o campo já usa este: ligado, fica explícito no form, e serve de `fallback` de outro provedor.

**Paleta:** Providers · **componente não visual**

## Propriedades

Só as comuns.

## Em código

No form, o `SystemSpellChecker1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SystemSpellChecker", "name": "SystemSpellChecker1" }
```

E o handler, um método do form (`self.SystemSpellChecker1` já é um `SystemSpellChecker`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("SystemSpellChecker1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)

## Mais sobre o SystemSpellChecker

### O corretor de cada sistema

O `SystemSpellChecker` é o corretor que o campo já usa sem provedor ligado: ligá-lo no
`spell_provider` do `Edit` ou do `Memo` só deixa a escolha explícita no form. Ele também serve
de `fallback` de outro provedor (uma lista de termos que passa o resto do idioma ao sistema).

| Sistema | Motor |
|---|---|
| Windows | o corretor e a previsão de texto do Windows |
| Linux | o Enchant (Hunspell, Aspell, Nuspell, o que estiver instalado) |
| macOS | o `NSSpellChecker` |
| iOS | o `UITextChecker` |
| Android | o corretor do sistema (`TextServicesManager`) |
| Navegador | o `HunspellSpellChecker`, com o dicionário nos assets (o navegador não deixa o app usar o dele) |

```json
{ "class": "SystemSpellChecker", "name": "corretor" },
{ "class": "Memo", "name": "memObs", "spellcheck": true, "spell_provider": "corretor" }
```
