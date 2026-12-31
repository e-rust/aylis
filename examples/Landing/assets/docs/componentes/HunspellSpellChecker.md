# HunspellSpellChecker

O corretor do Hunspell como provedor: o dicionário do idioma (`language`, ou o do campo) na pasta `dictionary` dos assets (`pt_BR.aff` e `pt_BR.dic`). O mesmo resultado em todas as plataformas; o dicionário é lido na primeira palavra conferida. Sem o dicionário, ou com ele quebrado, não marca nada e avisa uma vez por idioma: no console e no `on_error`, com os caminhos procurados ou o arquivo que não abriu.

**Paleta:** Providers · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `language` | Idioma | texto | O idioma do dicionário (`pt_BR`); vazio: o do campo, ou o do app. |
| `fallback` | Depois deste | componente | Quem confere depois (outro provedor do corretor). |
| `use_system` | Usar o do sistema | lógico | Sem `fallback`, o do sistema confere depois. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `dictionary` | Dicionário | texto | A pasta dos dicionários nos assets. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_add_word` | o usuário escolheu "Adicionar ao dicionário", com a palavra (o app grava onde quiser) | — |  |
| `on_error` | o dicionário do idioma não foi achado (com os caminhos procurados) ou não abriu; uma vez por idioma | Ao falhar |  |

## Em código

No form, o `HunspellSpellChecker1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "HunspellSpellChecker", "name": "HunspellSpellChecker1", "on_add_word": "hunspell_spell_checker1_add_word" }
```

E o handler, um método do form (`self.HunspellSpellChecker1` já é um `HunspellSpellChecker`):

```rust
impl FrmPrincipal {
    pub fn hunspell_spell_checker1_add_word(&mut self, _ui: &mut Ui, _sender: crate::generated::HunspellSpellChecker, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o HunspellSpellChecker

### O mesmo corretor em todas as plataformas

O `HunspellSpellChecker` lê os dicionários do Hunspell (`.aff` e `.dic`, os mesmos do
LibreOffice e do Firefox) pelo `spellbook`, em Rust puro: marca, sugere e completa igual no
Windows, no Linux, no macOS, no celular e no navegador. No navegador ele é o padrão (o campo sem
provedor usa o dicionário do idioma do app, se estiver nos assets).

- `dictionary`: a pasta dos dicionários nos assets (`assets/dictionaries`).
- `language`: o idioma (`pt_BR`); vazio, o do campo ou o do app. O arquivo procurado é
  `pt_BR.aff` e `pt_BR.dic`, depois `pt-BR` e por fim só `pt`.
- O dicionário é lido na primeira palavra conferida daquele idioma. Sem ele, o provedor não
  marca nada.
- O arquivo em UTF-8; um dicionário antigo em Latin-1 (`SET ISO8859-1`) também é lido. Outras
  codificações: converta para UTF-8 antes.
- `fallback` e `use_system` como no `WordListSpellChecker`: quem confere depois.

```json
{ "class": "HunspellSpellChecker", "name": "hunspell", "language": "pt_BR" },
{ "class": "Memo", "name": "memTexto", "spellcheck": true, "spell_provider": "hunspell" }
```

### Os dicionários e a licença deles

O Aylis não traz dicionários: o app põe nos assets os dos idiomas que usa (a pasta
`assets/dictionaries` liga a feature `hunspell` do app sozinha). Eles não viram pacote de
ferramentas porque são dados do app, que vão junto com ele, e não uma ferramenta da máquina de
quem desenvolve.

Cada dicionário tem a licença dele, escolhida por quem o mantém. Os mais usados vêm do
repositório de dicionários do LibreOffice, com licenças como LGPL, MPL, GPL ou BSD, às vezes mais
de uma à escolha. Antes de publicar:

- leia o `README` ou o `LICENSE` que vem com o dicionário e confira se a licença permite
  distribuir com o seu app;
- leve o arquivo de licença junto, nos assets (`assets/dictionaries/pt_BR.LICENSE.txt`);
- prefira os dicionários com licença permissiva ou de escolha (MPL, LGPL, BSD) quando houver.

O `spellbook` em si é MPL-2.0.
