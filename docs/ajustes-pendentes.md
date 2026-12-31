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

- **O `InnerLoading` nasce com `showing = true`** (auditoria quasar-industrial D7, 10/12). Posto
  no designer, já cobre o contêiner e bloqueia os cliques até o código desligar; no Quasar o
  padrão é desligado. Mudar o padrão muda forms gravados (o formato canônico omite o valor
  igual ao padrão: quem gravou ligado sem escrever passaria a desligado). Caminhos: mudar o
  padrão (e os forms de exemplo que contam com ele) ou deixar como está.

## Aprovado, a fazer

- **Grupo de projetos na IDE** (29/12). Mais de um projeto aberto ao mesmo tempo, com uma extensão de arquivo
  nova (`.aylisgroup`, só com a lista e a ordem) e o nível do grupo acima dos projetos no painel da
  direita. Desenho aprovado em 29/12, para a versão depois da 0.34.0: o projeto ativo em destaque recebe
  o Executar, o Publicar e o alvo; ele muda por "Tornar ativo" ou ao ir para a aba de um form de outro
  projeto, e a aba diz de que projeto é. Menu do grupo: adicionar projeto, compilar e verificar todos,
  salvar, renomear e fechar. Menu do projeto: tornar ativo, executar, compilar, publicar, opções, subir,
  descer e tirar do grupo. Sem grupo, a tela fica como hoje.
- **A cor da textura do vídeo por pacotes** (30/12). No Windows, o conversor da placa mistura a cor dos pixels
  vizinhos, e o texto fino colorido de uma tela remota sai escuro. A saída em pixels já foi corrigida; falta a
  textura entregue ao canvas da mesma placa. O caminho é um shader próprio no lugar do conversor.
- **O Core num repositório separado** (29/12; histórico, 63), só se ele passar a mudar pouco. Hoje muita
  mudança mexe nele e na IDE. As três versões, no mesmo repositório, já estão feitas.
- **A IDE que para de responder ao MCP** (29/12). Aberta por horas e minimizada, com uma compilação
  concluída: o `status` ficou "em andamento" sem fim, também depois de a janela voltar. Pela pilha, a
  thread da tela esperava mensagens e o pedido agendado não a acordou; fechar pela janela funcionou no
  segundo pedido. Era a compilação de 25/12: reproduzir na versão atual, começando pelo acorde pendente
  do `Poster` (`aylis-core/src/post.rs`) com a janela minimizada.
- **O pedido para confiar no projeto quando a sessão usa o MCP sem a IDE** (30/12; pedido do autor, falta
  combinar a solução). Em várias sessões, o MCP recusa compilar e executar ("modo restrito") e a sessão
  pede ao autor para confiar no projeto numa IDE que ninguém abriu. Causa provável, a reproduzir antes: a
  lista (`trusted.json`, `aylis_tools::trust`) fica no `%LOCALAPPDATA%\aylis`, que para o que o Claude
  abre é uma cópia privada. O confiado na IDE aberta pelo autor não chega ao MCP da sessão, nem o
  contrário. Caminhos: levar a lista para `%USERPROFILE%\.aylis`, como as Opções e os pacotes, copiando a
  antiga uma vez; e um jeito de o próprio autor confiar sem abrir a IDE (um subcomando do `aylis-tool`
  num terminal, ou a janela só da pergunta). O MCP continua sem confirmar sozinho.
- **Tirar a conversão do `;` para o array em 30/12/2026** e aceitar só o array (decidido junto, em
  23/12/2026). A conversão é uma exceção de uma semana à regra de não converter formato na 0.x. Saem
  juntos: o `list_from_text` (`aylis-core/src/prop.rs`, com o teste `an_old_list_text_becomes_items`),
  o `aylis-project/src/lists.rs` (e o teste `old_lists`), o aviso `old_lists_in` do `check.rs`, o
  `convert_old_lists` e o `lists_converted` da IDE, e o `aylis-tool convert-lists`.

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
- **`SystemCall` no iOS pelo CallKit** (14/12): o `SystemCallService` do `aylis-core`
  (`platform.rs`) já foi desenhado para os dois; falta o do iOS, com o `CXProvider` (a conta e o
  `ring_timeout`), o `CXCallController` (a chamada feita, a espera, o encerrar), o
  `reportNewIncomingCall` (também pelo push de VoIP do PushKit, com o app fechado), os
  `CXAnswerCallAction`/`CXEndCallAction`/`CXSetHeldCallAction`/`CXPlayDTMFCallAction` como
  eventos e a rota pelo `AVAudioSession`; e o `CLASS_PLATFORMS` com o iOS. Hoje só o Android
  (o `ConnectionService` autogerenciado).
