# Teclado, tela e área de transferência sem uma janela

Para o serviço, o acesso remoto e a automação: programas que mexem na máquina sem ter um form. Num app
com tela, use os componentes (`InputSimulator`, `ScreenCapture`, `KeyboardCapture`); eles perguntam ao
usuário e cuidam do resto.

As funções ficam em `aylis::platform` (a área de transferência, o teclado e o firewall) e em
`aylis::media` (a captura da tela).

| Para | Use | Onde |
|---|---|---|
| Digitar e mexer o mouse | `InputInjector` | Windows, Linux, macOS |
| Capturar a tela, com o que mudou | `DirectCapture` | Windows, Linux (PipeWire) |
| Ler e gravar toda a área de transferência | `raw_clipboard` | Windows |
| Liberar outro programa no firewall | `firewall_allow_program` | Windows |
| Não deixar a tela apagar, e acender | `keep_awake`, `wake_display` | Windows, Linux, macOS |
| Rodar como serviço | `aylis::platform_console` | Windows, Linux |

## Digitar e mexer o mouse

```rust
use aylis::core::input_simulation::SimulatedInput;

let mut entrada = aylis::platform::InputInjector::open()?;
entrada.send(&[SimulatedInput::Move { x: 200, y: 300 }])?;
entrada.send(&[SimulatedInput::NativeKey { code: 0x1E, down: true }])?;
```

O `NativeKey` leva o código da tecla como o sistema o conhece: no Windows, o *scancode* (com `0xE000`
somado nas teclas estendidas); no Linux, o código do `evdev`; no macOS, o `kVK`. Soltar o `InputInjector`
solta as teclas que ficaram apertadas.

No Windows, a entrada vai para a área de trabalho da thread que a abriu. Para a tela de bloqueio, o
serviço liga a thread a ela antes (`SetThreadDesktop`).

## Capturar a tela

```rust
use aylis::media::{DirectCapture, DirectCaptureError, DirectSource};
use std::time::Duration;

let mut captura = DirectCapture::open(DirectSource::Monitor(0))?;
loop {
    match captura.acquire(Duration::from_millis(100)) {
        Ok(None) => {}                          // nada mudou
        Ok(Some(quadro)) => {
            if quadro.image {
                let pixels = captura.pixels()?; // BGRA, só se precisar na memória
            }
        }
        // A tela de bloqueio, o UAC ou a resolução: abra de novo.
        Err(DirectCaptureError::AccessLost) => captura = DirectCapture::open(DirectSource::Monitor(0))?,
        Err(e) => return Err(e.into()),
    }
}
```

- **Os monitores:** `capture_outputs()` lista, na ordem dos números.
- **A imagem fica na placa de vídeo** no Windows: `texture()` é a textura do Direct3D 11 e `device()`, o
  aparelho dela, para comprimir sem copiar. O `pixels()` traz para a memória só o que mudou.
- **O que mudou:** `changed` são as regiões alteradas (`None`: tudo), e `moved`, as que só mudaram de lugar.
- **O cursor vem à parte**, em `cursor`, quando anda ou muda de imagem.
- **A troca de área de trabalho:** o `AccessLost` pode se repetir enquanto a troca acontece. O serviço liga a
  thread à área nova antes de abrir.
- **Um monitor girado** vem sem o giro; o `rotation` diz quantos graus.
- **No Linux**, a fonte é um nó do PipeWire, que o portal ou o compositor dá:
  `DirectSource::PipeWireNode { node, remote }`. O `remote` é a conexão que o portal devolve. Peça o cursor no
  modo "metadados" para ele vir à parte.

## A área de transferência inteira

```rust
use aylis::platform::raw_clipboard::{ClipboardSession, ClipboardSnapshot};

let sessao = ClipboardSession::open(|numero| println!("copiaram algo: {numero}"))?;
let tudo = ClipboardSnapshot::read(64 << 20)?; // no máximo 64 MB
sessao.set(tudo.items)?;
```

Lê e grava todos os formatos (texto, HTML, imagem, os de cada programa), e não só os que o Aylis entende. O
aviso não vem para o que a própria sessão gravou. O `set_with_files` oferece arquivos que ainda não existem no
disco: quem cola pede o conteúdo na hora.

## Firewall, tela e serviço

- `firewall_allow_program(exe, nome)` cria a regra de entrada para o executável dado (TCP e UDP, em todas as
  redes), e `firewall_remove_program` a tira. O processo já tem de ser administrador.
- `aylis::controls::keep_awake` segura a tela acesa enquanto o que ele devolve existir, sem renovar. O `wake_display`, ao lado dele, acende uma
  tela já apagada.
- `aylis::platform_console` tem o serviço do Windows, os sinais e o Ctrl+C.
