# Breadcrumb

![Breadcrumb](img/Breadcrumb.png)

Trilha de navegação ("Início › Vídeos › 2026"): cada parte é clicável e dispara `on_change` com o índice (ao soltar na parte apertada). A última é a atual (em destaque, não navega). Estreita, as partes do começo viram "…" e a atual fica à vista. Teclado: ←/→ escolhem a parte, Home/End vão às pontas, Enter ou Espaço navegam.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `items` | Itens | lista de textos (`["a", "b"]`) | As partes da trilha; a última é a atual. |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | uma parte anterior foi escolhida (soltar nela, ou Enter e Espaço), com o índice; a atual não navega | — |  |

## Em código

No form, o `Breadcrumb1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Breadcrumb", "name": "Breadcrumb1", "on_change": "breadcrumb1_change" }
```

E o handler, um método do form (`self.Breadcrumb1` já é um `Breadcrumb`):

```rust
impl FrmPrincipal {
    pub fn breadcrumb1_change(&mut self, _ui: &mut Ui, _sender: crate::generated::Breadcrumb, valor: i64) {
        println!("{valor}");
    }
}
```
