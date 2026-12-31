# LanguageModel

Um modelo de linguagem no aparelho: `generate(prompt)` responde pedaço a pedaço no `on_partial` e inteiro no `on_answer`. O ML Kit usa o Gemini Nano, só nos celulares Android que o têm (o `check_model` diz).

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `instructions` | Instruções | texto | Como o modelo deve se comportar (o prompt de sistema). |
| `session` | Conversa | texto | O nome da conversa: com ele, o modelo lembra o que já foi dito; vazio, cada pedido é um. |
| `temperature` | Temperatura | número | De 0 (previsível) a 1 (variado); -1, o padrão do modelo. |
| `top_k` | Top K | inteiro | De quantas palavras a próxima é escolhida (0: o padrão). |
| `max_tokens` | Máximo de tokens | inteiro | O tamanho máximo da resposta (0: o padrão). |
| `candidates` | Candidatas | inteiro | Quantas respostas. |
| `preference` | Preferência | um de: `full`, `fast` | O modelo maior ou o mais rápido. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_answer` | — | — |  |
| `on_partial` | — | — |  |
| `on_model` | — | — |  |
| `on_models` | — | — |  |
| `on_progress` | — | — |  |
| `on_error` | — | — |  |

## Em código

No form, o `LanguageModel1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "LanguageModel", "name": "LanguageModel1", "on_answer": "language_model1_answer" }
```

E o handler, um método do form (`self.LanguageModel1` já é um `LanguageModel`):

```rust
impl FrmPrincipal {
    pub fn language_model1_answer(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.LanguageModel1.instructions(ui);
        self.LanguageModel1.set_instructions(ui, format!("{atual}!"));
    }
}
```
