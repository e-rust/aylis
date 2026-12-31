# MlKitOcr

O reconhecimento de texto do ML Kit do Google (Android e iPhone): o texto impresso em latino, chinês, devanágari, japonês e coreano, sem internet.

**Paleta:** Providers · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `script` | Escrita | um de: `auto`, `latin`, `chinese`, `devanagari`, `japanese`, `korean` | O alfabeto procurado. |

## Em código

No form, o `MlKitOcr1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MlKitOcr", "name": "MlKitOcr1" }
```

E o handler, um método do form (`self.MlKitOcr1` já é um `MlKitOcr`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("MlKitOcr1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
