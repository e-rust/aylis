# Tipos de projeto: app, console, serviço e biblioteca

Todo projeto do Aylis tem um tipo, o `kind` do `.aylisproj`, escolhido no **Novo projeto**.

| Tipo | `kind` | O que é |
|---|---|---|
| Aplicativo | `app` (o padrão; ausente no arquivo) | o app com janelas (forms) |
| Console | `console` | um executável sem janela, no terminal |
| Serviço | `service` | o console com o ciclo de serviço do sistema |
| Biblioteca | `library` | uma DLL (`.so`, `.dylib`) com as funções que você exporta |

Pela linha de comando:

```text
aylis-tool new <pasta> <nome> --kind console
aylis-tool new <pasta> <nome> --kind service
aylis-tool new <pasta> <nome> --kind library
```

Pelo MCP da IDE: `new_project` com `kind`.

## Console

Um programa sem janela. Os componentes não visuais funcionam como no app: `Timer`,
`ClientDataSet`, `DataSource`, `HttpClient`, os provedores. Eles ficam em DataModules, e o
designer só cria DataModules (Arquivo → Novo form recusa).

O projeto nasce com o `dmPrincipal` e o `on_create` dele, por onde o programa começa:

```rust
// rust/src/forms/principal.rs
impl DmPrincipal {
    pub fn dm_principal_create(&mut self, ui: &mut Ui, sender: crate::generated::DataModule) {
        let _ = sender;
        println!("Lendo o arquivo...");
        let mut linha = String::new();
        std::io::stdin().read_line(&mut linha).ok();
        ui.set_timeout(1000, |_| println!("um segundo depois"));
    }
}
```

O `main.rs` gerado chama `app()?.run_console()`. O laço sem janela segue o relógio de verdade,
roda o que outras threads postam (`post`) e dorme até o próximo timer: parado, não gasta. Ele
termina sozinho quando não há mais nada a fazer (nenhum `Timer` ligado, nada agendado, nenhuma
thread que ainda possa postar), como o Node.js, ou quando um handler chama `ui.request_close()`.

Ler e escrever no terminal é o `std::io` de sempre. Um erro de handler que o app não trata vai
para o stderr (não há caixa de mensagem). No **Executar** da IDE, a saída aparece em Mensagens.

O console e o serviço não levam a parte visual do Aylis: nem os controles, nem a camada de
janelas, nem o renderizador. No Linux, o programa só precisa da biblioteca C do sistema, e roda
num servidor sem nada gráfico instalado. Um componente visual ou que precisa da camada de janelas
num DataModule (`Notification`, `TrayIcon`) a traz de volta sozinho no "Gerar código". Para usar
no código algo da parte visual sem ter um componente desses, ponha `"ui"` na lista `features` do
`.aylisproj`.

### Uma API

O modelo **API** do Novo projeto (`--template api`) faz o console ou o serviço nascer com um
servidor HTTP e uma rota de exemplo. Só em Rust: veja [Criar uma API](api.md).

## Serviço

O console com o ciclo de serviço do sistema: o serviço do Windows, uma unidade do systemd no
Linux ou um daemon do launchd no macOS. O DataModule principal nasce com um `ServiceEvents`
(`svcEvents`) e os handlers do `on_start` e do `on_stop`:

| Evento | Quando |
|---|---|
| `on_start` | o serviço começa. Recusar (o erro do handler) encerra o serviço com erro |
| `on_stop` | o sistema manda parar (`sc stop`, `systemctl stop`, desligar), ou Ctrl+C no console. Depois dele, o programa termina |
| `on_pause`, `on_continue` | o Windows pausa e retoma (só com `allow_pause` ligado; o systemd e o launchd não pausam) |
| `on_session_change` | (Windows) alguém entrou, saiu, bloqueou ou desbloqueou a tela, ou se conectou pela Área de Trabalho Remota. O evento traz o que mudou, o número da sessão e o usuário |

O próprio serviço também pode pedir para parar com `aylis::service::stop(ui)` (um erro que não
deixa continuar, o fim do trabalho): o `on_stop` roda, como no pedido do sistema.

O mesmo executável faz tudo:

| Como roda | O que faz |
|---|---|
| sem argumentos | como console, para depurar (o Executar da IDE): `on_start` ao começar e `on_stop` com Ctrl+C. No Linux e no macOS é assim que o systemd e o launchd rodam o programa (o `SIGTERM` é o pedido de parar) |
| `--install` | registra o serviço no sistema (como administrador; no Linux e no macOS, `sudo`) |
| `--uninstall` | para e tira o serviço |
| `--service` | (Windows) o serviço de verdade, iniciado pelo sistema: é o que o `--install` registra |

O `--install` usa o `service` do `.aylisproj`:

```json
"kind": "service",
"service": {
  "name": "coletor",
  "display_name": "Coletor de leituras",
  "description": "Lê os medidores a cada minuto",
  "start": "auto"
}
```

