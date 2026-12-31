# MlKitProvider

O ML Kit do Google, o provedor padrão dos componentes de aprendizado de máquina no Android e no iPhone. Só é preciso pôr um no form para escolher de onde vêm os modelos (vale para o app todo, e quem lê é a compilação).

**Paleta:** Providers · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `models` | Modelos | um de: `bundled`, `play_services` | Dentro do app (funciona na hora e sem internet) ou pelo Google Play Services (o app menor). Só no Android. |

## Em código

No form, o `MlKitProvider1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MlKitProvider", "name": "MlKitProvider1" }
```

E o handler, um método do form (`self.MlKitProvider1` já é um `MlKitProvider`):

```rust
impl FrmPrincipal {
    pub fn form_show(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("MlKitProvider1: on_show");
    }
}
```

(Sem eventos próprios: o exemplo usa o `on_show` do form.)
