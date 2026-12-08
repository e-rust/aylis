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

- **O amostrador do profiler no Windows ARM** (29/11): portar o `aylis_platform_winit::sampler`
  para ARM64 ou deixar como limitação documentada.
- **Um teto no `Canvas::hdr_headroom()`** (29/11): depois de trocar o modo HDR no menu do
  monitor, o Windows passou a informar 9.600 nits de pico e a folga foi a 35; hoje o Aylis usa o
  que o sistema diz (`aylis-d2d`, `hdr.rs`). Um teto de, por exemplo, 10 vezes o branco do SDR?
- **O `targetSdk` 35 do Android** (14/11): o padrão continua 34 (`aylis-tools`, `publish.rs`); a
  Play Store pede 35 para apps novos, e com ele o Android ignora a cor da barra e o `SystemBars`
  deixa de pintar (o app desenharia atrás da barra).
- **A subpasta do form nas outras 6 linguagens** (L-19, 11/11): só Rust e Python repetem
  `forms/painel/x.json` → `.../forms/painel/x.*`; TypeScript, C#, Java, Go, C++ e Pascal põem o
  fonte na pasta de sempre com o nome único (`painel_x`). Fazer o gerador de cada uma
  (`aylis-project`, `codegen.rs`/`hostlang.rs`) ou ficar assim.
- **A vista nativa recortada pelos popups no macOS, Linux, Android e iOS** (06/12): fazer (abaixo,
  em Plataformas) ou documentar como limitação.
- **O pacote `webview2-fixed`** (24/11): fixar o SHA-256 pede baixar o `.cab` de ~420 MB, o que é
  aceitar a licença do runtime da Microsoft. A entrada pronta para o
  `resources/packages.lock.json` (depois, `aylis-tool packages update webview2-fixed`; o `strip`
  supõe a pasta de cima dentro do `.cab`, a conferir):
  `"webview2-fixed": {"title": "WebView2 de versão fixa 158", "version": "158.0.4370.33",
  "install": "extract", "platforms": {"windows-x86_64": {"files": [{"name":
  "Microsoft.WebView2.FixedVersionRuntime.158.0.4370.33.x64.cab", "size": 437849994,
  "sha256": "", "url": "https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/ecc2761e-1380-46ee-9552-995b039e4e47/Microsoft.WebView2.FixedVersionRuntime.158.0.4370.33.x64.cab",
  "strip": 1}]}}}`. Até lá, a publicação com `webview2: fixed` para e explica como pôr a pasta à
  mão.
- **Mandar ao `tray-icon` original** o `with_uid(u32)` e a correção do `set_tooltip` com
  `NIF_GUID` (25/11): o texto está em `third_party/tray_icon/UPSTREAM.md`; aceito lá, a cópia
  `aylis-tray-icon` pode sair. Abrir o PR é do autor.
- **Exemplos de uso escritos para cada componente** na documentação (`aylis-tool docs`,
  `aylis_ide::reference`): hoje a página tem o trecho gerado e a demonstração ao vivo; adiado pelo
  autor em 05/11 e em 14/11.
- **O `WakeAppAction` no `aylis_build::CLASSES` sem a feature `media`** (07/12): o toque no
  desktop agora vem do `RingtoneService` (`aylis-media/src/ringtone.rs`); um app que usa só o
  `WakeAppAction` liga o `aylis-media` para tocar, ou fica sem som (a notificação continua)?

## Plataformas

- **A vista nativa (`WebView`) sob os popups** no macOS (WKWebView) e no iOS (06/12): recortar
  pelos buracos dos popups e pelo recorte dos pais. O Windows (`SetWindowRgn`), a web
  (`clip-path`), o Linux e o Android já usam o `NativeViewSlot::visible_parts`
  (`aylis-platform-winit/src/native.rs`).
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
