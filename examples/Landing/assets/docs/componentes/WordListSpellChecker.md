# WordListSpellChecker

Os termos do negócio (produtos, clientes, siglas) para o corretor e o completar: numa lista (`words`, separados por `;`) ou num arquivo dos assets (`file`, um por linha). A lista conhece os termos; o resto do idioma fica com quem vem depois: o `fallback` (outro provedor do corretor) ou, sem ele, o do sistema (`use_system`). Sem nenhum dos dois, a lista é um dicionário fechado (o que não está nela é marcado).

**Paleta:** Providers · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `fallback` | Depois deste | componente | Quem confere depois da lista (outro provedor do corretor). |
| `use_system` | Usar o do sistema | lógico | Sem `fallback`, o corretor do sistema confere depois da lista; desligado, a lista sozinha. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `words` | Palavras | lista de textos (separados por `;`) | Os termos, separados por `;`. |
| `file` | Arquivo | texto | Um arquivo dos assets com mais termos, um por linha (`assets/termos.txt`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_add_word` | — | — |  |

## Em código

No form, o `WordListSpellChecker1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "WordListSpellChecker", "name": "WordListSpellChecker1", "on_add_word": "word_list_spell_checker1_add_word" }
```

E o handler, um método do form (`self.WordListSpellChecker1` já é um `WordListSpellChecker`):

```rust
impl FrmPrincipal {
    pub fn word_list_spell_checker1_add_word(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.WordListSpellChecker1.file(ui);
        self.WordListSpellChecker1.set_file(ui, format!("{atual}!"));
    }
}
```

## Mais sobre o WordListSpellChecker

### Os termos do negócio

O corretor do sistema marca nomes de produtos, de clientes e siglas que ele não conhece. O
`WordListSpellChecker` conhece esses termos e deixa o resto do idioma para quem vem depois: o
`fallback` (outro provedor do corretor) ou, sem ele, o do sistema (`use_system`, ligado por
padrão). Uma palavra é marcada só se todos da cadeia a desconhecem; as sugestões e o completar
trazem os termos primeiro.

- `words`: os termos, separados por `;`.
- `file`: um arquivo dos assets com mais termos, um por linha (`#` comenta), lido na primeira
  palavra conferida.
- Sem `fallback` e com `use_system` desligado, a lista vira um dicionário fechado: o que não
  está nela é marcado.

```json
{ "class": "WordListSpellChecker", "name": "termos", "words": "Aylis;DataGrid", "file": "assets/termos.txt" },
{ "class": "Edit", "name": "edtProduto", "spellcheck": true, "autocomplete": true, "spell_provider": "termos" }
```

### Adicionar ao dicionário

"Adicionar ao dicionário", no clique direito de uma palavra marcada, põe a palavra na lista em
execução e dispara o `on_add_word` com ela: o app grava onde quiser (no banco, num arquivo) para
a próxima vez.
