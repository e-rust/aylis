# Screen

Os monitores, pelo nome: `count()`, `primary()` (o índice do principal), `monitors()` (a lista em JSON: nome do aparelho, nome do sistema, principal, posição e tamanho, área útil sem a barra de tarefas, escala, taxa de atualização e modos de vídeo), `monitor(i)`, `refresh_rate(i)` e `form_monitor(form)` (em qual está a janela do form); `on_change` quando um monitor entra, sai ou muda de resolução. Em Rust, também direto: `ui.monitors()` e `ui.form_monitor(form)`. Para abrir num monitor, o `monitor` do form; para mudar, o `move_to_monitor` dele. No celular, `orientation()` (a orientação pedida agora) e `set_orientation(nome)` (a do app todo, a do projeto em execução; cada form pode ter a sua pela propriedade `orientation`).

**Paleta:** Device · **componente não visual**

## Propriedades

Só as comuns.

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_change` | um monitor entrou, saiu ou mudou de resolução | — |  |
| `on_transparency_change` | os "Efeitos de transparência" do sistema foram ligados ou desligados | — |  |
| `on_capture` | a resposta do `capture_monitor` ou do `capture_system_window`, em JSON | — |  |
| `on_session_change` | a sessão do usuário foi bloqueada ou desbloqueada, conectada ou desconectada | — |  |

## Em código

No form, o `Screen1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Screen", "name": "Screen1", "on_change": "screen1_change" }
```

E o handler, um método do form (`self.Screen1` já é um `Screen`):

```rust
impl FrmPrincipal {
    pub fn screen1_change(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("Screen1: on_change");
    }
}
```
