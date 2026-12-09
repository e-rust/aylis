# Aylis — Ajustes pendentes

Só o que falta fazer (decidido pelo autor em 07/12/2026: "itens pendentes é pra ter só itens
pendentes"). Pedido novo entra aqui; quando fica pronto, sai daqui na hora e ganha o seu item no
[roteiro de conferência](roteiro-de-conferencia.md), que guarda o que espera o autor conferir. O
que foi feito fica no commit, e o porquê, no [histórico de decisões](historico-decisoes.md). O que
só se confere num Mac, num celular ou noutro hardware fica em
[testes-em-dispositivos.md](testes-em-dispositivos.md), sem repetir aqui.

Até 07/12 este arquivo também guardava o feito à espera da conferência; o texto antigo, com o
detalhe de cada correção, está no git (`git show d033a451:docs/ajustes-pendentes.md`).

## Para o autor decidir

- **A página do `DocViewer` e dos leitores (`HayroPdf`, `CalamineSheets`, `OfficeText`) na
  documentação** (09/12). O gerador documenta as classes que a IDE registra, e a IDE não liga o
  `aylis-docview` nem as features `docs-*` do `aylis-providers` (o hayro e o calamine pesariam na
  IDE). Os três leitores ficam fora da referência (`FEATURE_ONLY` em `reference.rs`) para a página
  sair igual com qualquer combinação de features. Caminhos: ligar os leitores na IDE (mais peso),
  ou registrar as classes sempre e só o motor depender da feature (o componente existe e não liga
  sem ela, como nas plataformas).

## Plataformas

- **`keep_awake`, `window_opacity` e `full_screen_mode = exclusive` no macOS** (20/11): o Windows
  e o Linux já fazem (`aylis-platform-winit`, `window_commands.rs`).
- **O form `dockable` arrastado pela barra até uma faixa com `accept_forms` no macOS** (20/11): o
  Windows e o Linux no X11 já fazem (`window_drag_over`); no Wayland a janela não sabe a própria
  posição, e fica só pelo `host` e pela aba (limitação).
- **Compartilhar do `AppLink` no macOS** (05/11), pelo `NSSharingServicePicker`; o Linux já vai
  pelo portal. Hoje `links.rs` devolve erro no macOS.
- **`MediaSession` no macOS e no iOS** (`MPNowPlayingInfoCenter`, `MPRemoteCommandCenter`)
  (21/11): hoje o componente existe e fica parado; o Android já tem.
- **`WakeAppAction` no iOS por cima da tela bloqueada** (06/11): a chamada pelo CallKit com o push
  de VoIP do PushKit; hoje, no iOS, só a notificação comum com o app aberto
  (`aylis-controls-device/src/actions.rs`).
- **Ao subir o `winit`**, conferir a janela sem barra: a marca do arrasto é limpa antes de cada
  pedido como contorno de um defeito do `winit` (07/12).
- **Linux:** instalar o `.rpm` da IDE (`ide-package --target linux --rpm`) na VM do Fedora 45 (sai
  desde a 0.9.1 e nunca foi instalado) e o `.deb` num Debian (20/11); abrir um app publicado pela
  `Ubuntu-22.04` num Mint 21 ou num Ubuntu 22.04 com desktop, com a glibc igual à mínima (22/11).

## IDE

- **O Executar no iPhone conectado** (18/11): hoje a IDE só oferece o simulador (a conferência
  está em testes-em-dispositivos).

## Componentes

- **O `WakeAppAction` liga a mídia no desktop** (09/12, decidido): no `aylis_build::CLASSES` com a
  feature `media` (fora do Android, onde o sistema toca), para o `ringtone` não sair mudo num form
  sem outro componente de mídia.
- **O `WmiQuery.on_event` ainda chega como texto** (18/11): fica assim até haver jeito de tipar as
  propriedades da classe WMI (o `Chart.on_click` e o `PaintCanvas.on_pick`/`on_cursor` já são
  registros).

## Ferramentas e publicação

- **O Inno com o `/RELAUNCH` de ponta a ponta** (07/12): o script gerado já compila no ISCC
  (`win_installer::tests::the_inno_script_compiles_with_iscc`); falta rodar a atualização pelo
  `Updater` com o instalador e o UAC de verdade, que pede alguém para aprovar o UAC.
- **Windows ARM64 nas outras 7 linguagens** (07/12): o alvo `windows-arm64` do `aylis-tool`
  (publicar, executar, verificar ambiente, instaladores) é só dos projetos em Rust; e o Skia em
  `aarch64-pc-windows-msvc` depende de o rust-skia ter o binário (o padrão é o Direct2D).
- **O Skia com `publish.windows.static_crt`** (24/11): o rust-skia não publica binário estático
  para Windows; montar um pacote do Skia estático pelo Aylis (como o `skia-android-armv7`).
- **Publicar no Linux numa distribuição mais nova** sai preso à glibc dela (22/11): hoje só avisa
  (`aylis_tools::glibc`); compilar num contêiner Ubuntu 22.04, como o Windows faz pela
  `Ubuntu-22.04` do WSL.
- **AppImage e Flatpak de verdade** (21/11): montar pelo `appimagetool` e pelo `flatpak-builder`
  (hoje só o manifesto e o `AppRun` têm teste), e compilar no Linux o código só de Linux do app
  (`--install-shortcut`, a classe da janela).
- **Publicar para a App Store** (18/11): o perfil de distribuição e o envio pelo Transporter
  (`aylis_tools::ios_device`); hoje só o `.ipa` de desenvolvimento e o sem assinatura. Conferir
  pede um Mac.
- **Repetir na VM Windows 11 limpa, com o `aylis` do crates.io** o que foi conferido com
  `[patch.crates-io]` (20 e 22/11): o app publicado em TypeScript/C#/Java/Python sem o runtime
  mostra o `MessageDialog` dizendo o que instalar (`spawn_backend`).
- **As bases do estudo de CI** (item 38, `docs/proposta-llm-ci.md`, 07/11): gravar
  `medicoes/cobertura.json` e `medicoes/handler_times.json` (hoje vazias) na primeira CI. O
  "Executar com cobertura" ainda não tem ferramenta para Java (o JaCoCo não vem no JDK) nem para
  Free Pascal, e a cobertura só é gravada quando o app fecha pela janela.
- **As exceções do `deny.toml`**: tirar a RUSTSEC-2026-0543 (`chrono` via `trash`) e a
  RUSTSEC-2026-0594 (`cookie` via `wry`) quando o `trash` e o `wry` trocarem de dependência
  (23/11).