- **A grade de vídeos ao vivo no iPhone** (25/12). Relatada a 15 a 20 quadros por segundo, com pelo
  menos 6 vídeos. Medido neste computador, pelo Skia CPU numa tela de 1179 x 2556, só o desenho de 6
  vídeos: 18 a 20 quadros por segundo em 720p e 1080p, 59 em 360p. Quase todo o tempo é reduzir as
  imagens no processador (repintar só os vídeos custa o mesmo que a tela inteira). O primeiro passo é
  o app usar o renderizador automático (roteiro, 526), que também liga o vídeo direto pela placa
  (roteiro, 527), e medir de novo no aparelho. Se ainda faltar, é o ritmo: o quadro é pedido por um
  timer, e não pelo `CADisplayLink`; a Apple não diz se a chave do `Info.plist` basta para passar de
  60 Hz a quem desenha direto no `CAMetalLayer`, como o Aylis.
- **O conteúdo termina acima do teclado no iPhone** (25/12): num print, uma tela de login com o
  teclado aberto acaba uns 70 pontos acima dele e corta o campo com foco ao meio. Oito desses pontos
  eram a janela menor que a tela, já corrigida; o resto pode ser o layout do app, a mola da rolagem ou
  a altura que o sistema informa ao trocar para o campo de senha (a faixa de sugestões some). Medir
  num iPhone o `COVERED` (`ios_keyboard.rs`) e a área segura, antes de mudar.
- **O texto em composição no Android depois de mexer no cursor pelo teclado físico** (18/12): a
  `Connection` da `AylisActivity` guarda uma cópia do texto para o teclado do sistema, e ela não
  acompanha a seleção que o Aylis muda (Shift+setas, Ctrl+A, toque). A edição seguinte do teclado
  de tela (a sugestão que troca a palavra) pode ser calculada sobre a posição antiga. Falta mandar
  a seleção ao Java (`updateSelection` do `InputMethodManager`) a cada mudança no campo com foco.
- **O texto da permissão de rede local no iOS** (24/12): `NSLocalNetworkUsageDescription` no projeto,
  ou chaves próprias do `Info.plist`.
- **Ao subir o `winit`**, conferir a janela sem barra: a marca do arrasto é limpa antes de cada
  pedido como contorno de um defeito do `winit` (07/12).
- **Linux:** instalar o `.rpm` da IDE (`ide-package --target linux --rpm`) na VM do Fedora 45 (sai
  desde a 0.9.1 e nunca foi instalado) e o `.deb` num Debian (20/11); abrir um app publicado pela
  `Ubuntu-22.04` num Mint 21 ou num Ubuntu 22.04 com desktop, com a glibc igual à mínima (22/11).

## IDE

- **O Executar no iPhone conectado** (18/11): hoje a IDE só oferece o simulador (a conferência
  está em testes-em-dispositivos).

## Componentes

- **A dica (`hint`) no controle desabilitado** (24/12): o `enabled_hit` devolve `None` para ele, e o
  botão apagado não consegue dizer por quê.
- **`GridLayout` com colunas de larguras diferentes** (24/12): uma fixa e outra com o resto.
- **O frame com `auto_size` que não toma a altura dos filhos** (24/12, a conferir): visto na 0.12.
- **O resto do N7 da auditoria (faixas)** (09/12; o feito está no item 340 do roteiro): o
  `ComboBox.item_index` enorme (soma com estouro no `next_enabled`) e o `max_length`/índice do
  `Edit` e do `ComboBox` (os arquivos estavam com outra frente); o `TabControl` ao liberar a
  última aba (botoes B12); o `Splitter` (layouts B4) e a `BottomSheet` (B21); o `CropBox`
  ajustado pelo código (midia B2) e o `seek` do `MediaPlayer` (B9); `min`/`max` do
  `ProgressCircle` (D6) e do `Manometer` com `min` > `max` (O8); o `heading` da `Compass`; o
  `ttl` e o `max_visible` do `ToastStack` (B8); o `text` do `OtpInput` maior que `length`
  (B14); datas inválidas nas listas (B31); o arredondamento pelo `step` (B11, B23); as casas do
  `Gauge` (B19). Também a decidir: levar as faixas para o catálogo (`components.json`; hoje o
  `set_prop` já as aplica, e o tipo em texto é lido pelo gerador) e o
  Inspetor da IDE usar `PropInfo::limits` no editor de número.