`name` vazio usa o nome do pacote do Linux (o do projeto em minúsculas); `display_name` vazio
usa o nome do app; `start` é `auto` (com o sistema, o padrão) ou `manual`. No Windows, o
`--install` chama o `sc create`. No Linux, ele grava `/etc/systemd/system/<nome>.service` e roda o
`systemctl enable --now` (com `start: auto`). No macOS, ele grava
`/Library/LaunchDaemons/<nome>.plist` e roda o `launchctl bootstrap`.

**Um serviço do usuário, no Linux.** Com `"scope": "user"`, o serviço é de quem o registra, sem `sudo`, e
alcança a sessão dele (a tela, o som). Ele roda enquanto a pessoa está na máquina; para rodar também sem
ela, ligue uma vez o `loginctl enable-linger`. No Windows e no macOS, o serviço é sempre do computador.

O `--install` registra e, com `start: auto`, já inicia. O **Publicar**:

- **no Windows**, com o instalador marcado, gera o instalador do tipo do projeto (MSI, NSIS ou
  Inno), que pede administrador, instala em `Arquivos de Programas` e registra o serviço. O MSI
  usa o próprio registro de serviços do Windows Installer (`ServiceInstall`/`ServiceControl`:
  inicia ao instalar com `start: auto` e para e tira ao desinstalar). O NSIS e o Inno chamam o
  `--install` do executável ao instalar e o `--uninstall` ao desinstalar (e antes de atualizar
  uma versão já instalada). Nenhum deles cria atalho;
- **no Linux** (no Windows, pelo WSL) e **no macOS**, gera a pasta com o executável, sem
  instalador, com a unidade (`<nome>.service`) e o `.plist` ao lado, para quem registra à mão.

A saída do serviço de verdade não tem terminal:

- **no Windows**, os erros do Aylis (a API, o banco, um handler que falhou, o serviço que não começou)
  e os pânicos vão para o Log de Eventos: Visualizador de Eventos → Logs do Windows → Aplicativo, com
  o nome do serviço como origem. São até 60 mensagens por minuto; passando disso, o log diz quantas
  ficaram de fora. O código do app grava ali com o `aylis::core::stderr_line!`; o `println!` e o
  `eprintln!` não aparecem em lugar nenhum;
- **no Linux**, o journal do systemd recebe o stdout e o stderr (`journalctl -u <nome>`).

## Biblioteca (DLL)

Uma biblioteca que outro programa carrega e chama pelo nome das funções exportadas (C, C#,
Pascal, Python...). Pode ter forms do Aylis, que o programa hospedeiro mostra chamando uma das
funções. O `Cargo.toml` nasce com `crate-type = ["cdylib", "rlib"]`, sem executável, e o
`src/lib.rs` com um exemplo:

```rust
#[unsafe(no_mangle)]
pub extern "C" fn show_main_form() -> i32 {
    aylis::library::call(|| app()?.run())
}

#[unsafe(no_mangle)]
pub extern "C" fn last_error() -> *const std::ffi::c_char {
    aylis::library::last_error()
}
```

As outras funções exportadas são suas. O `aylis::library::call` segue as regras de uma função
`extern "C"`: devolve 0 (certo) ou 1 (erro), e nem o erro nem um pânico atravessam a fronteira (um
pânico que chega ao C é comportamento indefinido). A mensagem do erro fica no `last_error`.

O **Executar** compila a biblioteca e:

- com um **programa hospedeiro** no projeto (`output.host`, o programa que carrega a
  biblioteca), roda o programa, com o caminho da biblioteca na variável `AYLIS_LIBRARY`;
- sem hospedeiro, o `aylis-tool load-library <biblioteca> [função]` carrega a biblioteca num
  processo próprio e chama a função do `output.entry` (sem ele, a `show_main_form`), que precisa
  ser `extern "C" fn() -> i32`.

Com o alvo **Linux** no Windows, o Executar compila a biblioteca no WSL (a `lib<nome>.so`) e a
carrega pelo `aylis-tool load-library` do Linux, com a janela no WSLg.

O **Publicar** gera a pasta com a biblioteca (no Windows, com o runtime do Visual C++; para o
Linux, a `.so` compilada no WSL, com a glibc mínima conferida).

**Limite:** a janela do Aylis usa o laço de eventos da thread principal do processo, e só um por
processo. O hospedeiro chama a função que mostra um form da thread principal, uma vez por
execução. As funções sem janela valem quantas vezes quiser.

## Onde fica cada coisa

| O quê | Onde |
|---|---|
| O tipo e o serviço no projeto | `aylis_project::ProjectKind`, `ServiceSettings` |
| Criar | `aylis_project::create_kind`, `new_project::create_with` (`NewProjectOptions::kind`) |
| O laço sem janela | `aylis::console` (`Application::run_console`, `run_ui`), `Ui::is_idle` |
| O ciclo do serviço | `aylis::service`, o componente `ServiceEvents`, `aylis_platform_winit::service` |
| Os instaladores do serviço | `aylis_tools::publish` (MSI), `aylis_tools::win_installer` (NSIS, Inno) |
| As funções exportadas | `aylis::library` |
| Compilar, executar, publicar | `aylis_tools::run`, `aylis_tools::library`, `aylis_tools::publish` |
