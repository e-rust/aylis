# Gamepad

Um controle de jogo (Xbox, PlayStation, genérico): o `index` (0 = o primeiro conectado), os analógicos (`left_x`, `left_y`, `right_x`, `right_y`, de -1 a 1, y positivo para baixo) e os gatilhos (`left_trigger`, `right_trigger`, de 0 a 1), lidos a cada quadro com a `dead_zone` aplicada. `on_button_down`/`on_button_up` trazem o nome do botão (`a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `l3`, `r3`, `up`, `down`, `left`, `right`, `guide`; no PlayStation, `a` = ✕); `on_change`, os analógicos mexeram; `on_connect`/`on_disconnect`, o controle do `index` (`device_name`, o nome dele); `on_device_change`, qualquer controle que entrou ou saiu (`GamepadDevice`: a posição, o nome e se conectou), para mostrar a lista ou deixar o jogador escolher. Métodos: `pressed(nome)`, `rumble(força, ms)` e `axis(n)`.

**Paleta:** Device · **componente não visual**

## Propriedades

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `index` | Índice | inteiro | Qual controle conectado ler (0 = o primeiro). |
| `active` | Ativo | lógico | Lê o controle a cada quadro e dispara os eventos; desligado, para. |
| `dead_zone` | Zona morta | número | A zona morta dos analógicos e gatilhos, de 0 a 1: abaixo dela é 0 (a folga do controle parado). |

### Em execução

O código lê estas; elas não aparecem no Object Inspector nem vão para o form.

| Propriedade | Tipo | O que diz |
|---|---|---|
| `connected` | lógico | Há um controle na posição `index`. |
| `device_name` | texto | O nome do controle no sistema ("Xbox Wireless Controller"...). No `on_disconnect`, o do controle que saiu. |
| `count` | inteiro | Quantos controles estão conectados. |
| `left_x` | número | O analógico esquerdo na horizontal, de -1 (esquerda) a 1. |
| `left_y` | número | O analógico esquerdo na vertical, de -1 (cima) a 1 (baixo). |
| `right_x` | número | O analógico direito na horizontal, de -1 (esquerda) a 1. |
| `right_y` | número | O analógico direito na vertical, de -1 (cima) a 1 (baixo). |
| `left_trigger` | número | O gatilho esquerdo, de 0 a 1. |
| `right_trigger` | número | O gatilho direito, de 0 a 1. |
| `pressed_buttons` | lista de textos (`["a", "b"]`) | Os botões apertados agora (`["a", "button_3"]`). |
| `axis_count` | inteiro | Quantos eixos fora do controle padrão o aparelho tem (o joystick, o volante). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_button_down` | um botão foi apertado, com o nome dele (`a`, `lb`, `start`, `button_3`) | — |  |
| `on_button_up` | um botão foi solto, com o nome dele | — |  |
| `on_change` | um analógico, um gatilho ou um eixo mexeu | — |  |
| `on_connect` | o controle do `index` conectou (o nome está em `device_name`) | — |  |
| `on_disconnect` | o controle do `index` saiu (o nome ainda está em `device_name`) | — |  |
| `on_device_change` | qualquer controle entrou ou saiu: a posição (`index`), o nome (`name`) e se conectou (`connected`) | Ao mudar o aparelho |  |

## Em código

No form, o `Gamepad1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "Gamepad", "name": "Gamepad1", "on_button_down": "gamepad1_button_down" }
```

E o handler, um método do form (`self.Gamepad1` já é um `Gamepad`):

```rust
impl FrmPrincipal {
    pub fn gamepad1_button_down(&mut self, _ui: &mut Ui, _sender: crate::generated::Gamepad, valor: String) {
        println!("{valor}");
    }
}
```

## Mais sobre o Gamepad

### Conectar e desconectar

No `on_disconnect`, o `device_name` ainda é o do controle que saiu (na consulta seguinte fica
vazio). Sem controle conectado, o componente confere a cada meio segundo; com um, a cada quadro;
onde a plataforma não tem controles (iOS), não consulta.