- **O `WmiQuery.on_event` ainda chega como texto** (18/11): fica assim até haver jeito de tipar as
  propriedades da classe WMI (o `Chart.on_click` e o `PaintCanvas.on_pick`/`on_cursor` já são
  registros).

## Leva própria: o quadro de vídeo da placa direto na tela no Linux (DMA-BUF)

Decidido em 18/12 para uma leva só dele. O WSL não serve para testar (a placa chega pelo
Direct3D, sem `/dev/dri`); o teste é num Linux iniciado de pendrive nesta máquina, com a AMD no
driver dela, e um exemplo que mede a CPU com e sem a volta do quadro pela memória.

Entram na mesma leva (20/12, histórico 52): o quadro do player em DMA-BUF ou VA-API, a captura da
tela em DMA-BUF e o cursor à parte no Wayland, os três por um cliente próprio do PipeWire (o
`pipewiresrc` do GStreamer entrega em memória e não passa os metadados do cursor).

## API (as rotas como componentes)

O desenho aprovado está na seção 45 do histórico. O que falta:

- **O Firebird e o Oracle no `Database`** (16/12): o provedor de cada um só entra testado num banco de
  verdade, como os outros quatro, e não há um deles nesta máquina (baixar as imagens pede o OK do
  autor). Candidatos: o `rsfbclient` (Rust puro) e o `oracle-rs`; o `oracle` pede o cliente da Oracle
  instalado.
- **A tradução das páginas da documentação** (15/12): o guia `docs/api.md` e as páginas dos três
  componentes estão só em português (nos outros idiomas, só os rótulos); `aylis-tool docs --missing`
  conta os trechos, com os que já faltavam de outros guias.
## Ferramentas e publicação

- **O `.aylis/sdk` trocado de Aylis com a mesma pasta de compilação** (18/12): o `run` aponta a
  junção para o Aylis da ferramenta, e a pasta de compilação é a mesma para todos. Trocar para
  fontes com data mais antiga que a compilação anterior (de uma instalação nova para o repositório,
  ou para uma versão mais velha) faz o cargo dar os crates por compilados, e a compilação falha com
  métodos que "não existem". Contorno: tocar os fontes. Conserto possível: a junção com o caminho
  da versão (`.aylis/sdk-<versão>`), ou anotar o alvo da junção e limpar os crates do Aylis quando
  ele muda.

- **O Inno com o `/RELAUNCH` de ponta a ponta** (07/12): o script gerado já compila no ISCC
  (`win_installer::tests::the_inno_script_compiles_with_iscc`); falta rodar a atualização pelo
  `Updater` com o instalador e o UAC de verdade, que pede alguém para aprovar o UAC.
- **O Skia no Windows ARM64** (07/12): o Skia em `aarch64-pc-windows-msvc` depende de o
  rust-skia ter o binário (o padrão é o Direct2D).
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
- **As bases do estudo de CI** (item 38, `docs/proposta-llm-ci.md`, 07/11): gravar
  `medicoes/cobertura.json` e `medicoes/handler_times.json` (hoje vazias) na primeira CI. No
  "Executar com cobertura", a cobertura só é gravada quando o app fecha pela janela.
- **As exceções do `deny.toml`**: tirar a RUSTSEC-2026-0543 (`chrono` via `trash`) e a
  RUSTSEC-2026-0594 (`cookie` via `wry`) quando o `trash` e o `wry` trocarem de dependência
  (23/11).
- **O `zbus` 6.9 no Linux** (27/12): a RUSTSEC-2026-0724 (uma mensagem malformada corta o app do
  D-Bus) está com exceção no `deny.toml`. Quando o `accesskit_unix` sair do `zbus` 5, subir junto o
  `aylis-media`, o `aylis-platform-winit` e o `ksni` (o 0.4 já usa o 6) e tirar a exceção.

## Faltas da auditoria (10/12)

- **sistema F1, SaveDialog:** `default_ext` (o usuário digita `relatorio` e grava sem
  extensão) e `overwrite_prompt` (confirmar antes de sobrescrever); o `multiple` não serve ao
  salvar.
