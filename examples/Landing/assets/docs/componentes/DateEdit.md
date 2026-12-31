# DateEdit

![DateEdit](img/DateEdit.png)

Campo de data com calendário suspenso. Digite no formato do idioma ou escolha no calendário (clique no ícone, Alt+↓ ou F4). `date` é ISO; `on_change` traz a data ISO (vazia ao apagar). Também aceita o ISO, a data sem o ano (o atual) e o ano com 2 dígitos (o mais perto de hoje); o texto que não é data fica no campo, marcado como erro, e a data não muda. No campo, ↑/↓ somam um dia ao valor; com o calendário aberto, as setas andam o destaque nele (↑ volta uma semana) e o Enter escolhe.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Exemplo: Conferir que o fim do período não vem antes do início

Os dois campos chamam o mesmo handler, que chega com a data (`Option<Date>`: vazio é `None`). O erro aparece embaixo do campo "Até" (`error`) enquanto o período estiver ao contrário.

O form:

```json
{
  "aylis": 1,
  "root": {
    "class": "Form",
    "name": "frmDateEditRange",
    "caption": "Período",
    "width": 400,
    "height": 220,
    "padding": 16,
    "children": [
      {
        "class": "DateEdit",
        "name": "dtInicio",
        "on_change": "periodo_change",
        "label": "De",
        "height": 56,
        "align": "top"
      },
      {
        "class": "DateEdit",
        "name": "dtFim",
        "on_change": "periodo_change",
        "label": "Até",
        "height": 56,
        "align": "top",
        "margins": [0, 8, 0, 0]
      }
    ]
  }
}
```

E o código dele:

```rust
use aylis::prelude::*;

use crate::generated::FrmDateEditRange;

impl FrmDateEditRange {
    pub fn periodo_change(&mut self, ui: &mut Ui, _sender: crate::generated::DateEdit, _data: Option<Date>) {
        let erro = match (self.dtInicio.date(ui), self.dtFim.date(ui)) {
            (Some(inicio), Some(fim)) if fim < inicio => format!("O fim vem antes do início ({inicio})."),
            _ => String::new(),
        };
        self.dtFim.set_error(ui, erro);
    }
}
```

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `show_button` | Mostrar o botão | lógico | Mostra o botão do calendário (o padrão). Desligado, o campo é só de digitar: nem o clique na ponta nem F4 e Alt+↓ abrem o calendário. |
| `placeholder` | Texto de exemplo | texto | Texto apagado mostrado enquanto o campo está vazio. |
| `border` | Borda | lógico | A borda da caixa (desligada: só o texto, sem o contorno nem o traço do foco; dentro de um painel ou numa tabela). Ligada por padrão. |
| `plain` | Só o texto | lógico | Só o texto: sem o fundo do tema (um `fill` próprio ainda vale), sem a borda e sem o padding. Com o `auto_size`, o campo é só as letras e cresce para a direita. |
| `icon` | Ícone | texto | Ícone à esquerda do texto (a lupa da busca); vazio: nenhum. |
| `label` | Rótulo | texto | Rótulo do campo, que sobe para a borda com foco ou com texto; vazio: sem rótulo. |
| `helper` | Texto de ajuda | texto | Texto de ajuda embaixo do campo (o `error` aparece no lugar dele quando há). |
| `counter` | Contador | lógico | Mostra o contador de caracteres embaixo (`3/20` com `max_length`). |
| `prefix` | Prefixo | texto | Texto fixo antes do valor (`R$`), fora do que é editado. |
| `suffix` | Sufixo | texto | Texto fixo depois do valor (`kg`), fora do que é editado. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `min` | Mínimo | data (ISO, `2026-10-24`) | A primeira data aceita (ISO). Vazia = sem limite. |
| `max` | Máximo | data (ISO, `2026-10-24`) | A última data aceita (ISO). Vazia = sem limite. |
| `max_length` | Tamanho máximo | inteiro | Limite de caracteres; 0 = sem limite. Vale para o que o usuário digita e cola (o emoji entra inteiro ou não entra); o `text` gravado pelo código fica como veio, sem cortar o dado (como o `maxlength` do HTML). |
| `read_only` | Somente leitura | lógico | Mostra e deixa selecionar e copiar, mas não deixa editar. |
| `password` | Senha (esconde o texto) | lógico | Mostra `•` no lugar dos caracteres e bloqueia copiar/recortar. |
| `sensitive` | Dado pessoal (LGPD: mascarado nas gravações) | lógico | Dado pessoal (LGPD): as gravações do `EventRecorder` mascaram o que é digitado aqui, a não ser com o `record_sensitive` dele ligado. Liga e desliga em tempo de execução. |
| `auto_select` | Selecionar ao entrar | lógico | Ganhar o foco seleciona o texto todo (ligado por padrão). |
| `clear_button` | Botão de limpar | lógico | Um "×" à direita que apaga o texto (só aparece com texto). |
| `mask` | Máscara | texto | Máscara de digitação: `#` dígito, `A` letra, `X` letra ou dígito, o resto entra sozinho (`(##) #####-####`); vazio: livre. |
| `rules` | Regras de validação | lista de textos (`["a", "b"]`) | Regras conferidas ao sair do campo e por `validate_form` (`["required", "email", "min:3", "max:20", "number", "cpf"]`); vazio: nenhuma. |
| `spellcheck` | Corretor ortográfico | lógico | Sublinha as palavras erradas (o motor de texto da plataforma ou o do app); o clique direito numa delas mostra as correções. |
| `autocomplete` | Completar sozinho | lógico | Completa a palavra enquanto digita: o resto aparece apagado depois do cursor e o Tab (ou a seta para a direita) aceita. |
| `language` | Idioma | texto | Idioma da correção e das sugestões (`"pt-BR"`); vazio: o do sistema. |
| `spell_provider` | Provedor do corretor | componente | O provedor do corretor (`SystemSpellChecker`, `WordListSpellChecker`, `HunspellSpellChecker`); vazio: o motor do sistema. |
| `keyboard_suggestions` | Sugestões do teclado | lógico | Celular: a faixa de sugestões e a correção automática do teclado do sistema (desligue em códigos, logins, identificadores). |
| `content_type` | Conteúdo (gerenciador de senhas) | um de: `none`, `username`, `password`, `new_password`, `one_time_code` | O que o campo guarda, para o gerenciador de senhas do celular oferecer preencher e guardar: `username` e `password` no login, `new_password` no cadastro e na troca, `one_time_code` no código por mensagem. Padrão `none`: nada é oferecido, também num campo de senha. |
| `keyboard_image_types` | Imagens aceitas do teclado | lista de textos (`["a", "b"]`) | Os tipos de imagem que o teclado do celular pode mandar (`image/gif`, `image/png`), com o `on_keyboard_image` ligado; vazio: PNG, JPEG, GIF e WebP. |
| `text_menu` | Menu de texto | lógico | O menu de texto padrão (Recortar, Copiar, Colar, Selecionar tudo) no botão direito e no toque longo, que no toque seleciona a palavra (com as alças para ajustar). Só abre quando nem o campo nem um pai tem `popup_menu`. Ligado por padrão. |

