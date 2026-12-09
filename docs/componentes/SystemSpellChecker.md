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