- **sistema F2, MessageDialog e OpenDialog:** o `execute` pelo `invoke` (hoje só o comando
  `message_dlg` do `aylis-automation`), para valer no JSON, no MCP e nos roteiros.
- **sistema F4, WebSocketClient:** guardar o `send` feito enquanto conecta
  (`queue_while_connecting`), em vez de recusar.
- **sistema O3, Notification:** apagar no Windows as chaves do `HKCU` (`AppUserModelId` e o
  `CLSID` do ativador) quando o app desinstala; hoje ficam para sempre.
- **sistema O6, Analytics:** gravar o arquivo em segundo plano e de uma vez (arquivo temporário
  e troca), em vez de a cada erro e direto.
- **sistema O7, Taskbar:** recusar (ou avisar) mais de 7 botões da miniatura, em vez de cortar
  em silêncio.
- **sistema O8, McpPrompt:** trocar os `{argumentos}` de uma vez só, para o valor de um não ser
  trocado pelo seguinte.
- **dados F1, DataGrid:** Ctrl+C com várias linhas selecionadas (`multi_select`) copia as
  linhas, com as colunas separadas por tabulação (cola numa planilha); hoje só a célula atual.
- **dados F2, DataGrid:** Ctrl+V numa célula fora do editor, e Shift+setas sem `multi_select`.
- **dados F3, DataNavigator:** a dica por botão (`hints`), esconder botões (`visible_buttons`) e
  o botão de atualizar (o foco, o teclado e a acessibilidade já existem).
- **dados F4, DBImage:** trocar a imagem pelo usuário (colar, arrastar um arquivo, escolher), com
  evento; hoje só mostra.
- **dados F6, Report:** formato numa expressão (`[valor * qtd : #,##0.00]`), como o
  `{campo:formato}` da ligação de propriedade.
- **dados F7, Barcode:** `data_source`/`data_field` como o `DBImage` (hoje serve a ligação de
  propriedade no `text`).
- **dados O1, ClientDataSet:** editar um valor e voltar ao original deixa o registro `Modified`
  (`update_status`), embora o delta saia vazio; conferir se a grade e a IDE o mostram alterado.
- **dados O2, Field:** o `size` conta pontos de código (`👍🏽` cabe em 2); conferir se conta igual
  ao `max_length` do `Edit`.
- **dados O4, controles ligados:** o erro do `post` (`Nome é obrigatório`) não chega ao `error`
  de um `Edit` comum ligado ao campo; o `CellEditor` da grade mostra.
- **dados O7, Barcode:** o EAN-13 com espaço no começo é recusado (`só tem dígitos`); aparar
  antes.
- **dados O8, DataModule:** não há página em `docs/componentes`; ao escrevê-la, dizer que o
  `on_create` dispara pelo `Application`, não pelo `aylis_json::load`.
- **quasar-industrial F1, Knob:** Home/End/PgUp/PgDn, como no TrackBar (hoje só as setas).
- **quasar-industrial F2, OptionGroup:** Home/End vão à primeira e à última opção.
- **quasar-industrial F3, SlideItem:** o teclado e o leitor de tela (o foco, as setas para
  revelar a ação e o Enter para confirmar, ou um menu de contexto com as duas ações).
- **quasar-industrial F5, Uploader:** um evento ao remover um arquivo (`on_remove`, com o
  caminho), para o app parar o envio dele; hoje só o `on_change` com o que sobrou.
- **quasar-industrial F6, instrumentos:** `decimals` no Thermometer, TankLevel, Silo e
  FlowMeter (hoje casas fixas); `min`/`max`/`unit` no Silo, `min` no FlowMeter, `alarm_above`
  no Thermometer.
- **quasar-industrial F7, SevenSegment:** os dois-pontos do relógio entre os dígitos (hoje
  ocupam uma célula apagada); `b` minúsculo sai como `8`.
- **quasar-industrial F8, acessibilidade:** os itens do OptionGroup (`AccessibleItems`) e o
  valor dos instrumentos e do Knob para o leitor de tela (os papéis já saem pelo nome da classe).
- **quasar-industrial O5, ChatBubble:** as iniciais com emoji ("😀 Ana" vira "😀A") e o
  círculo vazio com `author` vazio.
- **quasar-industrial O7, MarkupTable:** `rows` com JSON inválido some sem aviso; a detecção de
  número aceita "1.2.3".