### Cursor

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `caret_color` | Cor do cursor | cor | Cor do cursor; vazio: a cor do texto. |
| `caret_width` | Largura do cursor | número | Largura do cursor (linha) ou altura (sublinhado), em pontos. |
| `caret_style` | Forma do cursor | um de: `line`, `block`, `underline` | Forma do cursor: linha, bloco ou sublinhado. |
| `caret_blink` | Piscar do cursor (ms) | duração (ms) | Intervalo de piscar (ms, o ciclo inteiro); 0: não pisca. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `date` | Data | data (ISO, `2026-10-24`) | A data, em ISO (`2026-10-24`); a tela mostra no formato do idioma. Vazia = nenhuma. |
| `text` | Texto | texto | O texto do campo (com a `mask`, já formatado). |
| `error` | Erro | texto | Mensagem de erro embaixo do campo, com a borda vermelha; vazio: sem erro. |

### Teclado

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `allowed_chars` | Caracteres permitidos | texto | Os caracteres liberados (vencem um bloqueio do form ou de um painel), os bloqueados e se só os liberados valem (`allowed_chars = "0-9"` com `only_allowed`: só números). Faixas como `a-z`; `-` é o hífen. Vale para o digitado e o colado. |
| `blocked_chars` | Caracteres bloqueados | texto | Os caracteres recusados ao digitar e ao colar (faixas como `a-z`); vazio: nenhum. |
| `only_allowed` | Só os permitidos | lógico | Só os caracteres de `allowed_chars` valem; o resto é recusado. |
| `char_map` | Trocas de caracteres | texto | Trocas do que o teclado produz: pares "digitado, entregue" (`",."` troca a vírgula por ponto), ao digitar e ao colar; vale também o de um contêiner (veja o `Form`). |
| `char_case` | Maiúsculas e minúsculas | um de: `normal`, `upper`, `lower` | Maiúsculas ou minúsculas no valor: ao digitar, ao colar e quando o código grava o `text`. Ligado a um campo, manda o `char_case` do campo. |

### Texto

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `h_align` | Alinhamento horizontal | um de: `leading`, `center`, `trailing`, `justify` | Posição do texto na largura: começo, centro ou fim. |
| `v_align` | Alinhamento vertical | um de: `leading`, `center`, `trailing`, `justify` | Posição do texto na altura: em cima, no meio ou embaixo. |
| `wrap` | Quebra de linha | lógico | Quebra automática de linha (fora da edição). |
| `trimming` | Reticências | um de: `none`, `character`, `word` | Reticências quando o texto não cabe (fora da edição). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `sel_start` | inteiro | Onde a seleção começa (em caracteres). Gravar põe o cursor ali, sem seleção. |
| `sel_length` | inteiro | Quantos caracteres estão selecionados. Gravar seleciona a partir do `sel_start`. |
| `sel_text` | texto | O texto selecionado. Gravar troca a seleção (ou insere no cursor) e dispara `on_change`; vale mesmo com `read_only` (só o usuário é barrado). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | o valor mudou (pelo usuário ou pelo código) | — |  |
| `on_caret_move` | — | — |  |
| `on_paste` | — | — | sim (recusar com a exceção) |
| `on_keyboard_image` | — | — |  |

## Em código

No form, o `DateEdit1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "DateEdit", "name": "DateEdit1", "on_change": "date_edit1_change" }
```

E o handler, um método do form (`self.DateEdit1` já é um `DateEdit`):

```rust
impl FrmPrincipal {
    pub fn date_edit1_change(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let sel_start = self.DateEdit1.sel_start(ui);
        let sel_length = self.DateEdit1.sel_length(ui);
        let sel_text = self.DateEdit1.sel_text(ui);
        println!("sel_start: {sel_start}, sel_length: {sel_length}, sel_text: {sel_text}");
    }
}
```
