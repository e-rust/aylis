# TextEmbedder

Transforma um texto (ou uma imagem) num vetor de números: textos de sentido parecido ficam próximos, para buscar pelo sentido e agrupar. O ML Kit só tem em alguns celulares Android.

**Paleta:** Machine Learning · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `provider` | Provedor | componente | Quem faz (vazio: o ML Kit do Google, que só tem este item no Android). |
| `task` | Tarefa | um de: `semantic_similarity`, `retrieval_query`, `retrieval_document`, `classification`, `clustering`, `question_answering`, `fact_verification`, `code_retrieval` | Para que o vetor serve. |
| `dimensions` | Dimensões | inteiro | O tamanho do vetor (0: o do modelo). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_embedded` | o vetor do texto ficou pronto | — |  |
| `on_model` | um modelo ficou pronto, foi baixado ou apagado | — |  |
| `on_models` | a resposta da lista de modelos já baixados | — |  |
| `on_progress` | o andamento mudou | — |  |
| `on_error` | algo falhou, com o motivo (para mostrar ou registrar) | Ao falhar |  |

## Em código

No form, o `TextEmbedder1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "TextEmbedder", "name": "TextEmbedder1", "on_embedded": "text_embedder1_embedded" }
```

E o handler, um método do form (`self.TextEmbedder1` já é um `TextEmbedder`):

```rust
impl FrmPrincipal {
    pub fn text_embedder1_embedded(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("TextEmbedder1: on_embedded");
    }
}
```