- **quasar-industrial O8, Manometer:** escala invertida ou vazia (`min >= max`) sem aviso.
- **quasar-industrial O9, Valve:** o `#[default]` do `ValveState` é `Closed`, mas a válvula nasce
  `Open`; alinhar (mudar o padrão da válvula mexe em forms gravados).
- **quasar-industrial O2, cores fixas:** a manopla da SelectorSwitch, a correia do Conveyor, o
  fundo do SevenSegment, a placa da emergência e o vermelho do Thermometer ainda são cores fixas
  ("peça física"); ver se viram tokens do tema.
- **dispositivos-provedores F1, sensores:** um estado de permissão (`permission`: `granted`,
  `denied`, `prompt`) nos que pedem permissão (Location; no Android, o MotionSensor em alta
  frequência). Hoje a negada só aparece como `available` falso com o `on_change`.
- **dispositivos-provedores F2, HunspellSpellChecker:** o dicionário que não existe (ou com o
  `.aff` quebrado) não avisa: um aviso no console uma vez por idioma e um `on_error` com o
  caminho procurado; o `available()` responde `true` nesse caso.
- **dispositivos-provedores F3, Gamepad:** o `on_connect`/`on_disconnect` com o nome e o índice
  do controle no argumento (com dois controles, o app não sabe qual entrou).
- **dispositivos-provedores F4, NotifyAction e PushTrigger:** dados que não são um objeto JSON
  (`execute("texto")`) passam sem aviso e a notificação sai com os modelos vazios; recusar ou
  avisar no `on_error`.
- **dispositivos-provedores D6, provedores:** ligar um provedor do tipo errado (`Barcode.provider`
  = um `CsvProvider`) é aceito em silêncio, e vale o padrão. Falta no núcleo o tipo esperado da
  referência, para o `set_prop` recusar e o Object Inspector listar só os provedores do tipo.
- **dispositivos-provedores D4, Screen e PushNotifications:** os timers que ainda rodam sempre. O
  Screen confere as versões dos monitores a cada 1 s: precisa de um aviso do núcleo (como o
  `NetworkChanged`) para parar. O PushNotifications (0,25 s) recebe a fila global de push das
  plataformas sem serviço (Apple, Linux): precisa de um aviso quando chega evento.
- **dispositivos-provedores O5, TileServerProvider:** avisar no designer o `url` vazio, sem
  `{z}`/`{x}`/`{y}` ou com esquema que não é `http(s)`.
- **dispositivos-provedores O6, documentação gerada:** as propriedades calculadas (`latitude`,
  `level`, `left_x`, `token`, `available`) fora das tabelas, o "Em código" genérico (o
  `Location.md` desliga a localização a cada `on_change`) e os eventos sem o "Quando".
- **dispositivos-provedores O8, LoftyTagsProvider:** "failed to parse file" (em inglês) para
  tudo, até o arquivo que não existe; dizer o motivo em português.
- **dispositivos-provedores O9, OfficeText:** o ODT quebrado abre vazio sem aviso (o DOCX dá
  erro), e o DOCX em Latin-1 é recusado em vez de lido.
- **listas-datas F1, campos de data e hora:** `min`/`max` no DateEdit, TimeEdit, DateTimeEdit
  e Calendar (o fora da faixa marcado como erro no campo e os dias apagados no calendário).
- **listas-datas F2, EventCalendar:** o foco e o teclado (as setas andam pelos dias, Enter dá o
  `on_day`, PageUp/PageDown trocam o mês ou a semana).
- **listas-datas F3, EmojiPicker:** escolher pelo teclado (as setas andam pela grade, Enter
  escolhe); hoje o teclado só chega à busca.
- **listas-datas F5, hover:** o destaque do mouse nas linhas da CommandPalette, nos botões da
  Pagination e nos dias do EventCalendar.
- **listas-datas F6, WheelPicker:** Home/End e PageUp/PageDown (hoje só ↑/↓).
- **listas-datas F7, ListView:** a imagem do item só entra pela API Rust (`ListItem::image`):
  um campo `image` no registro do `items` (o caminho do recurso ou o nome do ícone), para valer
  no JSON, no MCP e nos roteiros.
- **listas-datas F8, DateTimeEdit:** a hora no calendário suspenso (hoje o popup troca só o dia).
- **listas-datas F9, ListHeader:** o foco e o teclado (←/→ entre as colunas, Enter ordena).
- **listas-datas O1, textos de exemplo:** os itens padrão da WheelPicker (os meses) e da
  CommandPalette nascem em português; ver se viram vazios ou traduzidos ao criar no designer.
