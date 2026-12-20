# tray-icon (cópia do Aylis)

Cópia do `tray-icon` 0.28.0 (crates.io, licença MIT OR Apache-2.0, projeto Tauri:
https://github.com/tauri-apps/tray-icon, commit `acf89a034f43b15fc0c0491ac700a4802835a9d5`) com
uma correção e um acréscimo, os dois só no Windows (a cópia veio da 0.25.1 e subiu para a 0.28.0
em 09/12/2026, com as duas mudanças reaplicadas; a 0.28.0 ainda não tem nenhuma das duas):

- `set_tooltip` com o GUID (`src/platform_impl/windows/mod.rs`): o original não põe o
  `NIF_GUID` ao trocar a dica (o `set_icon` e o `set_visible` põem), e num ícone criado com
  `with_guid` a dica nunca mudava. Achado ao conferir o `guid` do `TrayIcon` em 25/11/2026.
- `with_uid(u32)` no `TrayIconBuilder` (e o campo `uid` no `TrayIconAttributes`): no Windows, o
  `uID` do ícone passa a ser o número dado, no lugar do contador interno (`COUNTER`). Sem GUID,
  o Windows 11 lembra se o ícone fica na barra ou no "^" pelo caminho do exe mais o `uID`; com o
  contador, o `uID` depende de quantos identificadores já foram tirados antes (o próprio
  `TrayIconBuilder::new` tira um para o `TrayIconId`, e por isso o primeiro ícone sai com o 2),
  e um app que substitui outro no mesmo caminho não consegue herdar o lugar do ícone dele.
  Nas outras plataformas, ignorado.

Acrescentados em 18/12/2026, também só no Windows:

- O clique com o app elevado (`src/platform_impl/windows/mod.rs`): a janela oculta do ícone
  libera pelo UIPI (`ChangeWindowMessageFilterEx`) a mensagem de callback do ícone
  (`WM_USER_TRAYICON`), além da `TaskbarCreated` que o original já libera. O Explorer roda sem
  elevação, e com o app como administrador os cliques no ícone nunca chegavam. A conferência é
  manual: rodar um app com `TrayIcon` como administrador e clicar no ícone.
- `TrayIcon::show_balloon(title, text)`: o balão clássico (`NIF_INFO`) colado ao ícone (o
  `balloon_style = classic` do `TrayIcon` do Aylis). O Windows 10 e o 11 podem mostrá-lo como
  notificação, conforme a configuração do sistema.

O patch e o texto para oferecer ao projeto original (as duas mudanças) estão em `UPSTREAM.md`.
Voltar para a versão do crates.io quando as duas estiverem numa versão publicada.

No crates.io, esta cópia vai como `aylis-tray-icon` (como a `aylis-accesskit-android`): o nome
do original é do Tauri. A versão segue a do original, e um acréscimo da cópia sobe o último número
(a 0.28.1 levou o clique elevado e o `show_balloon`). A biblioteca continua `tray_icon`, e o `aylis-platform-winit` a usa com
`package = "aylis-tray-icon"`. As `dev-dependencies` do original saíram (os exemplos não vêm na
cópia, e elas puxariam o `eframe` e o `tao` para o `Cargo.lock` do workspace).

As licenças do original (MIT ou Apache-2.0, à escolha) estão em `LICENSE-MIT` e `LICENSE-APACHE`.
