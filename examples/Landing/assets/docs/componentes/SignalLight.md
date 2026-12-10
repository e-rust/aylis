# SignalLight

![SignalLight](img/SignalLight.png)

Sinaleiro (torre de luz): vermelho, amarelo e verde empilhados; `state` acende um (ou `lights`: vários, `red;green`), `blink` pisca. O azul e o branco ganham o módulo deles, embaixo do verde, quando o `state` ou as `lights` os usam.

**Paleta:** Industrial · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `state` | Estado | um de: `off`, `green`, `yellow`, `red`, `blue`, `white` | A luz acesa (`off`: nenhuma); vale quando `lights` está vazio. |
| `lights` | Luzes | lista de textos (separados por `;`) | Várias luzes acesas ao mesmo tempo, separadas por `;` (`red;green`); vazio: vale o `state`. |
| `blink` | Piscar | lógico | As luzes acesas piscam (duas vezes por segundo). |

## Em código

No form, o `SignalLight1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "SignalLight", "name": "SignalLight1" }
```

E o handler, um método do form (`self.SignalLight1` já é um `SignalLight`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let atual = self.SignalLight1.blink(ui);
        self.SignalLight1.set_blink(ui, !atual);
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