- **listas-datas O2, ListView:** a acessibilidade monta um item por linha (100 mil itens com 100
  mil linhas); dar só as linhas à vista e a contagem.
- **layouts-menus F2, Splitter:** um evento ao soltar a divisória (`on_moved`, com o tamanho
  novo), o `max_size` e o duplo clique para recolher o painel.
- **layouts-menus F3, TabControl:** fechar (`closable`), mover e a lista ▾ das abas, como no
  TabStrip.
- **layouts-menus F4, TabItem:** criação preguiçosa da página (o conteúdo montado na primeira vez
  que a aba aparece); hoje o gancho é o `on_show`.
- **layouts-menus F5, ToolBar:** os botões que não cabem vão para um "»" com a lista deles.
- **layouts-menus F6, NavigationDrawer:** o modo modal do celular (por cima do conteúdo, com
  véu); o `light_dismiss` já fecha com o clique fora e o Esc.
- **layouts-menus F7, BottomSheet e SideSheet:** o véu da variante modal e a animação ao abrir e
  fechar (o Esc e o clique fora já existem com o `light_dismiss`).
- **layouts-menus F8, MenuItem:** grupo de opções exclusivas (`radio_item`/`group_index`).
- **layouts-menus F9, FlowLayout e form:** a direita-para-esquerda (`bidi_mode`), com o
  `leading` do FlowLayout seguindo ela (O1).
- **layouts-menus F10, NavigationRail e BottomNavigation:** rolagem ou "mais" com muitos
  destinos.
- **layouts-menus F11, menus:** o "menu aim" (ir na diagonal até o submenu sem fechá-lo).
- **layouts-menus B31, MainMenu:** o Alt sozinho (apertar e soltar) levar à barra; o F10 já abre
  o primeiro menu. Precisa do núcleo avisar a tecla solta que ninguém usou.
- **layouts-menus B26, AppBar:** o texto de cada ação para a dica e o leitor de tela
  (`action_hints`); hoje o leitor lê o nome do ícone.
- **layouts-menus D6, ScrollBox:** rolagem nos dois eixos ao mesmo tempo (`both`); hoje se
  aninham duas caixas (documentado).
- **layouts-menus O6, AppBar:** cortar o título comprido com reticências (`Trimming`).
- **layouts-menus O7, navegação:** o NavigationDrawer, o NavigationRail e o MainMenu pintam
  `surface`/`background` fixos e ignoram o `fill` do estilo.
- **texto-entrada F1, ComboBox:** na lista curta (abaixo do `search_threshold`), a letra pula
  para a primeira opção que começa com ela (como no `<select>`); hoje não faz nada.
- **texto-entrada F2, ComboBox:** Home/End e PageUp/PageDown com a lista fechada (a primeira, a
  última, uma página).
- **texto-entrada F3, UpDown:** a roda com o foco e Home/End (o `min` e o `max`).
- **texto-entrada F4, NumberBox:** segurar a seta do campo repete, como o UpDown.
- **texto-entrada F5, OtpInput:** as setas e o clique numa caixa põem o cursor nela (corrigir um
  dígito do meio sem apagar os de depois).
- **texto-entrada F6, ChatView:** o foco, o teclado (PageUp/PageDown, Ctrl+Home/End), a barra de
  rolagem e selecionar e copiar o texto de uma mensagem.
- **texto-entrada F7, Markdown:** rolar pelo teclado com o foco (PageDown, setas, Ctrl+End) e
  passar pelos links com o Tab (Enter abre).
- **texto-entrada F8, RichEditor:** copiar e colar com a formatação (o HTML na área de
  transferência, que o núcleo já guarda); hoje só o texto.
- **texto-entrada F9, BlockEditor:** gravar o documento pelo nome (`set_document` ou uma
  propriedade) e limpar, para reabrir o que o `document()` devolveu.
- **texto-entrada O1, Edit e Memo:** conferir na tela o cursor em texto da direita para a
  esquerda (árabe, hebraico): o núcleo não tem bidi, e o clique e o cursor devem cair na letra
  errada (Direct2D e Skia).
- **texto-entrada O2, Markdown:** o conteúdo do `<script>` aparece como texto (o HTML da linha
  some, o miolo fica); não roda nada, mas é estranho na tela.
