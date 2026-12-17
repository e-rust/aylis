# FormStack

![FormStack](img/FormStack.png)

Uma pilha de telas (forms) por aba. `tab_forms` são os forms das abas, na ordem; o de `tab_index` aparece, criado na primeira vez em que a aba é escolhida. `push` põe uma tela por cima na aba atual e `pop` volta; fechar a tela pelo `close` dela também volta. Cada aba guarda a pilha dela, e a tecla Voltar do Android fecha a tela de cima antes de sair do app.

**Paleta:** Layouts · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `tab_forms` | Telas das abas | lista de textos (separados por `;`) | Os forms das abas, separados por `;`. |
| `tab_index` | Aba escolhida | inteiro | A aba à vista (a partir de 0). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_navigate` | — | — |  |

## Em código

No form, o `FormStack1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "FormStack", "name": "FormStack1", "on_navigate": "form_stack1_navigate" }
```

E o handler, um método do form (`self.FormStack1` já é um `FormStack`):

```rust
impl FrmPrincipal {
    pub fn form_stack1_navigate(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.FormStack1.tab_index(ui);
        self.FormStack1.set_tab_index(ui, atual + 1);
    }
}
```

## Mais sobre o FormStack

### Como montar

No form principal, uma `BottomNavigation` embaixo e o `FormStack` ocupando o resto
(`align: client`). O `form_stack` da barra aponta para ele: escolher um destino troca a aba, e
tocar de novo no escolhido volta à primeira tela.

```json
{ "class": "FormStack", "name": "pilha", "align": "client", "tab_forms": "frmInicio;frmLista" },
{ "class": "BottomNavigation", "name": "navAbas", "items": "Início;Lista", "icons": "home;list", "form_stack": "pilha" }
```

Com outra navegação (uma `NavigationDrawer`, uma `TabStrip`), troque a aba pelo `tab_index`.

### Métodos

| Método | O que faz |
|---|---|
| `push(form)` | Cria o form pelo nome e o põe por cima na aba atual; devolve ele. |
| `push_form(form)` | O mesmo, com um form já criado (para preencher antes de mostrar). |
| `pop()` | Fecha a tela de cima. `false` quando ela é a primeira da aba ou recusou no `on_close_query`. |
| `pop_to_root()` | Fecha todas até a primeira da aba. |
| `depth()` | Quantas telas a aba atual tem. |
| `top()` | O form à vista. |

### O ciclo de cada tela

- A tela continua sendo um form: recebe o `on_show` ao entrar e, ao sair, o `on_close_query` (que
  pode recusar) e o `on_close`. O `close` dela, chamado por ela mesma, volta para a de baixo.
- Com o `close_action` `hide` (o padrão), a tela fechada fica guardada e volta no próximo `push`
  com o que tinha; com `free`, é liberada.
- A `transition` do form é a entrada dele (`slide_left`, por exemplo); a saída é o contrário.
- A tecla Voltar do Android pergunta primeiro ao `on_back` da tela à vista e a fecha; na primeira
  tela da aba, segue para o `on_back` do form principal, como sempre.
- A mesma tela em duas abas são dois forms: o segundo ganha um nome livre (`frmDetalhe2`) e os
  handlers continuam os do `frmDetalhe`.
- Só a tela à vista é pintada. As outras continuam vivas, com os relógios delas.