- **texto-entrada O4, a roda nas listas:** a lista aberta do ComboBox anda uma linha por dente,
  sem o `wheel_step` do app (o Markdown e o ChatView já seguem o passo).
- **graficos-desenho F2, NodeGraph:** desfazer (Ctrl+Z) para apagar e ligar cabos, mover e
  apagar nós.
- **graficos-desenho F3, NodeGraph:** Esc cancela o arraste do nó e o cabo sendo puxado (sem o
  `on_node_moved`); setas movem o nó selecionado e +/- mudam o zoom.
- **graficos-desenho F4, PaintCanvas:** Esc no meio de uma forma (retângulo, elipse, linha)
  desiste dela.
- **graficos-desenho F5, PaintCanvas:** zoom pelo Ctrl+roda e pela pinça (hoje só pela
  propriedade).
- **graficos-desenho F6, MapView:** um aviso de "sem conexão" quando os blocos falham (o teclado
  e o novo pedido dos blocos já existem).
- **graficos-desenho F7, DocViewer:** Ctrl++, Ctrl+- e Ctrl+0 no zoom; na planilha, Esquerda e
  Direita rolam junto com a seleção.
- **graficos-desenho F9, FloatAnimation e ColorAnimation:** um evento ao terminar
  (`on_finish`), para encadear animações ou esconder o controle no fim.
- **graficos-desenho F10, TimeAndSales:** rolar para os negócios mais velhos, o foco e um evento
  de clique na linha (a Watchlist, o PivotTable e o Slicer já rolam e têm teclado).
- **graficos-desenho N9, Chart:** o leitor de tela lê o ponto destacado (série, rótulo e
  valor); hoje o teclado anda pelos pontos, mas só o papel sai pelo nome da classe.
- **graficos-desenho O1, Chart:** `bar`, `heatmap`, `scatter`, `sparkline` e `pie` com muitos
  pontos desenham todos (1 milhão de retângulos no `bar`); reduzir por pixel como o `line`.
- **graficos-desenho O2, Chart:** um jeito de andar no eixo com `zoom` e `select_range` ligados
  (Shift+arrasto, por exemplo).
- **graficos-desenho O3, ChartSync:** o índice de referências montado no meio do evento de um
  gráfico fica sem ele (o debug avisa e corrige); conferir em release.
- **graficos-desenho O4, PaintCanvas:** o desfazer guarda a imagem inteira (até 663 MB numa
  imagem 4K); guardar só a área mudada. A prévia da forma cria uma imagem a cada quadro.
- **graficos-desenho O5, DocViewer:** `selected_html` no PDF e no DOCX (hoje só na planilha); o
  CSV binário abre como texto.
- **graficos-desenho O7, Line e Arc:** o `fill` aparece no Object Inspector e não faz nada;
  tirar das formas abertas ou pintar o setor do arco.
- **graficos-desenho O8, KpiCard:** a forma curta (1,2 M) para números enormes, como no Chart.
- **graficos-desenho O9, PivotTable:** o separador `;` fixo, sem aspas: um texto com `;` quebra
  a coluna.
- **graficos-desenho O10, CandleChart:** os indicadores são recalculados sobre todos os candles a
  cada pintura; guardar o cálculo até os dados mudarem.
- **visuais F1, SpeedDial e TitleBar:** o teclado (o SpeedDial: Enter abre, setas escolhem, Esc
  fecha; a TitleBar: os três botões no Tab); os outros 12 do lote já entram no Tab.
- **visuais F2, TitleBar:** o menu da janela (restaurar, mover, tamanho...) no botão direito da
  barra e no Alt+Espaço, como a barra do Windows.
- **visuais F3, Svg:** o app saber que o arquivo não abriu (`loaded` só de leitura e `on_error`
  com o motivo); hoje o `set_svg` devolve o erro só pelo Rust.
- **visuais F4, SpeedDial:** `direction` (cima, baixo, esquerda, direita) e `on_open`/`on_close`.
- **visuais F5, Timeline:** rolagem (ou "ver mais") quando os eventos passam da altura.
- **visuais F6, ToastStack:** `max_visible` (hoje os que não cabem na altura esperam a vez).
- **visuais F8, acessibilidade:** as partes como itens do leitor de tela (`AccessibleItems`): as
  do Breadcrumb e do Stepper, os pontos do PageControl, a ação do Snackbar e o × do Banner. Os
  papéis e as regiões ao vivo das 26 classes já estão no `access.rs`.
- **visuais B24, Joystick e DirectionPad (núcleo):** dois dedos ao mesmo tempo (dois
  joysticks de um jogo); hoje o núcleo captura um ponteiro por vez e o segundo dedo vira gesto
  (o primeiro recebe o `pointer_cancel`). Precisa de captura por ponteiro; conferir num celular.
- **visuais D6, Joystick:** o `on_change` com o valor (`x`, `y`); precisa de um tipo de argumento
  de evento com dois números. Hoje o app lê `x` e `y`.
- **visuais O3, gerador da documentação:** o "Em código" escolhe a primeira propriedade e sai sem
  sentido (`Joystick.dead_zone + 10`, com a zona de 0 a 1; o `DirectionPad` trocando as
  diagonais a cada aperto).
- **botoes-escolhas F1, CheckBox:** o terceiro estado (indeterminado): `state` (enum
  `unchecked`/`checked`/`grayed`) e `allow_grayed` (o clique passa pelos três), com o `checked`
  valendo (`grayed` lê falso) e o traço no lugar do ✓ nos três renderizadores. É o "marcar
  todos" de uma lista com alguns marcados.
- **botoes-escolhas F2, RadioGroup:** desligar uma opção só (hoje é o grupo inteiro ou nenhuma).
- **botoes-escolhas F3, Rating:** um evento da prévia do mouse (`on_hover`, com a nota), para o
  app mostrar o texto da nota ("Bom", "Ótimo"). Prioridade baixa.
- **botoes-escolhas F4, RangeSlider:** a roda do mouse com o foco mexendo na ponta ativa, como no
  TrackBar.
- **botoes-escolhas F5, ProgressBar:** a barra indeterminada (`indeterminate`, como a do
  ProgressCircle), para o "carregando sem saber quanto falta".
- **botoes-escolhas F6, ListBox:** a busca ao digitar (com o foco, "c" leva ao primeiro item com
  C), o caminho de quem usa o teclado numa lista longa.
- **botoes-escolhas F7, ListBox:** arrastar estende a seleção com `multi_select` (hoje o
  Shift+clique resolve). Prioridade baixa.
- **botoes-escolhas F8, Image:** avisar o app quando o arquivo do `image` não está no projeto ou
  não abre (`on_error`, ou `on_load` com sucesso e falha) e, opcional, uma `placeholder`; hoje sai
  vazio, e só o executável de depuração avisa no stderr.
- **botoes-escolhas O4, ListBox:** o `access_items` com 200 mil itens leva 46 ms (uma entrada por
  item); virtualizar a acessibilidade, como a pintura (o ListView deve ter o mesmo custo).
- **botoes-escolhas O5, GroupBox:** o título mais largo que o grupo passa da moldura; cortar com
  reticências na largura de dentro.
- **botoes-escolhas O7, Switch:** confirmar pelo contador de quadros da janela (`aylis-tool
  bench`) que a animação para depois da troca; a sonda sem janela não mede isso.
- **botoes-escolhas, RangeSlider:** o foco que chega pelo Shift+Tab entra pela ponta de baixo; o
  núcleo não diz ao controle de que lado o foco veio.
- **midia F4, Lottie:** o `on_error` com a fonte inválida, sem `layers` ou inexistente; hoje
  o controle fica em branco, em silêncio (o `on_end` já existe).
- **midia O2, documentação da Landing:** a coluna "Quando" dos eventos de mídia (`on_ready`,
  `on_end`, `on_error`, `on_frame`, `on_seek`, `on_track_change`...) e o exemplo gerado do
  `VideoPlayer`/`MediaPlayer`, que no `on_ready` abre um arquivo inexistente e entra num laço de
  `on_error`; um exemplo com `play` ou `duration` ensina melhor.
- **midia O4, cores fixas:** RecordButton (vermelho, vermelho escuro e âmbar), Microphone
  (âmbar), ScreenLayout (o azul da câmera), MediaCard (o fundo do vídeo e o selo) e CropBox
  (as alças); o autor diz o que fica (vídeo sobre preto é de propósito) e o resto vira token.
- **midia O10, RecordButton:** conferir numa janela (`aylis-tool bench`) que parado ele não
  pede quadros; a sonda sem janela não mede isso.
- **midia B22, seek dos players:** o `seek` já não percorre a árvore (a lista dos que seguem
  cada player é feita uma vez e guardada), mas falta um teste de desempenho com uma tela grande.
