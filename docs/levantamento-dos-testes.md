# Levantamento dos testes do workspace

Levantamento de 19/12/2026 para o autor decidir, item a item, como enxugar e agrupar a bateria
(`aylis-tool test-all`). Nada foi mudado: este documento só descreve e propõe.

**Como foi feito.** Os testes foram lidos, nada foi compilado nem rodado. Os tempos são os da
rodada completa de 19/12 (`--no-run` + 542 alvos rodados, a mesma que gravou o
`medicoes/testes.json` atual), tirados do resumo que o `test-all` imprime no terminal. Esses
tempos são de execução, por alvo, com o início do processo; **não incluem compilar e linkar**,
que foi medido só no total. Onde o texto diz "provável", é leitura do código sem medição.

A primeira parte junta os números e os achados que valem para o workspace todo. Em seguida vêm as
propostas em ordem de ganho e as regras para agrupar sem perder o motivo de cada teste. O apêndice
traz a tabela por crate (cada alvo com o que cobre, o custo e o motivo) e os achados de cada
crate.

## 1. Os números da bateria

| | |
|---|---|
| Alvos | 543 (482 arquivos de teste, os `lib`/`bin` de cada pacote, `workspace/doc` e 2 do navegador) |
| Testes | 3.322 (mais ~60 `#[ignore]`) |
| Compilar (`cargo test --no-run`) | **990 s** (nessa rodada, depois de a limpeza automática tirar 38,5 GB do `target`) |
| Rodar (relógio) | **1.290 s** |
| Soma dos tempos dos alvos | 1.471 s |
| Executáveis de teste no disco (`F:\aylis\target\debug\deps`, de 18–19/12) | ~1.085 `.exe` (31 GB), mais os `.pdb` (65 GB), contando as versões antigas ainda não limpas |

### Onde está o tempo de execução

| Faixa | Alvos | Tempo somado |
|---|---|---|
| menos de 1 s | 411 | 216 s |
| 1 a 5 s | 100 | 194 s |
| 5 a 20 s | 24 | 218 s |
| 20 a 60 s | 4 | 165 s |
| mais de 60 s | 3 | **679 s** |

Os 3 alvos acima de 60 s são do `aylis-tools`: `apps` (311 s), `project_kinds` (279 s) e
`prelude_names` (51 s, abaixo de 60 mas na mesma família: compila um projeto). Depois deles vêm
`aylis-controls/span_monitors` (88 s), `aylis-controls/partial_paint` (55 s),
`aylis-web/browser:web_canvas` (31 s) e `workspace/doc` (27 s). **Sete alvos levam 57% do tempo de
execução.**

Por pacote (soma dos alvos): `aylis-tools` 679 s, `aylis-controls` 224 s, `aylis-ide` 92 s,
`aylis-host` 75 s, `aylis-project` 51 s, `aylis-api` 49 s, `aylis-media` 42 s, `aylis-web` 38 s;
todos os outros abaixo de 30 s.

### A fila serial é o caminho crítico

O `test-all` roda em paralelo, por pacote, só os alvos declarados `"pure"` ou com lista de
arquivos. Os `always`, os **sem declaração**, os do navegador e os doctests vão para uma fila
**serial** no fim, um por vez (`crates/aylis-tools/src/test_all.rs:659-662`), e nunca vêm do
cache (`key` devolve `None`).

| Fila | Alvos | Tempo somado |
|---|---|---|
| serial: `always` | 41 | 783 s |
| serial: sem declaração no `test-inputs.json` | **138** | 127 s |
| serial: navegador e doctests | 3 | 64 s |
| paralela (`pure` ou lista) | 363 | 562 s (dividido por até 6 trabalhos) |

São ~975 s em fila, um depois do outro, contra ~100 s de relógio da parte paralela. **Quase todo o
relógio da rodada é a fila serial**: encurtar a fila vale mais do que qualquer ganho na parte
paralela.

### O custo fixo de cada executável

Em todos os crates, os alvos baratos levam de 0,3 a 0,8 s **com 1 ou com 40 testes** (por exemplo,
`aylis-controls/global_hotkey`: 10 testes em 0,3 s; `aylis-controls/keyboard_only`: 1 teste em
0,4 s; os alvos com 0 testes também levam 0,3 s). O tempo é o de abrir o executável (um binário
grande de debug no Windows, que o antivírus examina por ser novo), não o dos testes. Antes disso,
cada arquivo de `tests/` é um **link do crate inteiro com as dependências**:

| Crate | Arquivos em `tests/` | Tamanho médio do `.exe` | `.exe` + `.pdb` |
|---|---|---|---|
| `aylis-ide` | 46 | 103 MB | **14,1 GB** |
| `aylis-controls` | 157 | 19 MB | **10,1 GB** |
| `aylis` (fachada) | 17 | 76 MB | 3,7 GB |
| `aylis-remote` | 12 | 74 MB | 2,7 GB |
| `aylis-project` | 23 | 22 MB | 1,8 GB |
| `aylis-dbcontrols` | 14 | 28 MB | 1,3 GB |
| `aylis-host`, `aylis-providers`, `aylis-media`, `aylis-api`, `aylis-core` | 12–36 cada | 8–29 MB | ~1 GB cada |

O tempo de link não aparece no resumo do `test-all`, mas é provavelmente o maior custo da
compilação incremental: mudar uma linha do `aylis-ide` religa 46 executáveis de ~100 MB; uma do
`aylis-controls`, 157 executáveis (mais os de todo crate que depende dele).

### O que a rodada de 19/12 deixou de fora

Três alvos falharam nessa rodada e não foram investigados aqui: `aylis-ide/docs_fresh` (as páginas
da documentação desatualizadas), `aylis-media/audio_devices` (o loopback, que depende do áudio da
máquina) e `aylis/password_never_leaves`.

## 2. Achados que valem para o workspace todo

1. **138 alvos sem declaração no `resources/test-inputs.json`.** Rodam em toda rodada, na fila
   serial, e não usam o cache. A maioria não lê nada em execução e poderia ser `"pure"`: ~127 s
   por rodada sem mudar nenhum teste. O apêndice diz, crate a crate, quais são; os que leem
   arquivo, usam hardware ou ferramenta estão anotados no apêndice (`folder_watcher`,
   `disk_space`, `node_graph_grid`, `virtual_list_chat`, os de mídia...).
2. **Um teste de tempo prende o alvo inteiro no `always`.** São quatro casos:
   - `aylis-core/lib`: um teste de `timing.rs` (atraso de `park_until` < 1 ms);
   - `aylis-controls-base/lib`: `textmate.rs:1269` ("uma tecla < 50 ms"), que leva junto 82 testes;
   - `aylis-dbcontrols/grid`: o limite de 200 ms em `grid.rs:119`, que repete o que a contagem de
     pinturas do próprio teste e o `grid_requests::the_cost_does_not_depend_on_the_row_count` já
     provam sem relógio;
   - `aylis-api/lib`: três testes de banco no `src/store.rs`, um deles com ~7,8 s de espera.

   Mover o teste de tempo (ou de banco) para um alvo próprio deixa o resto cacheável. Trocar
   relógio por contagem, como o `text_entry.rs:608` já faz, também tira a instabilidade.
3. **`always` não precisa querer dizer "um por vez".** Hoje a mesma marca diz "não use o cache"
   e "rode sozinho no fim". Muitos `always` só precisam da primeira (ferramentas das linguagens,
   bancos pelas variáveis `AYLIS_TEST_*`, ler o repositório inteiro). Uma segunda marca
   (`"exclusive"`) só para câmera, microfone, áudio, GPU e medição de tempo deixaria os outros
   rodarem em paralelo. É mudança no `test_all.rs`, e o risco é o pico de memória com vários
   cargos ao mesmo tempo (`CARGO_BUILD_JOBS` resolve).
4. **48 alvos com 0 testes** compilam, linkam e rodam à toa. São os `lib` e `bin:*` dos
   exemplos (31, que o gerador escreve: `crates/aylis-project/src/codegen.rs:983-1002`), os `lib`
   sem `#[cfg(test)]` de `aylis-controls`, `-industrial`, `-system`, `aylis-dbcontrols`,
   `aylis-capi`, `aylis-platform-console`, `aylis-demos`, `aylis-web`, `aylis-ide-web`,
   `aylis-accesskit-android`, o `bin:aylis-ide`, e testes em que todos são `#[ignore]`
   (`aylis-controls/emoji_picker_cost`, `aylis-controls/text_grid`, `aylis-host/debug_languages`) ou
   que no Windows não têm teste (`aylis-providers/ocr_macos`, os nativos do `aylis-web`). A
   correção é `test = false` (e `doctest = false`) no `Cargo.toml`.
5. **Teste que pula conta como passou.** Vários testes voltam com `eprintln!("... pulado")` quando
   falta a ferramenta ou a variável, e o `test-all` conta como `ok`:
   - **a conferir primeiro:** no `aylis-host`, `languages` compilaria 6 clientes (inclusive
     `dotnet build`) e levou 2,0 s, `api_languages` faria 14 compilações em 19,8 s e
     `kind_projects`, 14 em 9,5 s; é provável que parte das linguagens tenha sido pulada sem
     ninguém ver;
   - `aylis-controls/charts.rs:276` (sem `AYLIS_CHARTS`), os 3 testes do `noto` (sem
     `AYLIS_SHOTS`) e `aylis-db/databases` (sem as variáveis, mas ainda ligado e rodado na fila
     serial).

   Proposta: o `test-all` contar os pulados (um `ignored` em tempo de execução, ou uma linha
   `AYLIS-SKIP` lida pelo `test-all`), para o relatório mostrar o que não foi testado.
6. **Estado global mexido sem trava.** É uma corrida possível já hoje e impede agrupar:
   - `aylis-controls/transitions.rs:199` desliga `set_auto_layers`, o mesmo global que o
     `render_settings` protege com trava;
   - `aylis-controls/text_entry.rs:471` troca o idioma (`set_language`) sem trava;
   - `aylis-3d/gpu.rs:190` troca a placa (`set_choice`) enquanto os outros testes do arquivo
     criam motores em paralelo.
7. **Esperas fixas.** Somam ~30 s por rodada:

   | Onde | Espera |
   |---|---|
   | `aylis-api/src/store.rs` | ~7,8 s |
   | `aylis-api/live.rs:380` | 6,5 s (o intervalo de 5 s das credenciais) |
   | `aylis-media/recording.rs:117-122` | 6 s (~1,8 s bastaria) |
   | `aylis-markdown/disk_images` | 5 × 600 ms |
   | `aylis-api/tasks.rs` | intervalo mínimo de 1 s |
   | `aylis-providers/websocket.rs` | 1,5 s |
   | `aylis-controls-system/folder_watcher` | 700 + 500 ms |
   | `aylis-host/bridge.rs:142` | 800 ms |
   | `aylis-controls/clipboard.rs:182` e `:208` | 60 ms, com `elapsed < 60 ms` (instável) |

   O caminho é esperar a condição, ou deixar o intervalo do servidor configurável no teste.
8. **Código auxiliar copiado.** São 46 `impl Canvas` de sonda só em `aylis-controls/tests` (o
   núcleo já tem o `RecordingCanvas`). `SkiaOffscreen`/`D2dOffscreen` estão em 3 arquivos. Os
   falsos de plataforma (`FakePush`, `FakeActions`) e os auxiliares `ui`/`record`/`run_for` estão
   em 4 arquivos. O mesmo `fn ui()` se repete no `aylis-remote`. Agrupar é a hora de juntar
   isso num `mod common` por grupo.
9. **Nome de app no nome de arquivo.** Seis arquivos de `aylis-controls/tests` e um de
   `aylis-ide/tests` levam no nome o app que relatou os defeitos (no apêndice aparecem como
   `<app>`). Juntar esses arquivos num grupo `reported` é a hora de renomeá-los.
10. **A limpeza antes da rodada pode estar forçando recompilação.** A rodada de 19/12 começou com
    "limpeza do target: 1164 unidades, 38569 MB" e compilou em 990 s. `project_kinds` e
    `prelude_names` criam o projeto numa pasta temporária com o pid e a apagam no fim. Projeto fora
    da árvore ganha `opt-level = 2`. Com isso, é provável que o `cleanup` tire as unidades
    otimizadas do Aylis de "projeto apagado" e que elas voltem a compilar em toda rodada. **A
    confirmar** comparando o `target/.aylis-index.json` antes e depois de uma rodada.

## 3. Propostas, em ordem de ganho

O ganho é estimado: só a execução foi medida; compilação e link, não. Antes de cada mudança,
vale medir o alvo sozinho (`aylis-tool test-all -p <pacote>`) antes e depois, como pede o
CLAUDE.md.

| # | Proposta | Alvos | Ganho estimado | Risco |
|---|---|---|---|---|
| 1 | **Projetos de teste em pasta fixa, sem pid e sem apagar**, com o `Cargo.lock` do workspace; juntar o `cargo check` da API ao do `prelude_names` | `aylis-tools/project_kinds` (279 s), `prelude_names` (51 s), `static_crt` (11 s) e `build_index` (pasta nova por pid) | provável: a maior parte dos ~340 s, e parte da compilação inicial se a hipótese do achado 10 se confirmar | a pasta fixa acumula estado: limpar o projeto, não a pasta de compilação; duas sessões ao mesmo tempo precisam de trava |
| 2 | **`aylis-tools/apps`: um `aylis-host` só** (o teste do Pascal chama `build_host()` enquanto os de cobertura usam o `coverage_host()`, e os dois cargos rodam juntos); medir o tempo por teste; o caso puro `every_app_has_all_languages...` sai do `always` | `aylis-tools/apps` (311 s) | parte dos 311 s (precisa medir por teste; o C# roda o roteiro 2× de propósito) | nenhum, se o host for o mesmo nos dois |
| 3 | **Encurtar a fila serial**: (a) declarar os 138 alvos sem declaração; (b) separar os testes de tempo e de banco dos `lib` (achado 2), e do `aylis-tools/lib` (257 testes, `always`) os que leem o repositório ou abrem ferramentas; (c) tirar o `always` de quem não precisa (`aylis-tools/environment`, `aylis-ide/scroll_gpu`, `aylis-dbcontrols/grid`); (d) a marca `exclusive` (achado 3) | ~180 alvos | (a) ~127 s; (b)+(c) ~40 s; (d) a fila de ~975 s passa a dividir-se entre os trabalhos: provável de 1.290 s para ~500–700 s de relógio | (a) uma declaração errada faz um alvo não rodar quando devia (o resultado vem do cache); (d) pico de memória e disputa de CPU nos testes que medem tempo |
| 4 | **Pintura repetida nos testes de pixel**: `span_monitors` compara só os controles que cruzam a divisa dos monitores (o resto já está no `partial_paint`) e usa uma escala por renderizador; `partial_paint` sai na hora quando as duas imagens são iguais, antes da comparação por tom; `web_canvas` compara só a área pintada em vez de ~830 `getImageData` da tela inteira | `aylis-controls/span_monitors` (88 s), `partial_paint` (55 s), `aylis-web/browser:web_canvas` (31 s) | provável: de ~174 s para ~40–60 s | o `partial_paint` é guarda do CLAUDE.md: a cobertura (as classes, as escalas, os renderizadores) não pode diminuir, só o custo de comparar |
| 5 | **Menos executáveis** (`tests/<grupo>/main.rs` com um `mod` por arquivo de hoje; seção 4) | ~480 → ~170 (detalhe abaixo) | ~300 links a menos por rodada limpa; dezenas de GB a menos no `target`; ~0,4 s × ~300 de início de processo (~120 s somados, ~25 s de relógio); a compilação incremental de `aylis-ide` e `aylis-controls` fica bem mais curta | o resultado passa a ser por grupo (uma falha marca o grupo, mas o nome do teste continua na lista de falhas); testes que mexem em estado global precisam de trava ou ficam fora (seção 4) |
| 6 | **`test = false` nos 48 alvos vazios**, no gerador dos exemplos (subindo o `GENERATOR_VERSION`) e nos `Cargo.toml` | 48 alvos | 48 links e ~15 s; os 31 dos exemplos linkam o app inteiro | nenhum: não há teste neles |
| 7 | **`aylis-host`: as linguagens num executável só**, e menos compilações da biblioteca cliente: `*_project` e `*_subfolder` num projeto só; o cliente compilado uma vez para `languages` e `bridge`. **Antes, o achado 5** (os pulados) | `languages`, `language_projects`, `kind_projects`, `api_languages`, `api_clients`, `bridge`, `python_backend` (~65 s medidos) | de até ~9 para ~3 compilações do cliente por linguagem; 6 links do binário mais pesado; as linguagens em paralelo | pico de memória (semáforo por linguagem); se hoje há linguagens puladas, o custo real é maior do que o medido |
| 8 | **Esperas fixas por espera de condição** (achado 7) | 9 lugares | ~30 s | instabilidade se a condição não for a certa: conferir com a máquina carregada |
| 9 | **`workspace/doc` com chave só dos 7 crates que têm doctest**; `doctest = false` nos outros; o doctest do `aylis-icons`, que repete `the_constants_are_the_pack_texts`, vira `ignore` | `workspace/doc` (27 s, quase sempre refeito: a chave soma todos os `lib`) | ~27 s na maioria das rodadas | nenhum |
| 10 | **Tirar ou reforçar os testes fracos e os repetidos** (seção 5) | ~25 testes | pouco tempo; menos manutenção e menos falsa segurança | remover um teste que guardava um defeito: conferir o comentário de cada um |
| 11 | **Corrigir o estado global sem trava** (achado 6) | `transitions`, `text_entry`, `aylis-3d/gpu` | nenhum tempo; tira a corrida de hoje e libera a proposta 5 | nenhum |

## 4. Os grupos propostos (proposta 5)

### Como agrupar sem perder o motivo de cada teste

- Cada arquivo de hoje vira um módulo do grupo (`tests/<grupo>/main.rs` com `mod a; mod b;`,
  e os arquivos movidos para `tests/<grupo>/a.rs`). O `//!` do arquivo e o `///` de cada teste
  ficam como estão: o motivo (o defeito relatado, o item do roteiro) continua junto da
  conferência.
- Cada `#[test]` continua um teste com o seu nome. O nome passa a ter o prefixo do módulo
  (`a::the_x_does_y`), e cada `assert!` mantém a sua mensagem. **Não** se juntam vários testes
  num `#[test]` só: assim, uma falha não esconde as outras e o `cargo test` continua rodando cada
  um.
- "Um cenário só para várias conferências" vale onde o cenário é caro: o motor de GPU, o servidor
  da API, o projeto compilado, o `register_all`. Nesses casos, o cenário é montado uma vez
  (`OnceLock`) e cada conferência continua num `#[test]` próprio. Onde montar custa
  milissegundos (um `Ui` pequeno), não vale a troca: o isolamento importa mais.
- A declaração do grupo no `test-inputs.json` é a união das declarações dos módulos. Se um módulo
  for `always`, o grupo inteiro vira `always`, então os `always` ficam em grupo próprio.
- Os auxiliares copiados vão para um `mod common` do grupo.

### Os que ficam sozinhos de propósito

Mexem em estado do processo, medem tempo ou memória, ou precisam da thread principal:
- **`aylis-controls`:** `giant_screen`, `partial_paint` e `large_ui` (guardas de desempenho);
  `analytics_performance` (profiler único por processo); `languages` (idioma do processo);
  `plain_text` (referências em disco); `text_metrics` e `text_modes`, que registram a fonte Inter
  no processo e podem ficar juntos, num grupo só deles; `conversation_and_pip`, `push`,
  `background_service` e `device_services`, que só podem juntar-se se dividirem a mesma trava
  `SERIAL` da fila de ações.
- **Outros crates de UI:** `aylis-core` `global_tr`, `plural`, `gpu`, `image_cache` e o teste de
  `timing`; `aylis-dbcontrols` `report` (alocador contado) e `languages`; `aylis-data` `dates` e
  `languages`; `aylis-remote` `remote_profile` e `script_profile` (profiler global).
- **Renderizadores:** no `aylis-d2d`, `frame_reuse`, `color_glyphs`, `text_antialias` e
  `blend_compositor`; no `aylis-skia`, `frame_reuse` e `text_antialias`.
- **IDE e mídia:** `aylis-ide` `options_sources` e `toolpacks` (`set_var`), `scroll_gpu`
  (`harness = false`); `aylis-media` `decoder_pool`, `busy_windows` e `busy_ui_thread`.
- **`aylis-platform-winit`:** os 7 `harness = false`, que precisam da janela ou da GPU na thread
  principal; esse pacote está fora do `test-all`.

### Os grupos por crate

| Crate | Hoje | Proposto | Grupos |
|---|---|---|---|
| `aylis-controls` | 157 + `lib` vazio | ~27 | `devices` (aparelhos e plataforma), `text_editing`, `focus_keyboard`, `measures`, `charts_bi`, `emoji`, `components`, `input`, `media`, `widgets`, `platform_services`, `offscreen`, `reported` (os 6 `<app>*`), `tab_strip`, `text_fields`, `scrolling`, `system`, `layout_paint`, `paint`, `text_engine`, mais os sozinhos acima |
| `aylis-ide` | 46 + `bin` vazio | ~14 | `designer`, `mcp` (8 em 1: antes, conferir se o token e o registro de IDE não são globais por processo), `code_editor`, `project_screens`, `headless`, `manual`, mais os sozinhos |
| `aylis-core` | 36 | ~7 | `core` (30 arquivos que só usam `Ui` local), mais os 4 de estado global e o `timing` |
| `aylis` (fachada) | 17 | 2 | `framework` (15 módulos); "conferências do repositório" (`no_delphi` + `readmes`, que só usam `std` e nem precisam linkar a fachada) |
| `aylis-media` | 18 | ~5 | `devices` (com `Mutex` para câmera e áudio), `media`, e os 3 separados de propósito |
| `aylis-providers` | 14 | 2 | `providers`, `net` (com o `websocket` dentro) |
| `aylis-api` | 13 | 2 | `api` (os 11 `pure`), `api_banks` (`database`, `tables` e os 3 testes de banco do `store.rs`) |
| `aylis-dbcontrols` | 14 | ~4 | `grid` (os 7 de grade, depois de tirar o limite de tempo), mais `report`, `languages` |
| `aylis-remote` | 12 | ~5 | `protocol` + 5 arquivos pequenos com o mesmo `fn ui()`, mais os dois de profiler |
| `aylis-host` | 12 | ~4 | `languages` (os 7), `net` (`websocket`, `wss`, `system_setup`, `class_features`) |
| `aylis-project` | 23 | ~15 | `settings` (7 sobre o `.aylisproj` e publicar), `examples` (3 que percorrem `examples/`) |
| `aylis-data`, `aylis-json` | 10, 9 | 3, 2 | um grupo cada, sem os de estado global |
| renderizadores, documentos, 3D, demos | 61 | ~26 | d2d 7 → 1 (+ os 4 sozinhos), docview 6 → 1, markdown 6 → 1, vector 5 → 1, skia 4 → 1 (+ 2), demos 3 → 1, 3d 7 → 2 |
| exemplos | 31 vazios + os com teste | só os com teste | proposta 6 |

O total cai de ~530 alvos para ~170. O ganho em execução é pequeno, ~25 s de relógio, porque
esses alvos já rodam em paralelo. O ganho grande é na compilação e no disco: na
compilação incremental, mudar o `aylis-ide` religa ~14 executáveis em vez de 46, e mudar o
`aylis-controls`, ~27 em vez de 157. Sugestão: começar por um piloto, `aylis-ide` ou `aylis-core`,
e medir o link antes e depois, para confirmar a estimativa antes de mexer no resto.

## 5. Testes fracos, inúteis ou repetidos

O detalhe de cada um, com o trecho, está no apêndice. Em resumo:

- **Não conferem nada:**
  - `aylis-3d/rays::lists_ray_tracing_support` (só imprime);
  - `aylis-controls/save_the_modes_for_a_look` (só grava imagens);
  - `level_meter_has_stereo_gradient_and_mute` e o fim de três testes de `recording_widgets` (só pintam);
  - `layout_and_core_paint_without_a_platform_text_service` (só `png.is_some()`);
  - `catalogs.rs:213` ("saiu algum texto");
  - a metade "todo tema pinta" do `platform_themes_...`;
  - `charts.rs:276` e os 3 do `noto`, sem as variáveis;
  - `code_blocks_bench` e `emoji_picker_cost`, que só têm `#[ignore]`.
- **Prometem mais do que conferem:** `otp_length_shrink_and_on_complete` (não confere o
  `on_complete`) e `device_services.rs:354` (promete seguir o idioma, confere só o valor vazio).
- **Repetidos:**
  - o base64, em `image_sources` e `render_rgba`;
  - `EmergencyStop`/`SelectorSwitch`, em `industrial` e `industrial_controls`;
  - o "navega ao soltar" do `Breadcrumb`, em `modern` e `notices_and_navigation`;
  - as duas dicas do `modern`;
  - `RecordButton`, `ScreenLayout` e `MediaCard`, em 3 a 4 arquivos;
  - `controls.rs:295`, um `partial_paint` com 10 classes;
  - `auto_size.rs:60`, que repete o `focus_and_disabled`;
  - `aylis-media/microphone`, coberto por `recording.rs:106`;
  - `aylis-dbcontrols/grid`, coberto pelo `grid_requests`;
  - `language_projects` `*_subfolder`, que faz tudo o que o `*_project` faz;
  - `aylis-db/sqlite`, que repete o contrato do `databases` só para o SQLite;
  - o doctest do `aylis-icons`.
- **Trabalho repetido no mesmo alvo:**
  - `aylis-ide/docs_fresh` gera as ~275 páginas duas vezes, uma por teste;
  - `aylis-tools/dap` compila o mesmo programa duas vezes;
  - `aylis-3d` cria ~13 motores de GPU, um por teste;
  - `aylis-demos/visible` faz um `register_all` por classe;
  - `auto_size.rs:158` acumula um form por classe registrada (provavelmente quadrático).
- **No crate errado:**
  - testes que testam o `aylis-core` ou utilitários estão em `aylis-controls`
    (`desktop.rs:220`, `context_menu_key.rs:90`, `bi_trader.rs:17`, `dialogs_and_notices.rs:191`,
    `emoji.rs:79`);
  - testes do provedor estão na fachada (`system_components.rs:261` e `:330`).
- **Medem tempo em debug** e podem falhar com a máquina carregada:
  - `tree_view_key_cost_does_not_grow_with_the_tree`;
  - `d2d/text_and_layers` (< 3 s);
  - a grade de 1000 textos no navegador;
  - `virtual_list_chat.rs:385-437` e `node_graph_grid.rs:74`;
  - os do achado 2.
- **Referência que não confere fora do Windows:** `tests/visual/` só tem as imagens do Windows;
  no Linux e no macOS, o `plain_text` grava a imagem e passa.
- **Colisão entre sessões:** `aylis-host/python_backend.rs:258` grava um PNG com nome fixo, sem o pid.

---

# Apêndice: os alvos por crate

As tabelas trazem, para cada alvo, o número de testes, o que cobre, o custo (o tempo real em
19/12 e as marcas: processo, compila projeto, rede, navegador, GPU, janela, hardware, espera,
disco) e o motivo (o que o comentário do teste diz). Depois de cada tabela vêm os achados e os
agrupamentos propostos daquele crate. Os arquivos que levam o nome de um app aparecem como
`<app>`.


## Levantamento dos testes — aylis-controls (parte 1: `analytics_performance.rs` a `global_hotkey.rs`)

Escopo: os 52 primeiros arquivos de `crates/aylis-controls/tests/` (11.747 linhas, 358 testes que
passam e 3 ignorados, segundo o `medicoes/testes.json`). Não há pasta auxiliar (`tests/common`): a única
subpasta é `tests/visual/` (duas PNGs de referência, usadas por arquivos fora deste escopo). O único
arquivo que inclui código de fora é `giant_screen.rs` (`#[path = "../examples/giant_screen.rs"]`).
O `Cargo.toml` do crate não declara nenhum `[[test]]` nem `harness = false`: cada arquivo é um
executável próprio. O crate inteiro tem 158 arquivos em `tests/` (158 executáveis).

Tudo lido, nada compilado nem rodado. A coluna custo traz o tempo real de cada alvo na rodada de
19/12, seguido da avaliação pelo código.

**O que os tempos dizem:** os 52 alvos somam **29,1 s**. 44 deles ficam entre 0,3 e 0,6 s, qualquer
que seja o número de testes: o `global_hotkey` roda 10 testes em 0,3 s, o `controls` roda 41 em
0,8 s, e os arquivos de 1 teste levam 0,5 s. O tempo é quase todo o custo fixo de abrir um
executável (o processo, o carregamento das bibliotecas e o próprio `test-all`), não o que os testes
fazem. O mais lento é o `giant_screen`, com 1,8 s. Nenhum alvo do escopo é lento ao rodar. O ganho
está em ter menos executáveis: menos custo fixo por alvo, menos link e menos disco. Os achados de
"ineficiência dentro do teste" (13, 14 e 16) valem pela instabilidade e pela limpeza, não pelos
segundos.

### aylis-controls

| alvo | nº testes | o que cobre (1 linha) | custo | motivo |
|---|---|---|---|---|
| analytics_performance | 1 | `Analytics` com `performance`: tempos de handler e quadros somados entre sessões | **0,7 s** (rodada de 19/12); barato; disco temporário; sleep 12 ms × 5 cliques (~60 ms) | item 38, 3c; arquivo próprio de propósito: "o profiler do núcleo é um só por processo" |
| anchors | 1 | âncoras de Label `auto_size` acompanham o pai (janela e célula de GridLayout) | **0,5 s** (rodada de 19/12); barato | relatório de um app (11/11): a âncora era refeita a cada arrumação |
| animated_text | 1 | `AnimatedText` em instantes: opacidade/posição por letra, `after`, `on_finish` | **0,5 s** (rodada de 19/12); barato (Canvas próprio) | comportamento |
| app_choices | 3 | `show_mnemonic` do Label, `close_to_tray` do Form, `dialogs_in_window` | **0,6 s** (rodada de 19/12); médio (Skia CPU para o text service; PNG só com `AYLIS_SNAPSHOT`) | escolhas que nascem desligadas |
| approved_features | 14 | Avatar, GridLayout linhas, MessageDialog, `auto_check`, `highlight_mode`, `main_form_center`, hover card, popover | **0,5 s** (rodada de 19/12); barato | recursos aprovados |
| auto_select_return | 1 | `auto_select` do Edit não reaplica ao voltar de menu/modal | **0,5 s** (rodada de 19/12); barato | comportamento |
| auto_select_touch | 3 | toque que foca Edit com `auto_select` mostra alças; mouse não | **0,5 s** (rodada de 19/12); barato (Canvas próprio) | pedido de 08/12 |
| auto_size | 7 | `auto_size` de rótulos, contêineres, grid/flow; ramos escondidos; Layout sem `fill` | **0,5 s** (rodada de 19/12); médio (um teste cria TODAS as classes registradas) | rádios em FlowLayout (pedido de um app) |
| auto_width | 2 | `auto_width` de contêiner e `Ui::content_height` | **0,5 s** (rodada de 19/12); barato | recurso |
| automation | 7 | itens acessíveis (abas, listas, menus, árvore, calendário) clicados sem mouse | **0,5 s** (rodada de 19/12); barato | automação/leitor de tela |
| background_service | 5 | `BackgroundService` com host falso: `kind` com `\|`, troca, recusa, timeout, PushTrigger | **0,5 s** (rodada de 19/12); barato (tempo simulado) | recurso |
| band_sizes | 4 | tamanho declarado × medido em faixas (`self_align`, pais escondidos, `most_top`) | **0,5 s** (rodada de 19/12); barato | defeitos |
| base_controls_fixes | 13 | defeitos da base (Label com marcas, Colar pelo teclado, undo do `insert_text`, cursores, EmojiPicker, menu, borda do Button, EmptyState, confirmação perigosa) | **0,5 s** (rodada de 19/12); barato (Canvas próprio) | defeitos corrigidos |
| bi_trader | 6 | pivot, indicadores, treemap, slicer, order book/watchlist; `format_number` | **0,8 s** (rodada de 19/12); barato | comportamento |
| borders | 2 | seleção Win32 azul-claro com texto preto; `border: false` nos de texto | **0,5 s** (rodada de 19/12); barato | recurso |
| button_choices | 16 | rádios/grupos/chips/estrelas/range/passos/progress circle/painel clicável | **0,5 s** (rodada de 19/12); barato | auditoria de 10/12 (lote botoes-escolhas) |
| caret_handle | 2 | gota do cursor no Edit e no Memo (toque, arrastar, sumir) | **0,5 s** (rodada de 19/12); barato | comportamento móvel |
| catalogs | 6 | Material 3 / iOS: Liquid Glass, AppBar, rail, wheel picker, bottom sheet, pintura em 3 temas | **0,5 s** (rodada de 19/12); barato-médio (3 temas × 14 classes) | catálogos M3/iOS |
| change_by_code | 6 | `on_change` disparado por código (set_prop, tipado, protocolo), não no designer | **0,4 s** (rodada de 19/12); barato | decisão do autor de 08/11 |
| charts | 10 | Chart: séries, JSON do Chart.js, legenda, clique, zoom, datas, waffle, sankey, valores nas barras | **0,6 s** (rodada de 19/12); barato (+1 teste que só grava PNG com `AYLIS_CHARTS`) | issue 19 do GitHub (valores) |
| charts_and_drawing_behavior | 23 | correções em Chart, Pivot, Slicer, mapa, Trader, NodeGraph, PaintCanvas, Wire, animação, Path | **0,8 s** (rodada de 19/12); barato | "cada teste fixa uma correção" |
| clipboard | 8 | área de transferência no processo, componente `Clipboard`, imagens, arquivos, fila assíncrona | **0,5 s** (rodada de 19/12); barato; sleep 60 ms por gravação (~240 ms no total); mede tempo (instável) | recurso |
| code_editor | 7 | Memo como editor: undo, pares, operações de linha, find/replace, Ctrl+D, sugestões, UTF-16, linha enorme | **0,4 s** (rodada de 19/12); médio (linha de ~240 mil caracteres em debug) | linha enorme (26/11) |
| code_editor_extras | 8 | CodeEditor: classe própria, dobras, Ctrl+K, multicursor, Ctrl+B, minimapa, Ctrl sobre nome | **0,5 s** (rodada de 19/12); médio (Skia CPU no minimapa) | 07/11 (Ctrl+clique) |
| combo_drop_down | 5 | lista do ComboBox: `drop_down_count`, roda, barra, encolher | **0,5 s** (rodada de 19/12); médio (Skia CPU em pixels num teste) | comportamento |
| command_palette | 4 | busca sem acento, recentes, `on_query_change` com espera, `open` | **0,5 s** (rodada de 19/12); barato (tempo simulado) | recurso |
| containers_keyboard | 7 | ScrollBox/Splitter/Expander/Frame: teclado, trilho, limite, filho escondido, `form` do Frame | **0,5 s** (rodada de 19/12); barato | auditoria de 10/12 (B2–B5, B14, D7) |
| content_measures | 4 | `auto_size` em volta de filho client, `auto_width` de rótulo, texto cortado do botão | **0,5 s** (rodada de 19/12); barato (Canvas próprio) | defeitos |
| context_menu_key | 2 | tecla Menu e Shift+F10 abrem o menu de contexto; nome da tecla | **0,5 s** (rodada de 19/12); barato | recurso |
| controls | 41 | Edit, CheckBox, Radio, Switch, ProgressBar, ScrollBox, Splitter, ComboBox, toque, menus, temas, atalhos | **0,8 s** (rodada de 19/12); barato-médio (muitos `Ui` pequenos) | suíte geral (sem doc de arquivo) |
| conversation_and_pip | 5 | NotifyAction de conversa, PictureInPicture, seletor de fotos (serviços falsos) | **0,5 s** (rodada de 19/12); barato; serializados por `static SERIAL: Mutex` | "a fila de eventos das ações é do processo" |
| crop_box | 2 | recorte: cantos, miolo, clique parado, alças `framed` fora | **0,5 s** (rodada de 19/12); barato | comportamento |
| desktop | 13 | `place`, borda `none`, segunda instância (token, resposta adiada), Screen, sessão, bandeja, ApplicationEvents, PNG do núcleo | **0,5 s** (rodada de 19/12); barato | recursos de janela/sistema |
| device | 9 | Permissions, Biometrics, AppLink (lixeira, links), sensores, gamepad, Screen monitores, LocalStorage | **0,5 s** (rodada de 19/12); barato (serviços falsos) | recurso |
| device_services | 11 | localização negada, bússola, rede, vibração, telefone, lock screen, gamepad, timers ociosos, NFC, PushTrigger, canal | **0,5 s** (rodada de 19/12); barato (tempo simulado) | recurso |
| dialogs_and_notices | 9 | `prompt`, ícone/cor nas caixas, ToastStack, EmptyState, `fold`, `danger` | **0,5 s** (rodada de 19/12); barato | recurso |
| drag_drop | 9 | arrastar e soltar: limiar, destaque, remoto, DragImage, Label, `drop_outline`, `drop_types` | **0,5 s** (rodada de 19/12); barato (Canvas próprio) | item 105 de um app (contorno) |
| editing_extras | 14 | PaintCanvas seta/texto, ComboBox outlined, ícone do Edit, `stroke_dash`, markup, barras pelo tema, `sql`, tokens | **0,6 s** (rodada de 19/12); médio (Skia CPU em 2–3 testes) | recursos |
| editors | 6 | AngleDial, ShadowEditor, EasingEditor, TimingEditor com mouse; gradiente; 3 temas | **0,5 s** (rodada de 19/12); barato | comportamento |
| emoji | 3 | EmojiPicker busca/recentes; **projeção do MapView** | **0,7 s** (rodada de 19/12); barato | recurso |
| emoji_picker_cost | 0 (3 `#[ignore]`) | custo de pintar o EmojiPicker no Direct2D (janela HWND real), sem desenho, no Skia | **0,6 s** (rodada de 19/12); caro quando rodado (janela, GPU, mede tempo); na bateria: só compila e linka | item 162; medição manual em release |
| emoji_picker_features | 7 (6 passam) | `hidden_groups`, `max_results`, `hide_unsupported`, `group_icons`, `empty_text`; glifos Skia/D2D | **0,6 s** (rodada de 19/12); médio-caro (catálogo inteiro de emojis pelo Skia, duas vezes pelo parágrafo; D2D no Windows) | primeira abertura levava ~1,4 s |
| focus_and_disabled | 16 | foco ao desligar/esconder, Tab rola ScrollBox, `pointer_cancel`, atenuado | **0,5 s** (rodada de 19/12); barato | tema N2 da auditoria de 10/12 |
| focus_on_press | 1 | apertar controle sem `can_focus` mantém o foco | **0,5 s** (rodada de 19/12); barato | comportamento |
| font_names | 1 | fontes nomeadas do projeto | **0,8 s** (rodada de 19/12); barato (Canvas próprio) | recurso |
| form_files_drop | 1 | arquivos soltos no form com `on_files_drop` | **0,5 s** (rodada de 19/12); barato | relatório de um app (21/11) |
| form_stack | 5 | `FormStack`: pilha por aba, voltar, foco, deslize | **0,5 s** (rodada de 19/12); barato | issue 14 do GitHub |
| form_window | 7 | `form_scale`, monitor, `on_resize_end`, `pointer_over`, `bring_to_front` | **0,8 s** (rodada de 19/12); barato (tempo simulado) | recurso |
| frame_requests | 7 | quem pede quadro: só a janela que muda; 900 movimentos sem quadro; fechar janela | **0,5 s** (rodada de 19/12); barato-médio | 08/11, 01/12, 08/12, 11/12; relatado por um app |
| get_mut_layers | 3 | `get_mut` em TreeView com camada repinta igual ao zero; frame JSON no Skia e no D2D (GPU) | **0,8 s** (rodada de 19/12); médio (Skia CPU; D2D na placa, pula sem placa) | relatado por um app em 18/12 (item 8) |
| giant_screen | 1 | tela 19.200 × 6.480 (~18 mil componentes) contra `medicoes/giant_screen.json` | **1,8 s** (rodada de 19/12); caro (em debug: 1 repetição × 8 quadros; tempos só em release) | diretriz de desempenho; base regravada com `AYLIS_UPDATE_BENCH` |
| global_hotkey | 10 | GlobalHotkey com serviço falso: registro, erro, designer, plataforma sem recurso, recusa tardia | **0,3 s** (rodada de 19/12); barato (threads curtas só para o `post`) | Wayland (registro único, recusa tardia) |

#### Achados

**REDUNDANTE**

1. `controls.rs:295` `every_control_can_be_created_by_name_and_painted`: cria só 10 classes fixas
   (`["Label", "Button", "Edit", ...]`), pinta num `NullCanvas` e confere que `FloatAnimation` está no
   registro. Coberto com folga por `partial_paint.rs:135` (fora do escopo; percorre
   `ui.registry().iter()` inteiro e pinta) e por `auto_size.rs:158`
   `every_leaf_control_with_auto_size_has_a_height` (cria todas as classes registradas). A
   conferência do registro já está em `crates/aylis/tests/classes.rs`. Candidato a remoção.
2. `auto_size.rs:60` `hiding_a_screen_takes_the_focus_out_of_it`: é teste de foco, no arquivo errado
   ("esconder o Layout com o Edit focado → `focused == None` e `on_exit`"). Sobrepõe
   `focus_and_disabled.rs:80` (`disabling_the_parent_moves_the_focus_out_of_it`), `:91`
   (`hiding_the_focused_control_moves_the_focus_to_the_next`) e `:104`
   (`disabling_the_only_focusable_clears_the_focus`). O único extra é o `on_exit`; mover para
   `focus_and_disabled` (ou acrescentar o `on_exit` lá) e apagar daqui.
3. `FakePush`, `FakeActions`, `ui()`, `record()` e `run_for()` copiados quase iguais em
   `background_service.rs:15-38,150-165` e `device_services.rs:16-40,276-305`; `record()` de novo em
   `device.rs:38` e `conversation_and_pip.rs:48`. Os testes de PushTrigger
   (`background_service.rs:170,194` e `device_services.rs:331`) montam o mesmo cenário
   (PushNotifications + PushTrigger + `run_for(3.0)`) com ações diferentes: não redundantes nas
   conferências, mas o mesmo cenário em dois executáveis.
4. Mesmos componentes divididos entre arquivos: `Screen` em `device.rs:379` e `desktop.rs:126,161,233`;
   `Gamepad` em `device.rs:279,340` e `device_services.rs:197,216`; `NotifyAction` em
   `conversation_and_pip.rs` e `device_services.rs:354`. Complementares (não redundantes), mas
   mostram que a separação dos arquivos é por data de pedido, não por tema.
5. `code_editor.rs:99` (Ctrl+D no `Memo`) × `code_editor_extras.rs:141` (Ctrl+D no `CodeEditor`):
   comportamentos diferentes de propósito (no Memo o segundo Ctrl+D move a seleção, `(20, 21)`; no
   CodeEditor vira multicursor). Não é redundância, mas `code_editor.rs` ("O Memo como editor de
   código") e `code_editor_extras.rs:34` ("o Memo comum fica só caixa de texto") se contradizem no
   texto: provável que parte de `code_editor.rs` hoje exercite o Memo interno do CodeEditor com
   `code_editing` ligado; vale conferir se ainda é o caminho que o app usa.
6. Provável sobreposição fora do escopo: `code_editor.rs:159` `a_huge_line_draws_only_the_visible_part`
   × `memo_long_line.rs` (mesmo tema "linha longa no Memo"); conferir na outra metade.

**INÚTIL/FRACO**

7. `charts.rs:276` `save_sankey_and_waffle_for_a_look`: `let Some(dir) = std::env::var_os("AYLIS_CHARTS") else { return };`
   — sem a variável (sempre, na bateria) não confere nada e conta como teste que passou. É uma
   ferramenta de olhar, não teste: virar exemplo ou `#[ignore]` com o motivo.
8. `device_services.rs:354` `notify_action_channel_name_follows_the_language`: o nome promete seguir o
   idioma, mas só confere `channel_name == ""` (o padrão). Fraco: ou o nome está errado, ou falta a
   conferência do idioma.
9. `catalogs.rs:213` `gauges_rings_and_loading_paint_in_every_look`: cria 14 classes em 3 temas e só
   confere `!p.texts.is_empty()` — passa se UMA das 14 desenhar texto. É praticamente "não entra em
   pânico". Também coberto por `partial_paint` (todas as classes) e pelo teste de cores de todos os
   controles (`crates/aylis/tests/colors_and_fonts.rs`).
10. Testes de outro crate num executável do `aylis-controls` (não dependem de nenhum controle):
    - `desktop.rs:220` `the_core_encodes_a_small_png` (`aylis_core::image::encode_png`) → `aylis-core`;
    - `context_menu_key.rs:90` `the_menu_key_has_a_name` (`aylis_core::keys::parse_shortcut`) → `aylis-core`;
    - `bi_trader.rs:17` `numbers_follow_the_locale` (`format_number`) e `dialogs_and_notices.rs:191`
      `fold_ignores_accents_and_case` → testes de unidade (`#[cfg(test)]`) no crate de origem;
    - `emoji.rs:79` `map_projection_round_trips_and_parses_markers` (projeção do MapView) está no
      arquivo do EmojiPicker.
    Baratos, mas no lugar errado; não justificam executável próprio.
11. Asserts só de registro/nome, já conferidos pelo catálogo (`cargo test -p aylis-remote --test
    catalog`): `global_hotkey.rs:188` `the_properties_and_events_are_in_the_registry`,
    `approved_features.rs:209` `form_position_main_form_center_has_a_name`,
    `dialogs_and_notices.rs:184` `a_new_empty_state_has_no_action_button` (um `get_prop` do padrão;
    vale como guarda da decisão "sem botão por padrão", então fica, mas pode ir para um teste de
    padrões junto com outros).

**INEFICIENTE**

12. `emoji_picker_cost.rs` (3 testes, todos `#[ignore]`): na bateria roda 0 testes, mas é compilado e
    linkado (com `aylis_d2d`, `aylis_skia` e Win32) a cada mudança no crate. A separação é proposital
    (medição manual em release, com janela HWND real), mas o lugar certo é um exemplo
    (`examples/emoji_picker_cost.rs`, como o `giant_screen`/`large_ui`) ou um módulo `#[ignore]`
    dentro do grupo do EmojiPicker: economiza um executável sem perder nada.
13. `emoji_picker_features.rs:229` `the_fast_glyph_check_of_skia_agrees_with_the_paragraph`: percorre o
    catálogo inteiro de emojis três vezes — `fast` pelo caminho rápido, `differ` chama
    `has_glyphs_by_paragraph` para cada um, e de novo `by_paragraph` só para medir e imprimir o tempo
    (`println!`); `assert_eq!(by_paragraph.len(), fast.len())` é trivial. A terceira passada (a mais
    cara, a do parágrafo) pode sair: o `differ` já faz a comparação. Medido, o alvo inteiro levou
    0,6 s: o ganho é de décimos de segundo, e a mudança é mais limpeza que velocidade.
14. `clipboard.rs:182` e `:208`: `SlowBoard::set_text` dorme 60 ms reais (`std::thread::sleep(SLOW)`),
    e o teste exige `start.elapsed() < SLOW` para três `set_content` seguidos. Com a máquina
    carregada (o `test-all` com vários pacotes) pode falhar sem defeito (mede tempo, instável).
    Alternativa: o falso bloquear num canal/barreira até o teste liberar, conferindo que o `set`
    voltou antes de liberar — sem sleep e sem relógio.
15. `giant_screen.rs:50`: em debug (o `test-all`) monta a tela de ~18 mil componentes e pinta 8
    quadros só para conferir área e controles pintados. É a diretriz do projeto (área sempre). Na
    medição foi o alvo mais lento do escopo, mas levou só 1,8 s. Arquivo próprio é necessário (a base em
    `medicoes/`, a regravação com `AYLIS_UPDATE_BENCH`, o `cargo test --release --test giant_screen`
    citado no CLAUDE.md). Manter separado.
16. `auto_size.rs:158`: cria um `Form` raiz novo por classe registrada no mesmo `Ui` (centenas de
    forms vivos, um `ui.layout()` por classe — cada layout percorre todos os forms já criados,
    provável custo quadrático). Medido, o alvo inteiro levou 0,5 s: hoje não pesa, mas cresce com o
    número de classes. Liberar o form a cada volta (`ui.free(form)`) manteria o custo linear.
17. 21 dos 52 arquivos escrevem o próprio `impl Canvas for ...` só para guardar textos/retângulos
    (`Probe`, `Texts`, etc.: animated_text, auto_select_touch, base_controls_fixes, borders,
    button_choices, caret_handle, catalogs, charts, charts_and_drawing_behavior, content_measures,
    controls, crop_box, drag_drop, editing_extras, editors, emoji, emoji_picker_cost,
    emoji_picker_features, focus_and_disabled, font_names, frame_requests); no crate inteiro são 46.
    Já existe `aylis_core::pages::RecordingCanvas` (usado em `analytics_performance.rs`). Não pesa na
    execução, mas pesa na compilação (cada cópia compila em cada executável) e na manutenção (mudou
    o trait `Canvas`, 46 arquivos mudam). Um `tests/common/probe.rs` (ou o `RecordingCanvas`) resolve.
18. Arquivos de 1 teste que são um executável inteiro (link de `aylis-controls` com todas as
    famílias): `anchors`, `animated_text`, `auto_select_return`, `focus_on_press`, `font_names`,
    `form_files_drop` (além de `analytics_performance` e `giant_screen`, que têm motivo). Todos
    baratos de rodar; o custo é só compilar/linkar e o disco de cada executável.

**Separações propositais (não agrupar sem cuidado)**

- `analytics_performance.rs:3`: "Num arquivo de teste só seu: o profiler do núcleo é um só por
  processo." Agrupar quebraria o `assert!(!profile::is_on())` se outro teste ligar o profiler em
  paralelo. Manter separado.
- `conversation_and_pip.rs:63`: `static SERIAL: Mutex<()>` porque "a fila de eventos das ações é do
  processo". Juntar com `background_service`/`device_services` (que também usam `ActionService` e
  `PushTrigger`) exige que TODOS os módulos que tocam essa fila usem o mesmo `SERIAL` (num
  `common.rs`), senão passam a interferir entre si — hoje não interferem só porque estão em
  processos diferentes.
- `giant_screen.rs`: base em arquivo, modo release, regravação. Manter.
- `emoji_picker_cost.rs`: `#[ignore]`, janela Win32 real, medição manual. Separado por natureza, mas
  pode virar exemplo (achado 12).
- `get_mut_layers.rs:128`: o caso D2D pula sem placa (`println!("sem placa: pulou")` e `return`):
  conta como passou sem conferir; aceitável, mas o relatório do `test-all` não distingue.
- Nenhum arquivo do escopo mexe em variável de ambiente com `set_var`; só leem (`AYLIS_SNAPSHOT`,
  `AYLIS_CHARTS`, `AYLIS_COMBO_PNG`, `AYLIS_UPDATE_BENCH`). Nenhum abre porta, processo ou rede.

#### Agrupamentos propostos

Os grupos seguem o padrão `tests/<grupo>/main.rs` com `mod <arquivo_antigo>;` (cada arquivo vira um
módulo sem mudar os testes, as mensagens nem os comentários), mais um `mod common;` com o `Probe`, o
`ui()`, o `record()` e o `run_for()`. Os nomes dos testes ficam prefixados pelo módulo
(`device::gamepad_...`), então o `--exact` e o histórico continuam achando cada um.

1. **`tests/devices/`** — `background_service`, `device`, `device_services`, `conversation_and_pip`,
   `global_hotkey`, `desktop`, `form_window` (7 executáveis → 1; 60 testes).
   Ganho: 6 links a menos; elimina as cópias de `FakePush`/`FakeActions`/`record`/`run_for`/`ui`.
   Risco: o `SERIAL` do `conversation_and_pip` precisa valer para todos os módulos que usam a fila
   de ações (`background_service`, `device_services`); `global_hotkey` usa `std::thread::spawn` só
   para chamar o `post`, sem estado global (seguro).
2. **`tests/text_editing/`** — `code_editor`, `code_editor_extras`, `caret_handle`,
   `auto_select_return`, `auto_select_touch`, `clipboard`, `editing_extras`, `borders`
   (8 → 1; 50 testes). Ganho: 7 links; `caret_handle` e `auto_select_touch` têm setups de toque quase
   iguais. Risco: `clipboard` usa o relógio real (achado 14) — rodando ao lado de testes pesados no
   mesmo processo, a instabilidade aumenta; corrigir o achado 14 antes.
3. **`tests/focus_keyboard/`** — `focus_and_disabled`, `focus_on_press`, `containers_keyboard`,
   `context_menu_key`, `automation` (5 → 1; 33 testes); mais o `hiding_a_screen...` de `auto_size`
   (achado 2). Coordenar com a outra metade (`keyboard.rs`, `keyboard_capture.rs`,
   `keyboard_only.rs`, `menu_keyboard.rs`, fora do escopo), que é o mesmo tema. Risco baixo: tudo
   por `Ui` próprio, sem estado global visto.
4. **`tests/layout_measures/`** — `anchors`, `auto_size`, `auto_width`, `band_sizes`,
   `content_measures`, `font_names` (6 → 1; 19 testes). Ganho: 5 links (três deles de 1–2 testes).
   Risco baixo.
5. **`tests/charts_bi/`** — `charts`, `charts_and_drawing_behavior`, `bi_trader`, `editors`
   (4 → 1; 45 testes); na outra metade, provável `industrial*.rs` também. Ganho: 3 links; um `Probe`
   só (charts e charts_and_drawing_behavior têm cada um o seu). Risco baixo.
6. **`tests/emoji/`** — `emoji`, `emoji_picker_features`, `emoji_picker_cost` (como módulo
   `#[ignore]` ou exemplo) (3 → 1; o `map_projection` sai para o grupo dos gráficos/mapa). Ganho: 2
   links, e o executável que hoje roda 0 testes deixa de existir. Risco: o teste de custo D2D cria
   uma janela HWND; como `#[ignore]`, não roda na bateria.
7. **`tests/components/`** (ou dentro de `controls.rs`) — `approved_features`, `app_choices`,
   `base_controls_fixes`, `button_choices`, `catalogs`, `change_by_code`, `combo_drop_down`,
   `command_palette`, `crop_box`, `dialogs_and_notices`, `drag_drop`, `form_stack`,
   `form_files_drop`, `animated_text`, `controls` (15 → 1 ou 2; ~140 testes). Ganho: o maior em
   número de executáveis (13–14 links). Risco: executável grande recompila inteiro a cada mudança
   num dos módulos (perde-se o "só o que mudou" do `test-all` por arquivo); talvez dividir em dois
   (comportamento de controles × diálogos/forms).
8. **Manter separados**: `analytics_performance` (profiler por processo), `giant_screen` (base e
   release), `frame_requests` e `get_mut_layers` (poderiam ir para um grupo `repaint/` com
   `partial_paint.rs`/`paint_rate.rs` da outra metade; nenhum estado global visto, risco baixo, mas
   `get_mut_layers` traz `aylis_d2d`/`aylis_skia` para quem não usa).

Total possível no escopo: de 52 executáveis para ~10–11, sem tirar nenhuma conferência. Pelos tempos de 19/12, cada alvo custa ~0,5 s fixos: de 29,1 s para provavelmente ~6–8 s de execução no escopo (estimativa: ~0,5–0,8 s por grupo + 1,8 s do `giant_screen`), além de ~40 links a menos.

### Resumo desta parte

Os 5 maiores ganhos:

1. **Menos executáveis**: os 52 arquivos viram ~10–11 (grupos 1 a 7). São ~40 links a menos de
   `aylis-controls` com todas as famílias, e menos disco no `F:\aylis\target`. Pelos tempos reais
   (44 de 52 alvos entre 0,3 e 0,6 s, qualquer que seja o número de testes), o custo é o fixo de cada
   executável: provavelmente de 29,1 s para ~6–8 s no escopo. É o único ganho de execução que pesa.
2. **`emoji_picker_cost.rs`**: compila e linka (D2D, Skia, Win32) para rodar 0 testes na bateria.
   Deve virar exemplo ou módulo `#[ignore]` do grupo do emoji.
3. **`emoji_picker_features.rs:229`**: a terceira passada pelo catálogo inteiro pelo parágrafo do
   Skia só serve para imprimir o tempo. O alvo inteiro levou 0,6 s, então é limpeza e não velocidade.
4. **Testes inúteis, fracos ou repetidos**:
   - `charts.rs:276` não confere nada sem a `AYLIS_CHARTS`;
   - `controls.rs:295` repete o `partial_paint`;
   - `catalogs.rs:213` só confere "algum texto";
   - `device_services.rs:354` tem um nome que promete mais do que confere;
   - `auto_size.rs:60` repete o `focus_and_disabled`;
   - 5 testes são do `aylis-core` ou de utilitários (`desktop.rs:220`, `context_menu_key.rs:90`,
     `bi_trader.rs:17`, `dialogs_and_notices.rs:191`, `emoji.rs:79`) e estão no lugar errado.
5. **Instabilidade e custo escondido**:
   - `clipboard.rs:182/208` dorme 60 ms reais e exige `elapsed < 60 ms`, o que é instável com a
     máquina carregada. Trocar por uma barreira tira o sleep e o relógio.
   - `auto_size.rs:158` acumula um form por classe registrada, com custo provavelmente quadrático.
     Liberar o form a cada volta resolve.
   - 21 `Canvas` de sonda são cópias e podem virar um `common/probe.rs`.

## aylis-controls — testes de `icon_stroke_width.rs` a `render_rgba.rs` (52 arquivos) e o `lib`

Levantamento só de leitura. Os tempos são os da rodada de 19/12.
`giant_screen.rs` é o arquivo 51 da lista e fica fora deste intervalo (1,8 s na rodada); `partial_paint.rs` está nele.

Números do escopo: 52 executáveis de `tests/` + o `lib`, 357 testes que passam e 2 ignorados (medições).
Tempo somado: **80,5 s**, sendo **54,6 s só do `partial_paint`**. Os outros 51 alvos ficam entre 0,3 e 0,8 s
cada (~26 s ao todo). Como os de 1 teste levam o mesmo que os de 33 (`keyboard_only`, 1 teste: 0,4 s;
`lists_and_dates`, 33 testes: 0,5 s), **quase todo esse tempo é o custo fixo de abrir o executável**, não os testes.
Esse custo fixo é provavelmente o carregamento de um binário grande de debug no Windows, com o antivírus
olhando cada `.exe` novo. Além disso, cada arquivo é um link de `aylis-controls` inteiro com as dependências.
O tempo de link não está medido, mas provavelmente é o maior custo da compilação incremental: são 52 links
para mudar uma linha do crate.

### aylis-controls

| alvo | nº testes | o que cobre (1 linha) | custo | motivo |
|---|---|---|---|---|
| icon_stroke_width | 3 | `stroke_width` do `Icon` e `Ui::icon_rgba`/`invoke` fora da tela, Skia e D2D iguais | 0,5 s; barato; GPU/D2D (Windows) | os dois renderizadores dão o mesmo ícone |
| image_sources | 3 | base64, cor dominante, `Image` com bytes e arquivo | 0,5 s; barato; disco temporário (1 png) | relatório de um app (21/11): capa não aparecia |
| industrial | 2 | o `Pipe` segue os ligados; `EmergencyStop`/`SelectorSwitch` pelo `click` | 0,5 s; barato | — |
| industrial_controls | 11 | os industriais clicáveis com mouse e teclado, mostradores, luzes, animação parada | 0,5 s; barato | — |
| interceptor | 7 | `EventInterceptor`: antes do handler, cancelar, escopos, remoto, linhas e frames | 0,8 s; barato | item 18 (04/11) |
| keyboard | 6 | Enter como Tab, ordem campo → pai, Alt+letra, Enter/Espaço no botão, Ctrl+C na caixa | 0,5 s; barato | — |
| keyboard_capture | 7 | `KeyboardCapture`, cursor por imagem, travas do teclado | 0,5 s; barato | janela de vídeo igual no Windows e no Linux (24/11) |
| keyboard_only | 1 | um form inteiro só pelo teclado (Tab, Espaço, setas, Enter) | 0,4 s; barato | acessibilidade |
| label_lines | 3 | `Label` com `line_height`/`max_lines`/`markup` não passa da altura | 0,5 s; barato | relatório de um app (21/11), item 106 |
| languages | 1 | mensagens do Aylis por idioma (pt, en, es, de, sem catálogo) | 0,4 s; barato; **estado global do processo** | idioma é do processo: binário à parte **de propósito** |
| large_ui | 1 | a área repintada do exemplo `large_ui` (>1000 controles) fica pequena | 0,7 s; médio (Ui grande) | item 5; a área e não o tempo, para valer em debug |
| lib | 0 | os `#[cfg(test)]` do `src` (não há nenhum) | 0,3 s; **executável vazio** | — |
| list_animations | 6 | animações nas linhas recicladas da `VirtualList` | 0,5 s; barato | decidido em 22/11 |
| lists_and_dates | 33 | Calendar, DateEdit/TimeEdit, ListView/TreeView/VirtualList, CommandPalette, EventCalendar, arquivos, acessibilidade | 0,5 s; médio (árvore de 100 mil nós); **mede tempo** (1 teste) | auditoria do lote |
| map_view | 5 | `MapView` como imagem, cache de blocos da thread, linhas, marcadores, filtro escuro | 0,4 s; barato (HTTP falso) | — |
| media_card_rename | 5 | renomear embutido no `MediaCard` | 0,5 s; barato | pedido de um app (11/11) |
| media_controls_input | 9 | CropBox, SeekBar, Waveform, RecordButton, MediaCard, ScreenLayout, FrameView pelo teclado e pelo nome | 0,5 s; barato | auditoria do lote mídia (10/12) |
| memo_assist | 3 | corretor, autocompletar e localizar leem só os pedaços | 0,5 s; barato | 29/11 |
| memo_hbar | 4 | barra horizontal do Memo sem quebra e a última linha acima dela | 0,5 s; barato | — |
| memo_long_line | 2 | linha enorme: mede só o visível, o clique acha o caractere por blocos | 0,5 s; barato | 26/11 |
| memo_methods | 3 | métodos do Memo pelo `invoke` (undo/redo, seleção, linhas, localizar) | 0,5 s; barato | — |
| memo_scroll | 11 | roda, barras, deslizamento, minimapa, `on_change` só com quem ouve | 0,5 s; barato | decisão de 15/11 (cópia do texto) |
| menu_items | 7 | item com submenu clicável, `content` emprestado, teclado com foco no conteúdo | 0,5 s; barato | pedido do autor (17/11) |
| menu_keyboard | 6 | `&`/Alt+letra, F10, Home/End/letra, atalho em submenu desligado | 0,5 s; barato | achados B30, B31, B33, B34 (10/12) |
| mobile_reports | 5 | sombra do `flat`, `AppBar`, vidro do iOS 26, faixa da barra de status, alerta no celular | 0,6 s; médio; **Skia em pixels** | issues 7 a 11 e 15 do GitHub (15/12) |
| modal_in | 5 | `show_modal_in`: só o contêiner bloqueado, Esc, `key_preview` | 0,5 s; barato | — |
| modern | 20 | subtipos, mistura de temas, ícones, dicas, segmented/breadcrumb/hotkey/dpad, NodeGraph, temas de plataforma | 0,5 s; médio (33 temas × 9 controles num teste) | pedidos de um app (29/11), 07/11 (dica) |
| more_controls | 29 | fase 16: Memo, NumberBox, TrackBar, datas, listas, árvore, abas, Timer, toque longo, caixa de mensagem, menu, joystick | 0,5 s; barato | — |
| notices_and_navigation | 23 | Snackbar, ToastStack, Banner, EmptyState, Badge, Avatar, Breadcrumb, Stepper, PageControl, Timeline, Gauge, DirectionPad, Joystick | 0,5 s; médio (~41 s simulados em quadros de 1/60, ~2.500 pinturas em canvas falso) | auditoria visuais-feedback (10/12) |
| orientation | 4 | a orientação pedida: app, form à frente, desenvolvimento | 0,5 s; barato | pedido do autor (14/11) |
| origin_scope | 2 | Popover e `content` de menu mantêm o escopo do frame de origem | 0,5 s; barato | — |
| outside_the_form | 3 | camada do que passa da borda no designer, balão da barra de mídia, seek com timer | 0,5 s; barato | custo de quadro (Model3D) |
| overscroll_axes | 2 | o fim da rolagem só no eixo que rola | 0,4 s; barato | relatado por um app (15/11) |
| paint | 12 + 1 ign. | PaintCanvas: ferramentas, desfazer, salvar/abrir, seleção, alças, traço por blocos, contorno de texto (Skia) | 0,5 s; médio; Skia; disco temporário | — (`measure_the_thick_outline` é `#[ignore]` de medição) |
| paint_rate | 3 | `max_paint_rate`: junta as mudanças sem entrada, a entrada pinta na hora | 0,5 s; barato (relógio simulado) | — |
| palette | 3 | cores com nome (tema e paleta do projeto), recalculadas ao trocar de tema | 0,5 s; barato | — |
| panel_click | 4 | clique simulado no Panel, `on_show` do form no Frame, Label `auto_size`, `radius` por canto | 0,5 s; barato | relatórios de um app (11/11) |
| panel_hover | 2 | `hover_fill`/`pressed_fill`/`interactive` do Panel | 0,5 s; barato | relatório de um app (21/11) |
| **partial_paint** | 18 + 1 ign. | pintura por parte igual à inteira: todas as classes (hover/foco/deslize) no Skia, D2D e texto core; camadas, transições, rolagens por cópia, zoom, PaintCanvas | **54,6 s; caro**; Skia + D2D 1280×960; repete cenário caro; disco só com `AYLIS_PARTIAL_DUMP` | guarda de desempenho do CLAUDE.md (manter) |
| path_lists | 2 | `OpenDialog` e `FileDropZone` mandam os caminhos como lista | 0,5 s; barato | `;` no nome não parte |
| pending | 6 | ListBox multisseleção, "hoje" no fuso local, realce de sintaxe (rust/python/json e as outras linguagens), Memo com recuo | 0,5 s; barato | "pendências fechadas" |
| plain_text | 4 | Memo/Edit `plain` + `auto_size`; Memo sem fundo sobre imagem, Skia e D2D, contra referência PNG | 0,5 s; médio; Skia/D2D; disco (referência e falha) | relatório de um app (itens 2 e 3) |
| pointer_outside | 1 | o clique na lista do ComboBox interno não é "fora" | 0,3 s; barato | — |
| popover_open | 6 | Popover: o botão que abre fecha, `on_open`, animações, borda presa ao crescer, recursos em memória | 0,5 s; barato | item 12 |
| property_inspector | 5 | `PropertyInspector`: editor por tipo, `on_error`, filtro, releitura | 0,5 s; barato | 11/12 |
| push | 11 | `PushNotifications` com serviço falso, regras, toque, ações | 0,4 s; barato; **estado global** (fila de push do processo, `static SERIAL: Mutex`) ; disco temporário | auditoria dispositivos B4 |
| quasar_controls | 18 | Knob, SlideItem, Uploader, OptionGroup, ChatBubble, Parallax | 0,4 s; barato; disco temporário (1 arquivo) | — |
| questions | 8 | eventos que perguntam (Rust x remoto), fila de teclas, `char_map`, `ApplicationEvents`, tecla Voltar | 0,5 s; barato | item 3; 14/11 |
| radio | 3 | `Nfc` e `Bluetooth` com serviços falsos | 0,5 s; barato | — |
| recording | 4 | EventRecorder e Analytics, formato antigo, dado sensível mascarado | 0,5 s; barato; disco temporário (pastas) | segurança: senha não entra na gravação |
| recording_widgets | 9 | RecordButton, ScreenLayout, notify, LevelMeter, Label, MediaCard pelo mouse; medidor parado não pede quadros | 0,5 s; barato | — |
| recycled_row_flow | 2 | linha reciclada com `measure_items` num `FlowLayout` tem a altura nova | 0,5 s; barato | — |
| render_rgba | 4 | `Ui::render_rgba` igual ao pedaço do form inteiro (Skia, D2D), base64, `force_foreground` | 0,8 s; médio; Skia + D2D 640×400 | relatório de um app (itens 4 e 6) |

#### Achados

**INEFICIENTE: o custo é por executável, não por teste (o maior achado depois do `partial_paint`)**
- 51 dos 52 alvos levam de 0,3 a 0,8 s, seja qual for o número de testes: `pointer_outside` (1 teste, 42
  linhas) leva 0,3 s, e `lists_and_dates` (33 testes, 826 linhas) leva 0,5 s. Juntar os pequenos economiza esse
  custo fixo de cada execução e, principalmente, um link de `aylis-controls` com as dependências por arquivo
  (o link não está medido, mas cresce com o número de executáveis).
- `lib` (0 testes, 0,3 s): o `src` do `aylis-controls` não tem `#[cfg(test)]`, e mesmo assim o alvo
  compila, linka e roda um executável vazio. `[lib] test = false` no `Cargo.toml` do crate (com `doctest =
  false` se não houver doctests) tira o alvo. Confira antes que o `test-all` aceite um pacote sem o `lib`.

**INEFICIENTE: `partial_paint.rs` (54,6 s, 68% do escopo)**
- `compare_in` (partial_paint.rs:125-227) cria um controle de cada classe numa grade de até 8 × 13 = 104 e,
  para cada um, faz 4 passos (`hover`, `focus`, `slide`, `back`). Cada passo pinta **a janela inteira**
  (1280 × 960) e a parte. Isso roda 3 vezes: Skia (`:101`), Direct2D (`:106`, Windows) e Skia com texto core
  (`:116`). São ~3 × 416 pinturas inteiras de 1,2 Mpx, mais a comparação pixel a pixel.
- Em debug, o código Rust do próprio teste percorre os 1,2 Mpx várias vezes por passo:
  - `differences` chama `tones` pixel a pixel (`:81-98`);
  - o Painter do D2D converte RGBA ↔ u32 com `flat_map`/`collect` nos dois sentidos (`:38-43`).

  Provavelmente boa parte dos 54 s é isso, e não o Skia (que é C++ já otimizado). Ganho barato e sem perder o
  que o teste confere: em `differences`, sair na hora com `if a == b { return (0, None) }` (comparação de
  slices, que vira `memcmp` mesmo em debug), porque na maioria dos quadros as duas imagens são iguais. Também
  dá para limitar a comparação por tom às linhas com diferença. Medir antes e depois, como manda o CLAUDE.md.
- Os outros 15 testes (`:232` em diante) montam cada um o seu cenário com o `SkiaRenderer`. São cenários
  diferentes (camada, transição de aba, ScrollBox, Memo, VirtualList, zoom...) e não dá para juntar sem perder
  o motivo de cada um. Não há tempo por teste. Se os 3 `compare_in` dominarem, como é provável, o ganho está no
  item acima.
- A separação é proposital: é a guarda de desempenho do CLAUDE.md, que também lê
  `resources/fonts/inter/...` (o `test-inputs.json` declara isso). **Não propor tirar nem juntar.** O
  `register` da fonte em `:118-121` é global do processo, mais um motivo para o arquivo ficar sozinho.
- `the_cost_of_each_scroll_step_of_a_recycled_list` (`:1049`, `#[ignore = "medida"]`) é medição manual e não
  custa na bateria.

**REDUNDANTE (código auxiliar repetido entre arquivos)**
- `SkiaOffscreen`/`D2dOffscreen` são copiados, iguais, em icon_stroke_width.rs:8-32, render_rgba.rs:24-48 e
  paint.rs:327 (e paint.rs:285 tem um segundo `struct Skia` igual dentro do próprio arquivo, em
  `the_text_outline_surrounds_the_letters`). Fora do escopo, `editing_extras.rs` também tem. O trait `Painter`
  (Skia/D2D, pinta inteiro ou por parte) aparece em partial_paint.rs:16-45 e plain_text.rs:100-160.
- 14 dos 52 arquivos escrevem o próprio `impl Canvas for Probe` com 10 a 14 métodos vazios:
  industrial_controls, label_lines, lists_and_dates, media_controls_input, memo_long_line, menu_keyboard,
  modern, more_controls, notices_and_navigation, panel_hover, paint, quasar_controls e recording_widgets (2
  vezes). Em todo o diretório são 46 arquivos. O núcleo já tem `aylis_core::pages::RecordingCanvas`, com
  `Op::Text`/`FillRect`/`Image`..., e map_view, memo_hbar e memo_scroll já o usam.

  Ressalva: vários Probes medem o texto com uma regra fixa (8 px ou 0,55 da fonte por caractere), da qual as
  posições dos asserts dependem. A troca pede um `TextService` de medida fixa. Provável, mas não sem revisar os
  números de cada teste.
- Em `setup()`/`place()`/`key()`/`click()`/`log()`, quase todo arquivo tem a sua versão das mesmas 5 a 8
  funções (`setup` = `Ui::new` + `register` + `Form`). Num executável agrupado elas vão para um `mod common`.

**REDUNDANTE (o que se confere)**
- **base64**: image_sources.rs:19 `base64_goes_and_comes_back` (ida e volta, quebra de linha, inválido) e
  render_rgba.rs:136 `base64_matches_the_standard_alphabet` (vetores do RFC: `"Zg=="`, `"Zm9vYmFy"`) testam a
  mesma função pura `image::encode_base64` em dois executáveis. São complementares, mas deveriam ser um teste
  só, de preferência um `#[cfg(test)]` do módulo `image`, que é do `aylis-core`.
- **industrial.rs × industrial_controls.rs**: `commands_toggle_and_cycle` (industrial.rs:37) confere o
  `EmergencyStop` e o `SelectorSwitch` pelo `ui.click`. industrial_controls.rs:164
  (`selector_switch_click_goes_to_the_clicked_position`) e `:207` (`emergency_stop_click_only_latches`)
  conferem o mesmo pelo mouse, com mais detalhe. Sobra de próprio em industrial.rs: o `Pipe`
  (`a_pipe_follows_the_components_it_connects`) e a checagem da variante `ElectricalSymbol.relay`.
- **Componentes de mídia em 4 arquivos**:
  - `RecordButton`: recording_widgets.rs:58 (mouse) e media_controls_input.rs:186 (teclado);
  - `ScreenLayout`: recording_widgets.rs:77 (mouse, `locked`) e media_controls_input.rs:215 (teclado e
    propriedade);
  - `MediaCard`: recording_widgets.rs:171, media_controls_input.rs:198 e media_card_rename.rs (5 testes);
  - `SeekBar`: modern.rs:547 e media_controls_input.rs:131.

  Não chegam a ser cópias, porque cada um entra por um caminho diferente, mas estão espalhados e cada arquivo
  monta o seu Ui.
- **Navegação em 3 arquivos**:
  - `Joystick`: more_controls.rs:788 (arrasto e volta) e notices_and_navigation.rs:603 (x/y só leitura e
    teclado);
  - `DirectionPad`: modern.rs:264 (`direction_at`) e notices_and_navigation.rs:578;
  - `Breadcrumb`: modern.rs:239 ("navega ao soltar", auditoria B14) e notices_and_navigation.rs:468
    (`breadcrumb_keeps_current_visible_and_navigates_on_release`).

  O "ao soltar" do Breadcrumb é o mesmo caso nos dois, provavelmente redundante.
- **Dicas**: modern.rs:528 `hints_appear_after_a_pause` está quase contido em `:629`
  `hints_wait_for_the_mouse_to_rest_one_second`. O primeiro só acrescenta "o clique esconde" e o texto
  pintado. Dá para juntar num teste.
- **Datas e listas em 2 arquivos**:
  - more_controls.rs:140 `calendar_math`, `:154` `date_edit_typing_and_calendar_popup` e `:182`
    `time_edit_parses_and_steps` contra lists_and_dates.rs:257 (`day_parse_...`), `:233` e `:328`;
  - more_controls.rs:196 e `:216` (ListBox/TreeView) contra lists_and_dates.rs:429-522.

  São casos diferentes (o básico da fase 16 e os achados da auditoria), sem cópia, mas é o mesmo assunto em
  dois executáveis.
- **Caixa de mensagem e idioma**: more_controls.rs:521 `message_dlg_returns_the_button` confere os botões em
  português, e languages.rs:19 troca o idioma e confere os mesmos botões. Não é redundante, mas é um exemplo de
  teste que **depende** de o idioma estar em português. Por isso o `languages` precisa continuar isolado (veja
  abaixo).

**INÚTIL/FRACO**
- recording_widgets.rs:121 `level_meter_has_stereo_gradient_and_mute`: grava 4 propriedades lógicas, lê de
  volta e pinta num `NullCanvas`. Só confere o registro das propriedades e que não entra em pânico. O teste de
  cores de todos os controles e o `partial_paint` já pintam o `LevelMeter`. Fraco.
- O mesmo padrão de "pinta no `NullCanvas` e não confere nada" aparece no fim de `record_button_clicks_...`
  (`:74`, "desenha sem erro"), `screen_layout_toggles_...` (`:97`) e `media_card_selects_...` (`:193`). As
  partes de clique desses testes valem; a pintura no fim é só "não entrou em pânico".
- modern.rs:547 `level_meter_and_seek_bar` termina com `paint(&mut ui, f);` sem assert sobre o
  `LevelMeter.vertical` (`:563-565`). Só a metade do `SeekBar` e as funções puras conferem algo.
- icon_stroke_width.rs:60 `the_icon_stroke_width_property_is_registered_by_name_in_appearance`: confere o
  tipo, a categoria e o valor padrão de uma propriedade. É uma conferência de catálogo; o
  `cargo test -p aylis-remote --test catalog` e o teste de rótulos provavelmente já cobrem. Fraco, mas barato.
- modern.rs:568 `platform_themes_exist_and_every_control_paints_in_each_look`: a segunda metade cria 35
  painéis × 9 controles e só confere `p.paths > 0`. Pegaria um pânico, não um desenho errado. A primeira
  metade (33 temas, 19 famílias, cores) é útil, mas são números fixos (`assert_eq!(names.len(), 33)`) que
  quebram a cada tema novo, sem relação com o comportamento.

**INEFICIENTE (outros)**
- lists_and_dates.rs:522 `tree_view_key_cost_does_not_grow_with_the_tree`: **mede tempo** com `Instant`
  (`costs[1] < costs[0] * 20 + 20 ms`) em debug e monta uma árvore de 100 mil nós. A folga é grande, mas é um
  candidato a instabilidade com a máquina carregada (várias sessões). Uma conferência estrutural seria mais
  firme: quantos nós são visitados por tecla, como o `large_ui` faz com a área.
- notices_and_navigation.rs:115 `run()` pinta a cada 1/60 s simulado. A soma dos `run(...)` do arquivo é ~41 s
  simulados, ~2.500 pinturas (num canvas falso, por isso 0,5 s no total). Não é caro hoje. Onde o teste só quer
  "o prazo venceu", um `ui.advance(seconds)` seguido de uma pintura bastaria. Mas o comentário de `:261`
  ("times out without painting") mostra que pintar ou não faz parte do caso, então revisar teste a teste.
- pending.rs:97 `code_is_highlighted_by_language` e `:153` `the_other_project_languages_are_highlighted_too`
  testam o tokenizador `syntax` (função pura) num executável chamado "pending" junto com ListBox e fuso
  horário. Seriam `#[cfg(test)]` do módulo `syntax` no `src`, sem executável. O nome "pending" (pendências
  fechadas) não diz o que cobre.

**Separações propositais (confirmado no código)**
- `languages.rs:1-2`: "O idioma vale para o processo, por isso um teste só (num binário à parte)". Não juntar.
  `text_entry.rs:471-479` (outro escopo) também troca o idioma; os dois juntos num binário dariam corrida entre
  as threads.
- `push.rs:69-70`: a fila de push é do processo, e os testes do arquivo vão um por vez (`static SERIAL:
  Mutex<()>`). Num executável agrupado continua valendo, porque só os testes de push mexem na fila. Pode entrar
  num grupo, levando o `SERIAL` junto.
- `partial_paint` (guarda do CLAUDE.md, registra fonte global) e `large_ui` (`#[path = "../examples/large_ui.rs"]`,
  compila o exemplo como módulo; guarda do item 5). Ficam como estão.
- `plain_text` lê `tests/visual/*.png` e grava falhas em `CARGO_TARGET_TMPDIR`. Está declarado no
  `test-inputs.json` ("lê: crates/aylis-controls/tests/visual"). Pode ficar sozinho pela declaração de entrada,
  para o cache do `test-all` continuar fino.
- `map_view`: o cache de blocos é **da thread** (`two_maps_share_the_tile_cache_of_the_thread...`, `:76`) e o
  teste mexe no limite global dele (`set_tile_cache_limit`). Com `--test-threads=1`, o libtest roda tudo na
  mesma thread, e isso valeria também para módulos de outros arquivos no mesmo binário. Hoje só o `map_view`
  usa o `MapView`, então o risco é baixo, mas é estado compartilhado (provável).
- Nenhum arquivo do intervalo usa `harness = false`, `[[test]]` no `Cargo.toml`, `sleep`, rede de verdade,
  processo filho, janela, câmera ou áudio. Os "relógios" são todos simulados (`ui.set_time`/`advance`).

#### Agrupamentos propostos

Forma: `tests/<grupo>/main.rs` com `mod a; mod b; mod common;`, um `[[test]] name = "<grupo>" path =
"tests/<grupo>/main.rs"` por grupo, e os arquivos movidos como módulos com o mesmo nome. Cada teste mantém o
nome, a mensagem e o comentário. O alvo no `test-all` passa a ser `aylis-controls/<grupo>`, e os testes
continuam separados pelo libtest (uma falha não esconde a outra, porque cada `#[test]` segue independente). O
`test-inputs.json` precisa ser refeito por grupo: um grupo é `pure` só se todos os módulos forem `pure`.

1. **`input`: teclado, foco e eventos** (9 executáveis → 1). Entram keyboard, keyboard_capture, keyboard_only,
   interceptor, questions, modal_in, menu_keyboard, menu_items, origin_scope e pointer_outside (10 arquivos,
   51 testes).
   - Ganho: 9 links e ~4,5 s de execução (0,3 a 0,8 s cada na rodada de 19/12).
   - Risco: baixo. Nenhum usa estado global (conferido: sem `static`, `set_language` ou `env::set_var`).
     Achar uma falha pelo nome do alvo fica menos direto: passa a ser `input::menu_keyboard::...`.
2. **`text_editing`: Memo, texto e rótulos** (8 → 1). Entram memo_assist, memo_hbar, memo_long_line,
   memo_methods, memo_scroll, label_lines, recycled_row_flow e pending (as partes de Memo e ListBox;
   o realce de sintaxe vai para o `src`).
   - Ganho: 7 links e ~3,5 s.
   - Risco: baixo. O `plain_text` fica de fora pela referência em disco.
3. **`media`: controles de mídia e gravação** (6 → 1). Entram media_card_rename, media_controls_input,
   recording_widgets, outside_the_form, paint_rate e recording.
   - Junta os três lugares onde `RecordButton`, `ScreenLayout` e `MediaCard` são testados. Nessa hora dá para
     tirar o `level_meter_has_stereo_gradient_and_mute` fraco.
   - Ganho: 5 links e ~2,5 s.
   - Risco: `recording` usa pastas em `temp_dir` com o `process::id()` no nome. Os nomes são distintos
     (`aylis_recording_`, `aylis_analytics_`, `aylis_recording_lgpd_`), então continuam sem colisão no mesmo
     processo.
4. **`widgets`: componentes visuais diversos** (11 → 1). Entram modern, more_controls, notices_and_navigation,
   quasar_controls, industrial, industrial_controls, list_animations, lists_and_dates, popover_open,
   property_inspector e palette (cerca de 190 testes).
   - Junta num executável os pares redundantes apontados acima: Joystick, DirectionPad, Breadcrumb, datas,
     listas, industriais e dicas. Fica mais fácil fundir o que se repete.
   - Ganho: 10 links e ~5 s.
   - Risco: o `tree_view_key_cost_does_not_grow_with_the_tree` mede tempo, e com mais testes em paralelo no
     mesmo processo fica mais sujeito a ruído. Deixá-lo como estrutural (veja os Achados) ou mantê-lo em
     série. Executável maior também significa recompilar mais código de teste quando um módulo muda, mas o
     custo de compilar os testes é pequeno perto do link.
5. **`platform_services`: serviços falsos de plataforma** (7 → 1). Entram push, radio, orientation, map_view,
   path_lists, image_sources e panel_click/panel_hover/overscroll_axes (estes três, se não forem para o
   `widgets`).
   - Ganho: 6 a 9 links e ~3 a 4 s.
   - Riscos: `push` tem o `SERIAL` (vai junto; só os testes dele mexem na fila do processo). `map_view` tem o
     cache por thread: hoje só ele usa o `MapView`, mas vale um comentário no `main.rs`.
6. **`offscreen`: pixels de verdade (Skia/D2D)** (4 → 1). Entram icon_stroke_width, render_rgba,
   mobile_reports e paint, com um `common.rs` com `SkiaOffscreen`/`D2dOffscreen` (hoje copiados 3 vezes, e 2
   vezes dentro do paint.rs).
   - Ganho: 3 links e ~1,5 s, e o fim da cópia do código.
   - Risco: baixo. `paint` tem o `#[ignore]` de medição, que continua `#[ignore]`.
7. **Ficam sozinhos de propósito:** `partial_paint` (guarda e fonte global), `large_ui` (guarda; módulo do
   exemplo), `languages` (idioma do processo) e `plain_text` (lê as referências PNG; separado, mantém fino o
   cache do `test-all`).
8. **`lib`**: tirar o alvo vazio (`[lib] test = false`), ou receber nele os testes de funções puras
   (`syntax`, base64, `Day`) que hoje estão em executáveis.

O resultado no escopo vai de 53 alvos (52 + `lib`) para cerca de 10 (6 grupos + os 4 que ficam sozinhos).
São ~43 links a menos por mudança no `aylis-controls` e ~20 s de custo fixo de execução a menos (43 × ~0,5 s).
O tempo dos testes em si quase não muda, porque já é desprezível.

### Resumo desta parte

1. **`partial_paint` (54,6 s, 68% do escopo)**: manter, porque é guarda do CLAUDE.md. Provavelmente o grosso é
   o código de comparação em debug sobre 1,2 Mpx, umas 1.250 vezes (`differences`/`tones` e a conversão RGBA do
   D2D), e não o Skia. Uma saída rápida `a == b` antes da comparação por tom deve cortar boa parte, sem perder
   nada. Medir antes e depois.
2. **Custo fixo por executável**: 51 alvos de 0,3 a 0,8 s, independentemente de ter 1 ou 33 testes. Os 6
   agrupamentos propostos levam 46 executáveis a 6: ~40 links a menos e ~20 s de execução a menos.
3. **`lib` vazio** (0 testes, 0,3 s, um link): `[lib] test = false`, ou passar para ele os testes de funções
   puras (`syntax` do pending.rs, base64 de image_sources/render_rgba, `Day` de more_controls).
4. **Testes repetidos espalhados**:
   - base64 em 2 arquivos;
   - `EmergencyStop`/`SelectorSwitch` em industrial × industrial_controls;
   - `Breadcrumb` "ao soltar" em modern × notices_and_navigation;
   - as dicas, 2 testes no modern;
   - RecordButton/ScreenLayout/MediaCard em 3 a 4 arquivos.

   Juntar no mesmo grupo e fundir.
5. **Código auxiliar copiado**: `SkiaOffscreen`/`D2dOffscreen` (3 arquivos + 2 vezes no paint.rs), `Painter`
   (2), `impl Canvas for Probe` (14 no escopo, 46 no diretório) e os mesmos
   `setup`/`place`/`key`/`click`/`log`. Ir para um `mod common` por grupo, ou para o `RecordingCanvas` do
   núcleo quando a medida fixa de texto não importar. Testes fracos para tirar ou reforçar:
   `level_meter_has_stereo_gradient_and_mute`, as pinturas sem assert no `NullCanvas` e a metade "todo tema
   pinta" do `platform_themes_...`. O `tree_view_key_cost...` mede tempo em debug: trocar por uma conta
   estrutural.

## Levantamento dos testes: aylis-controls (render_settings → zoom) e as famílias de controles

Escopo: `crates/aylis-controls/tests/*.rs` de `render_settings.rs` a `zoom.rs` (53 arquivos), a pasta
`crates/aylis-controls/tests/visual/`, o `aylis-controls/lib` e os testes das famílias
(`-base`, `-charts`, `-industrial`, `-device`, `-editors`, `-system`: `tests/` e `#[cfg(test)]`).

Tempos: os reais da rodada de 19/12. Nada foi compilado nem rodado.

Leitura geral dos números: **os 53 alvos do escopo em `aylis-controls` somam 113,9 s, e só o
`span_monitors` leva 88,3 s (77 %)**. Os outros 52 ficam entre 0,3 s e 0,8 s cada (~25,6 s no total),
o que é basicamente o custo de subir o processo (os alvos de 0 teste também levam 0,3 s). Ali o ganho de
agrupar não está na execução, e sim na **compilação e no link**: cada arquivo é um executável que liga o
`aylis-controls` inteiro, o Skia e, no Windows, o Direct2D (custo de link e disco, não medido aqui).

---

### aylis-controls

| alvo | nº testes | o que cobre (1 linha) | custo | motivo |
|---|---|---|---|---|
| render_settings | 4 | `RenderSettings`, `frame_reuse_kb` e `blend_compositor` no projeto/form/execução | barato (0,5 s); estado global do processo (mutex próprio `GLOBALS`) | decisão de 14/11 |
| reveal | 2 | animação `trigger: appear` e `keyframes` | barato (0,5 s) | recurso |
| reveal_highlight | 4 | a luz do Reveal Highlight segue o mouse e repinta só perto | barato (0,5 s); pinta Skia e D2D | recurso |
| rich_editor | 9 | `RichEditor`: digitar, formatar, html, menu de tamanho | barato (0,4 s) | recurso; 1 regressão (menu fora do lugar) |
| rtl | 3 | interface espelhada: posições, pintura, entrada | barato (0,5 s) | recurso |
| scale | 5 | escala de um controle: layout, clique, pintura, aninhada | barato (0,5 s) | recurso |
| scroll_box | 6 | `on_scroll`, `scroll_to`, `visible_components`, `captures_wheel`, roda sobre desabilitado, rolar sem layout | barato (0,5 s) | recurso + defeitos (Landing no celular) |
| scroll_fractional_scale | 2 | rolagem por cópia com escala 2,625 sai igual à pintura inteira | barato (0,6 s); Skia 1260×1890, 8 passos | defeito de 22/11 (Android) |
| scroll_wheel | 6 | passo da roda, deslize, botão do meio | barato (0,5 s); tempo simulado | recurso |
| seekbar_labels | 1 | `SeekBar` com `show_labels` e o clique na barra encurtada | barato (0,5 s) | relatório de um app (21/11) |
| shapes | 7 | clique acerta a figura (círculo, estrela, linha, pizza, arco, polígono, rotação) | barato (0,5 s) | recurso |
| **span_monitors** | 6 | form em vários monitores: cada pedaço pinta igual ao recorte do form inteiro (todas as classes, Skia e D2D, escala 1 e 1,5), entrada, ComboBox, pixels físicos, abrir/fechar 20 vezes | **caro (88,3 s)**; ~104 controles × 3 passos × 2 escalas × 2 renderizadores, cada passo com uma pintura inteira de 1280×960 + os pedaços | recurso `span_monitors` + o print de um app |
| style_padding | 1 | `padding` do estilo do contêiner no tema | barato (0,3 s) | recurso |
| swipe | 7 | `on_swipe`, TabControl/Carousel/Drawer, pinça no Image, `swipe_actions`, `captures_gesture` | barato (0,5 s) | decisões de 14/11; relatório de um app (15/11) |
| system_bars | 4 | `SystemBars`: pedido ao `Ui`, faixas pintadas (iOS, Android 15, aparelho simulado) | barato (0,5 s) | decisão de 14/11 |
| system_call | 6 | `SystemCall` com serviço falso: métodos, eventos (também com o app fechado), push | barato (0,5 s); estado do processo (mutex `SERIAL`) | recurso |
| system_events | 15 | suspender, ocioso, não perturbe, rede, tema, movimento reduzido, permissões, arquivos, IME, zoom | barato (0,5 s) | recurso + 1 defeito (troca entre dois temas escuros) |
| system_integration | 5 | `Notification`, piscar a janela, botões do `Taskbar`, `send_to_first_instance` | barato (0,5 s) | recurso |
| tab_pages | 2 | TabControl sem a barra; teclas das abas | barato (0,4 s) | recurso |
| tab_strip | 6 | TabStrip: texto/API, cliques, arrastar, larguras ao fechar, "+" | barato (0,5 s) | recurso ("como no Chrome/Edge") |
| tab_strip_drag | 6 | aba arrastada para outra faixa/janela, vira janela, Esc, `on_tab_drop` | barato (0,5 s) | recurso |
| tab_strip_list_menu | 6 | `show_list`, `tab_menu`, `close_tabs`, aba fixa | barato (0,5 s) | recurso |
| tab_strip_options | 4 | estilo `TabStrip.tab`, `hover_preview`, `hit_tabs_only`, `receive_drag` | barato (0,5 s) | recurso |
| <app> | 4 | arquivo solto em zona escondida, filtro do drop, atalhos do PopupMenu, padding do Label | barato (0,5 s) | relatório de um app (11/11), F01/F02/F04/J01/C05 |
| <app>_controles | 15 | lote 3 do mesmo relatório: grupo de botões, auto_size, menus, combo, colar, tray, dica, data/hora, Popover, tradução | barato (0,5 s) | C02…C36, O02 |
| <app>_followup | 3 | `on_resize` que assenta antes do quadro, área cliente, rodapé do MessageDialog | barato (0,5 s) | L02, J11, L15 |
| <app>_janelas | 6 | timer `one_shot`, Enter/Esc, `close_action = free`, FrameTimer, `tag_string`, texto do atalho | barato (0,4 s) | P05…P10, J13…J23, L13 |
| <app>_layout | 8 | `gap`, FlowLayout, baseline, GridLayout, calha do ScrollBox, form `auto_size`, medidas | barato (0,5 s) | L01…L12, G12, T02…T05 |
| <app>_rendering | 7 | opacidade do fill e do contêiner (inteira e por parte), quadro do `.ico`, abas laterais, `gap` 0 | barato (0,6 s); pixels Skia+D2D; lê o `.ico` da IDE | C08, C17, C24, C38, C41 |
| tabs_and_navigation | 24 | teclado e leitor de tela de TabStrip, TabControl, Drawer, BottomNavigation, Rail, AppBar, Sheets, Carousel | barato (0,5 s) | auditoria de 10/12 (B6…B28, D1…D3) |
| text | 5 | `spellcheck`/`autocomplete` com `WordList`, seleção por propriedade | barato (0,5 s) | recurso |
| text_entry | 31 | lote texto-entrada: emoji/clusters, máscara, NumberBox, UpDown, Otp, Hotkey, Combo, ChatView, AnimatedText | barato (0,5 s); **muda o idioma global** (`messages::set_language`) | auditoria de 10/12 ("cada teste falha sem a correção") |
| text_field_features | 21 | sugestões por gatilho, realces pelo tema, cores/linhas do Memo, colar, BlockEditor | barato (0,5 s) | recurso + pedido de 17/12 |
| text_grid | 0 (2 ignorados) | medição: grade de 256/1000/10 mil textos, Skia e D2D | 0,6 s só para subir o processo; **nenhum teste roda** | medição de 26/11 e 08/12 |
| text_menu | 7 | menu de texto (botão direito, toque longo), alças | barato (0,5 s) | recurso |
| text_menu_position | 1 | menu de texto abre no ponto do clique (campo longe do canto, em Frame) | barato (0,5 s) | regressão |
| text_metrics | 1 (só Windows) | Skia × DirectWrite medem a Inter quase igual | barato (0,5 s); lê a fonte; **registra fonte global** | item 10 |
| text_modes | 5 | modos `layout`/`core`/`native`: medidas e letras iguais nos renderizadores | barato (0,8 s); lê a fonte; registra fonte e muda o modo | item 10 |
| titlebar | 6 | botões viram `WindowCommand`, cantos, `topmost`, maximizar, ícone | barato (0,5 s) | recurso + relatório de um app (13/11) |
| transitions | 5 | aba desliza, forms empilhados, camadas saem do renderizador, `layer_cache`/`auto_layers` | barato (0,3 s); **muda estado global sem trava** (`image_cache::set_auto_layers`) | recurso |
| tray | 8 | TrayIcon: spec, cliques, menu pelo tema, selo suavizado, balão | barato (0,3 s) | recurso |
| tree_icons | 2 | ícone no nó da TreeView sem desalinhar o texto, `item_rect` | barato (0,4 s) | pedido de um app (17/11) |
| typed_access | 1 | `aylis_core::handles`: data, hora, listas tipadas | barato (0,5 s) | acesso tipado |
| url_scheme | 5 | `UrlScheme` com plataforma falsa: prefixo, registro, `register_mode` | barato (0,5 s) | recurso |
| value_editors_input | 5 | AngleDial, ShadowEditor, EasingEditor, TimingEditor: teclado, mouse, demonstração | barato (0,5 s) | auditoria de 10/12 |
| view_change | 1 | `on_view_change` do form | barato (0,5 s) | decisão de 21/11 |
| virtual_list | 7 | VirtualList: um milhão de itens, `on_load_more`, bindings, alturas, grade, `reveal` | barato (0,4 s) | recurso + relatório de um app (13/11) |
| virtual_list_chat | 22 | chat: âncora no fim, inserir no começo, medir pelo conteúdo, auto_size, um milhão de itens | barato (0,7 s); **2 testes medem tempo** (razão mil × milhão) | recurso + itens de um app |
| virtual_list_selection | 6 | seleção, teclado, modelos, barra, `ListHeader` | barato (0,5 s) | relatório de um app (22/11) |
| vuetify | 16 | equivalentes do Vuetify: layouts, máscara, chips, paginação, ColorEdit, calendário, snackbar | barato (0,5 s) | recurso |
| window_settings | 6 | `WindowSettings`, form principal sem dono, troca de dono, form que vira aba | barato (0,4 s) | pedido do autor (16/11) + relatado por um app |
| window_shape | 7 | `window_shape`, raios, transparência, contorno `path` (pixels Skia/D2D) | barato (0,5 s) | recurso |
| zoom | 1 | zoom do app × do form, limites | barato (0,5 s) | recurso |
| lib | 0 | — (o `src/lib.rs` não tem `#[cfg(test)]` nem exemplo de doc) | 0,3 s só para subir o processo | — |

`tests/visual/`: duas referências (`plain_memo-d2d-windows.png`, `plain_memo-skia-windows.png`), lidas pelo
`plain_text.rs` (fora da minha faixa, declarado no `test-inputs.json`).

#### Achados

1. **INEFICIENTE (o maior do escopo): `span_monitors.rs:212-222` (88,3 s).** O `compare` monta a grade com
   um controle de cada classe (`screen`, linha 88: até 8×13 = 104 controles) e, para cada controle, faz 3
   passos (`["hover", "slide", "back"]`, linha 156). Em cada passo pinta o form inteiro de 1280×960
   (`let full = paint_full(&mut ui);`, linha 168) e depois os pedaços. Isso roda 2 vezes por renderizador
   (`"Skia", 1.0` e `"Skia", 1.5`; `"Direct2D", 1.0` e `1.5`). Dá umas 1.250 pinturas inteiras, mais os
   pedaços. É a mesma grade e a mesma máquina do `partial_paint` (W, H e CELL iguais: "Como no
   `partial_paint`", linha 16), que já confere "por parte = inteira" para todas as classes. O que só este
   teste confere é a **divisa entre os monitores** (o deslocamento do pedaço). Propostas, da maior economia
   para a menor:
   - comparar só os controles cuja célula (ou a célula deslocada pelo "slide" de 15×10) cruza uma divisa
     (x = 500, y = 400). Os outros caem inteiros num pedaço, e o `partial_paint` já cobre esse caso. Pela
     grade de 150×70, devem sobrar umas 2 colunas e 1 linha (provável: 70 a 85 % a menos);
   - ficar só com a escala 1,5 (a quebrada, a mais difícil) e deixar a 1,0 só para o D2D, ou o contrário
     (metade do tempo por renderizador);
   - ou deixar a grade completa como `#[ignore]` e rodar no `--all` antes da release, com um caso pequeno
     (3 ou 4 classes sobre a divisa) na bateria.

   Risco: o comentário da linha 26 diz que o Skia corta um arco "até 32 px" da divisa, e o Manometer a 150 %
   chega a 49 tons. Esses casos ficam justamente sobre a divisa e continuam no filtro. O que sai é o
   controle que não toca a divisa, que o `partial_paint` já testa.
2. **REDUNDANTE (código): `span_monitors.rs:21-80`, `scroll_fractional_scale.rs:14,44-56` e
   `partial_paint.rs:9-96`.** Os três repetem o trait `Painter`, `differences`, `tones`, `TOLERANCE` e a
   grade. Um `tests/common/pixels.rs` (ou os três como módulos de um executável `tests/paint/main.rs`) tira
   a cópia.
3. **INÚTIL: `text_grid.rs:119-150`.** Os dois testes são `#[ignore]` e servem de medição: o alvo compila,
   liga e sobe (0,6 s) para rodar 0 teste. As asserções ficam no `report` e só valem com `--ignored`.
   Melhor como exemplo ou como `aylis-tool bench`, ou declarado `"ignored"` no `test-inputs.json` (hoje
   está "sem declaração" e roda sempre).
4. **INÚTIL: `text_modes.rs:112-127` `save_the_modes_for_a_look`.** Sem `AYLIS_TEXT_MODES` volta na hora
   (`let Some(dir) = ... else { return };`), não tem asserção e é ferramenta, não teste. Passaria a um
   exemplo, ou a `#[ignore]` com motivo.
5. **FRACO:**
   - `text_modes.rs:101-110`: só `assert!(png.is_some())`. Confere que não quebra, não o desenho.
   - `text_entry.rs:458-467` `otp_length_shrink_and_on_complete`: o nome promete o `on_complete`, mas só há
     `println!(... on_complete {:?}, done.borrow())` e `assert!(... count() <= 4)`. O evento não é
     conferido.
   - `text_entry.rs:470-482`: a asserção é só negativa (`!any(t == "Vazio" ...)`).
   - Pela contagem de `assert`, vários testes de 1 asserção (ex.: `tab_strip_list_menu.rs:100`,
     `<app>_janelas.rs:64`, `window_shape.rs:95`) são fracos só na aparência: a única asserção
     compara a lista inteira e basta.
6. **REDUNDANTE (parcial):**
   - `zoom.rs:8` × `system_events.rs:259` `zoom_limits_and_on_zoom_change`: os dois conferem os limites e o
     aviso de zoom. O `zoom.rs` acrescenta o zoom do form que multiplica o do app; vira um teste do
     `system_events`.
   - `<app>_layout.rs:100` `scroll_box_gutter_is_optional` caberia no `scroll_box.rs`.
   - `tab_pages.rs:36` × `tabs_and_navigation.rs:242` (setas/Ctrl+Tab do TabControl) e `:122` (Ctrl+Tab
     dentro da página do TabStrip): sobreposição parcial, cada um com um caso próprio (`show_tabs = false`).
   - `tabs_and_navigation.rs:156` (Esc no arrasto local) × `tab_strip_drag.rs:187` (Esc no arrasto entre
     janelas): caminhos diferentes, **não** redundantes.
7. **Estado global (risco de instabilidade, e o que impede juntar):**
   - `transitions.rs:199-204`: `image_cache::set_auto_layers(false)` sem trava, enquanto
     `the_transition_layers_leave_the_renderer_when_it_ends` (linha 175), no mesmo executável e em paralelo,
     cobra `layers.built >= 2`. É uma corrida possível já hoje. Se o `run_tab_transition` entrar em pânico,
     o global fica `false`. O `render_settings.rs` mexe no mesmo global, mas com `GLOBALS` (linha 11, de
     propósito: "um de cada vez"). Juntar os dois num executável pede a mesma trava.
   - `text_entry.rs:471,479`: `messages::set_language("en")` e depois `"pt"`, sem trava. Os outros 30 testes
     do arquivo rodam em paralelo e podem ver o inglês (provável que nenhum confira texto traduzido hoje; o
     risco cresce se o arquivo entrar num executável maior).
   - `system_call.rs:75-76`: `SERIAL` de propósito ("Os eventos guardados ... são do processo").
   - `text_metrics.rs:29` e `text_modes.rs:18`: `fonts::register` da Inter fica no processo, e todo teste do
     mesmo executável passa a medir com ela. É motivo para deixar os dois fora de um grupo com testes de
     medida.
8. **Medem tempo:**
   - `virtual_list_chat.rs:385-437`: `Instant` com a razão `big < small * 4.0 + 0.0005`. É mais robusto que
     um limite absoluto, mas fica sujeito à máquina carregada (várias sessões).
   - O `text_entry.rs:608` mostra o caminho estável: conta (`probe.measured < 200`). Os dois do
     `virtual_list_chat` podem contar as linhas ligadas/medidas por passo em vez de cronometrar (provável
     que o `VirtualList` precise expor um contador).
9. **Sem declaração no `test-inputs.json` (rodam sempre, sem cache), mesmo sendo puros:**
   `scroll_fractional_scale`, `style_padding`, `system_call`, `system_events`, `system_integration`,
   `tab_strip_list_menu`, `tab_strip_options`, `tabs_and_navigation`, `text_entry`, `text_field_features`,
   `text_menu_position`, `value_editors_input`, `virtual_list_chat` (este mede tempo; o `"always"` pode ser
   de propósito, mas falta dizer), e `text_grid` (→ `"ignored"`). São 14 alvos e uns 7 s por rodada.
10. **`tests/visual/`:** só existem referências `-windows`. No Linux e no macOS o `plain_text` grava a
    imagem e passa ("Sem a referência ... grava a imagem e passa", `plain_text.rs:6`), ou seja, fora do
    Windows não confere nada.
11. **Nome de app no código:** os 6 arquivos `<app>*` têm o nome do app que relatou no nome e no `//!`.
    Os comentários de `span_monitors.rs:293`, `swipe.rs:242`, `titlebar.rs:76` e `virtual_list.rs:186`
    também citam apps pelo nome (e `node_graph_grid.rs:1` nas charts). A regra do projeto é "relatado por um
    app"; o agrupamento abaixo é a hora de renomear (ex.: `tests/reported/`).
12. **Executável vazio:** `aylis-controls/lib` tem 0 teste e nenhum bloco de doc com código
    (`grep '```'` dá 0). Com `[lib] test = false, doctest = false` no `Cargo.toml`, some um alvo.

#### Agrupamentos propostos

Formato: `tests/<grupo>/main.rs` com `mod a; mod b;`. Cada arquivo atual vira um módulo sem mudar o texto, e
os ajudantes repetidos (`setup`, `key`, `click`, `paint`, `window`, `titles`, `at`: veja a lista de funções
de cada arquivo) vão para um `common.rs` do grupo. Ganho de execução pequeno (cada alvo hoje é ~0,5 s de
partida); **o ganho real é de link e disco**: menos executáveis ligando o crate inteiro com Skia e D2D.

| grupo | entram | executáveis | testes | risco |
|---|---|---|---|---|
| `tests/reported/` (renomeia os do relatório) | <app>, _controles, _followup, _janelas, _layout, _rendering | 6 → 1 | 43 | nenhum estado global visto; o `_rendering` lê o `.ico` (a declaração do grupo passa a ser essa) |
| `tests/tab_strip/` | tab_strip, tab_strip_drag, tab_strip_list_menu, tab_strip_options, tab_pages, tabs_and_navigation | 6 → 1 | 48 | nenhum global; helpers `window`/`titles`/`at` repetidos em 4 arquivos |
| `tests/text_fields/` | text, text_field_features, text_menu, text_menu_position, rich_editor, (text_entry) | 6 → 1 | 74 | o `text_entry` muda o idioma global: entra só com uma trava no `set_language` (ou com o teste dele movido para um executável próprio) |
| `tests/scrolling/` | scroll_box, scroll_wheel, swipe, virtual_list, virtual_list_chat, virtual_list_selection | 6 → 1 | 54 | os 2 testes de tempo do `virtual_list_chat` ficam mais ruidosos com 50 testes em paralelo: trocar por contagem antes, ou marcar `#[ignore]` |
| `tests/system/` | system_bars, system_call, system_events, system_integration, url_scheme, tray, titlebar, window_settings, window_shape, view_change, zoom (como teste do `system_events`), render_settings | 12 → 1 | 72 | `system_call` e `render_settings` já têm trava própria (seguem valendo dentro do módulo); o `window_shape` pinta pixels |
| `tests/layout_paint/` | reveal, reveal_highlight, rtl, scale, shapes, style_padding, seekbar_labels, tree_icons, typed_access, value_editors_input, vuetify, transitions | 12 → 1 | 59 | `transitions` só entra com a trava de `auto_layers` (achado 7); sem ela, fica sozinho |
| `tests/paint/` (com o `partial_paint`, fora da faixa) | scroll_fractional_scale, span_monitors (já reduzido) | 2 (+1) → 1 | 8 (+N) | junta os pintores e o `differences`; a falha de um não esconde a do outro (cada `#[test]` segue separado) |
| `tests/text_engine/` | text_metrics, text_modes (text_grid vira exemplo) | 3 → 1 | 6 | registram a Inter no processo, por isso ficam sozinhos |

Total da faixa: 53 executáveis → ~8 (mais `aylis-controls/lib` desligado). Execução: de ~25,6 s (fora o
`span_monitors`) para uns 4 a 6 s (provável, pela partida de ~0,5 s por alvo). Com o `span_monitors`
filtrado pela divisa, de 88 s para algo em torno de 15 a 25 s (provável).

---

### Famílias (`aylis-controls-base`, `-charts`, `-industrial`, `-device`, `-editors`, `-system`)

| alvo | nº testes | o que cobre (1 linha) | custo | motivo |
|---|---|---|---|---|
| aylis-controls-base/lib | 82 | Memo/editor/realce/textmate/plist/regex, combo, imagem, cores, busca, `wheel_glide`, buffer de texto | barato (0,8 s); **1 teste mede tempo** e faz o alvo inteiro ser `always` | testes de unidade |
| aylis-controls-base/popover_follow | 6 | Popover fechado não volta na passada de layout; acompanha a âncora | barato (0,3 s) | defeito |
| aylis-controls-base/reported_defects | 10 | defeitos vistos em apps (duplo clique na TreeView, menu da bandeja, `icon_in_arrow`, VirtualList, Edit, Label, Timer em modal, minimap) | barato (0,4 s) | defeitos relatados |
| aylis-controls-base/taskbar_icons | 1 | ícones do `Taskbar` vindos dos assets | barato (0,3 s) | recurso |
| aylis-controls-charts/lib | 5 | `chart.rs` e `cartesian.rs` (inclui a comparação de pixels lento × rápido no Skia) | barato (1,4 s) | unidade |
| aylis-controls-charts/chart_paint | 2 | `border_color` que apagava a grade; coluna empilhada arredondada | barato (0,3 s) | 2 defeitos |
| aylis-controls-charts/chart_sync | 6 | `border_width`, `padding`, `highlight_index`, `on_hover`, `ChartSync` | barato (0,3 s) | recurso |
| aylis-controls-charts/huge_series | 8 (+3 ignorados) | gráfico com milhões de pontos; as medições `#[ignore]` gravam em `medicoes/` | barato (0,9 s) | medição de 26/11 |
| aylis-controls-charts/node_graph_grid | 1 (+1 ignorado) | custo da grade de pontos do NodeGraph quase constante | barato (0,5 s); mede tempo (`Instant`) no teste que roda | pedido de um app (29/11) |
| aylis-controls-charts/node_graph_registry | 4 | NodeGraph pelo registro (`nodes`, `cables`, `zones`, `invoke`) | barato (0,3 s) | protocolo e outras linguagens |
| aylis-controls-device/lib | 3 | `actions.rs`, `sensors.rs` | barato (0,3 s) | unidade |
| aylis-controls-editors/lib | 2 | `animated_text.rs` | barato (0,3 s) | unidade |
| aylis-controls-industrial/lib | 0 | — | 0,3 s só para subir o processo | — |
| aylis-controls-system/lib | 0 | — | 0,3 s; **sem declaração** | — |
| aylis-controls-system/disk_space | 1 | `ApplicationEvents.disk_space` pelo nome e pela função | barato (0,3 s); lê o `temp_dir` | recurso |
| aylis-controls-system/folder_watcher | 6 (5 com a feature) | rajada de mudanças num `on_change` só, desligado, recursivo, renomear | 2,1 s; disco temporário; **espera fixa** de 700 ms ×4 e 500 ms ×2 | recurso |

#### Achados

1. **INEFICIENTE (cache): `aylis-controls-base/lib` é `always` por causa de 1 asserção de tempo.**
   O `test-inputs.json` diz `"always": "textmate.rs: uma tecla < 50 ms"`, e a asserção está em
   `textmate.rs:1269` (`assert!(small < Duration::from_millis(50), ...)`). Por ela, os 82 testes do lib nunca
   saem do cache. Trocar a medida por uma contagem das linhas refeitas pelo `LineCache` (o teste já confere
   que "refaz só até o estado casar"; provável que baste expor um contador) deixa o alvo `"pure"`. O ganho
   por rodada é pequeno (0,8 s), mas a medida também fica estável com a máquina carregada.
2. **Sem declaração (rodam sempre):** `popover_follow`, `reported_defects`, `taskbar_icons`, `chart_paint`,
   `chart_sync`, `node_graph_grid`, `node_graph_registry`, `disk_space`, `folder_watcher` e
   `aylis-controls-system/lib`. Os quatro primeiros das charts e os da base são puros (nenhum `fs`, `env!` ou
   `Instant` fora do `node_graph_grid`). `folder_watcher` e `disk_space` mexem no disco temporário (fora do
   repositório) e deveriam ser `"always"` **com o motivo escrito**. `node_graph_grid` mede tempo
   (`Instant`, linha 74) no teste que roda: `"always"` com motivo, ou o teste vira contagem de desenhos (o
   próprio cabeçalho fala em "um desenho por ponto").
3. **Espera fixa: `folder_watcher.rs:72,96,107,116,128,149`.** `pump(&mut ui, Duration::from_millis(700),
   || false)` só termina pelo prazo: é a conferência de que "nada mais chegou" e é por isso que o alvo leva
   2,1 s. É uma espera negativa e não há condição para esperar. Dá para baixar o prazo para logo depois do
   intervalo de agrupamento do watcher (se ele for ~200 ms, provável ~300 ms), mas há risco de
   instabilidade com a máquina carregada. É separado de propósito: fica num executável próprio.
4. **Executáveis vazios:** `aylis-controls-industrial/lib` e `aylis-controls-system/lib` têm 0 teste. Com
   `[lib] test = false` (e `doctest = false` se não houver exemplo de doc), saem 2 alvos.
5. **Nome de app no comentário:** `node_graph_grid.rs:1`.

#### Agrupamentos propostos

- `aylis-controls-base/tests/defects/main.rs`: `popover_follow`, `reported_defects`, `taskbar_icons`
  (3 → 1, 17 testes). Nenhum estado global visto. Ganho: 2 executáveis da base a menos (link do crate da
  base com o núcleo).
- `aylis-controls-charts/tests/chart/main.rs`: `chart_paint`, `chart_sync`, `node_graph_registry`
  (3 → 1, 12 testes). `huge_series` e `node_graph_grid` (medições, `#[ignore]` e gravam em `medicoes/`)
  ficam fora, porque a medição pede o processo só para ela.
- `aylis-controls-system`: `disk_space` cabe como módulo do `folder_watcher` (os dois usam o disco
  temporário), 2 → 1. O risco é o `folder_watcher` com a feature: a pasta é única por tag, pid e carimbo
  (linha 18), então não colide.

---

### Resumo desta parte

1. **`span_monitors` = 88,3 s dos 113,9 s da faixa.** Filtrar a grade de todas as classes para os controles
   que cruzam a divisa dos monitores (o resto já está no `partial_paint`) e/ou usar uma escala só por
   renderizador: provável de 88 s para 15 a 25 s, sem perder o motivo (a divisa). Junto, juntar a máquina de
   pixels com `partial_paint` e `scroll_fractional_scale`.
2. **53 executáveis → ~8 na faixa** (`reported`, `tab_strip`, `text_fields`, `scrolling`, `system`,
   `layout_paint`, `paint`, `text_engine`), mais 4 → 2 nas famílias. O ganho é de compilação e link (cada
   um liga o `aylis-controls` com Skia e D2D); a execução cai de ~25 s para uns 5 s (provável).
3. **24 alvos sem declaração no `test-inputs.json`** (14 na faixa e 10 nas famílias) rodam em toda bateria,
   embora a maioria seja pura. Declarar `"pure"`, `"ignored"` (`text_grid`) ou `"always"` com motivo
   (`folder_watcher`, `disk_space`, `node_graph_grid`, `virtual_list_chat`) dá ~12 s por rodada sem mudança
   no código.
4. **Asserções de tempo trocáveis por contagem:** `textmate.rs:1269` (faz os 82 testes do base/lib rodarem
   sempre), `virtual_list_chat.rs:385-437` e `node_graph_grid.rs:74`. O `text_entry.rs:608` (conta as
   medidas) é o modelo.
5. **Estado global sem trava, que já é risco e bloqueia juntar:** `transitions.rs:199`
   (`set_auto_layers`, o mesmo global do `render_settings`, que tem trava) e `text_entry.rs:471`
   (`set_language`). Corrigir antes de agrupar. Também: 3 executáveis de 0 teste (`aylis-controls/lib`,
   `-industrial/lib`, `-system/lib`) a desligar, `text_grid` (0 teste rodando) e `save_the_modes_for_a_look`
   (sem asserção) a virar exemplo ou medição, e `otp_length_shrink_and_on_complete` que não confere o evento
   do nome.

## Levantamento dos testes: núcleo, dados, protocolo e host

Escopo: `aylis-core`, `aylis-json`, `aylis-data`, `aylis-dbcontrols`, `aylis-remote`, `aylis-host`,
`aylis-capi`, `aylis-devlink`, `aylis-platform-console` e `aylis-platform-winit`.
Só leitura. Os tempos vêm da rodada de 19/12 (segundos por alvo, com o início do
processo). Eles não incluem compilação nem link: o custo de compilar e linkar cada executável é
estimado à parte.

Observação geral: o `test-all` roda os alvos de um pacote **um depois do outro**. A soma do
`aylis-host` é cerca de 75 s (20+12+11+10+10+5+2+1,5+1,4+1+0,9+0,5+0,3), provavelmente o caminho
mais longo desta parte. Os outros pacotes são de alvos baratos (0,3 a 0,9 s cada), e quase todo o
custo deles vem do número de executáveis: link, disco e início do processo.

---

### aylis-host

| alvo | nº testes | o que cobre | custo (19/12) | motivo |
|---|---|---|---|---|
| api_languages | 7 (+1 ignorado) | Uma API de serviço por linguagem: cria o projeto, gera e compila os esqueletos (respondem 501), põe o código do teste, gera de novo, compila de novo e confere rotas, tipos, upload de 1,3 MB, banco/transação, JWT/API key, ApiTable, ApiTask, WebSocket e SSE | 19,8 s; caro: processo, compila projeto (2× por linguagem), rede/porta, disco temporário, mede tempo (20 pedidos < 3 s) | Ponta a ponta das APIs em cada linguagem; o `published_api` é `#[ignore = "compila o Aylis otimizado"]` |
| api_clients | 7 (+1 ignorado) | O cliente gerado por linguagem contra o servidor do `examples/Anexos` (relançado como subprocesso do próprio teste) e contra uma API de eco; o `big_replies_cross_the_bridge` repete o Python pela ponte | 11,7 s; caro: processo (host + servidor Anexos por teste), compila projeto, rede/porta, disco temporário | O cliente gerado; o `serve` é `#[ignore]` de propósito (é o servidor que os outros abrem) |
| language_projects | 11 | Projeto da IDE por linguagem: `on_show` com handler, gerar de novo mantém o corpo, compila e roda pelo host. Os `*_subfolder` repetem com o form numa subpasta e um fonte do formato antigo movido | 11,4 s; caro: compila projeto (2× por linguagem; o Go 1×), processo, disco temporário | Geração e compilação por linguagem; a subpasta veio de um pedido (form em `forms/painel/`) |
| bridge | 8 | `--bridge` com o demo TS no Bun; o roteiro de sessões (2 telas, exceção, handler lento, broadcast) em Python, TS, Go, C#, Java, C++ e Pascal | 9,9 s; caro: processo, compila o backend de teste, rede/porta, **sleep fixo de 800 ms** por linguagem, mede tempo (< 2 s) | Ponte e sessões |
| kind_projects | 15 | Console e serviço em 7 linguagens (cria, gera, preenche handler, compila, roda); a biblioteca recusada fora do Rust | 9,5 s; caro: compila projeto (2× por linguagem: console e serviço), processo, poll de 100 ms | Tipos de projeto nas outras linguagens |
| wss | 1 | Host `--connect wss://` com certificado gerado (rcgen), mais a recusa sem a autoridade | 4,7 s; médio: processo (2 hosts), rede/porta, disco temporário | Segurança do transporte |
| languages | 6 | Os demos de `clients/` (TS em Node e Bun, Java, Go, C#, C++, Pascal) pelo `--selftest` | 2,0 s; caro quando as ferramentas existem: compila cliente, processo | Itens 3 e 16 (on_close_query, ajudante do delta) |
| websocket | 2 | Host `--connect ws://` num backend de teste; `--listen` recusado | 1,5 s; médio: processo, porta | Segurança: a tela conecta, nunca o contrário |
| system_setup | 1 | Formatos da região chegam ao NumberBox; o FolderWatcher avisa o backend | 1,4 s; médio: processo, porta, disco temporário, notify | `always` pela região e pelo notify |
| python_backend | 3 | Backend Python de cadastro com SQLite; envio de outras threads; `on_create` de DataModule de início | 1,0 s; médio: processo (python), disco temporário | Itens do protocolo (delta, before_post) |
| debug_languages | 0 (6 ignorados) | Depurar cada linguagem na IDE (DAP) | 0,9 s (só compila e lista); janela, depuradores | `#[ignore]`: abre janela e precisa dos depuradores |
| bin:aylis-host | 4 | Unitários: vagas da ponte por IP, wss aceito, Origin recusada, mensagem enorme fecha | 0,5 s; barato: porta | Segurança/limites do protocolo |
| class_features | 1 | Lê os `Cargo.toml` e confere que toda classe de desktop tem a feature no host | 0,3 s; barato (texto) | Classe que existe e não liga no host |

#### Achados

1. **Linguagens provavelmente puladas em silêncio (a verificar antes de qualquer outra coisa).**
   `languages` levou 2,0 s com 6 testes "ok". Só o `dotnet build clients/csharp`
   (`languages.rs:107`) costuma levar mais do que isso, e o C++ por `cl`, Java e Pascal somam
   mais. Do mesmo jeito, `api_languages` com 14 compilações em 19,8 s e `kind_projects` com 14 em
   9,5 s. Cada teste faz `return eprintln!("... pulado")` quando não acha a ferramenta
   (`languages.rs:86`, `:96`, `:105`, `:133`, `:141`; `language_projects.rs:206-208`;
   `kind_projects.rs:77-82`; `api_languages.rs:372-376`; `api_clients.rs:130-135`;
   `bridge.rs:11-13`, `:156-157`, `:165-166`, `:188`...) e conta como **passou**. Provável: no
   ambiente do `test-all` (o processo do Claude, com o PATH e o `%USERPROFILE%\.aylis\tools.json`
   dele) parte das ferramentas não foi achada. Duas consequências: (a) os tempos de 19/12
   subestimam o custo real desses alvos; (b) eles podem estar sem conferir nada nas linguagens.
   Sugestão: o `test-all` (ou um `AYLIS_TEST_LANGUAGES=required`) transformar "pulado" em falha, ou
   ao menos contar os pulados no `medicoes/testes.json`.

2. **INEFICIENTE: a mesma biblioteca cliente é compilada até ~9 vezes por linguagem num `test-all`.**
   Por linguagem compilada:
   - `languages` compila 1×: o demo, `languages.rs:89/98/107/121/153`;
   - `bridge` 1×: o backend de sessões, de novo com `clients/java`, `clients/go`, `clients/pascal`;
     `bridge.rs:190/201/217/239/282`;
   - `language_projects` 2×: `*_project` e `*_subfolder`; `language_projects.rs:263`;
   - `kind_projects` 2×: console e serviço; `kind_projects.rs:103`;
   - `api_languages` 2×: os esqueletos e depois o código do teste; `api_languages.rs:393` e `:423`;
   - `api_clients` 1×: `api_clients.rs:150`.

   Cada `hostlang::build` copia e compila o cliente dentro do projeto (`.aylis/build`). Go e .NET
   têm cache próprio; javac, `cl`/g++ e fpc recompilam tudo a cada vez.

3. **REDUNDANTE (parcial): `language_projects::*_project` × `*_subfolder`.**
   `try_project(lang, true)` (`language_projects.rs:205-279`) faz tudo o que `try_project(lang, false)`
   faz: on_show, ScrollBox, gerar de novo sem perder o corpo, compilar e rodar. A diferença é que o
   form principal fica em `forms/painel/` e entra o `frmVendas`. O único caminho que só o
   `*_project` cobre é o form principal na raiz de `forms/`. Um projeto só, com `frmPrincipal` na
   raiz e o `frmVendas` mais um terceiro form em subpastas com o mesmo nome de arquivo, cobre os
   dois com **uma** compilação por linguagem em vez de duas (o Go não tem `_subfolder`).

4. **AGRUPÁVEL/REDUNDANTE (parcial): `api_languages` (estágio dos esqueletos) × `kind_projects::service`.**
   Os dois criam um projeto `ProjectKind::Service` por linguagem e compilam
   (`api_languages.rs:129-130` e `:393`; `kind_projects.rs:87` e `:103`). O estágio "esqueletos
   compilam e respondem 501" já prova que o serviço gerado compila na linguagem. O
   `kind_projects::service` acrescenta o `on_start`/`on_stop` (o `on_stop` uma vez). Juntar é
   possível, mas o `api_languages` tira de propósito os `on_*` do modelo
   (`api_languages.rs:134-135`: "o teste só tem os dele"). **Risco:** acopla dois roteiros
   diferentes. Prioridade baixa, depois dos itens 2 e 3.

5. **INEFICIENTE: sleep fixo.** `bridge.rs:142`: `std::thread::sleep(Duration::from_millis(800))`
   depois de `drop(a)`, para o backend logar "saiu". Dá 7 × 0,8 s; os testes rodam em paralelo no
   executável, então a perda real fica perto de 0,8 s. Melhor ler o stderr até aparecer "saiu", com
   prazo.

6. **INSTÁVEL (mede tempo), de propósito:**
   - `api_languages.rs:207` (20 pedidos de 300 ms em < 3 s: prova que são atendidos ao mesmo
     tempo);
   - `bridge.rs:127` (a tela B não espera a A: < 2 s).

   Os dois têm motivo e folga grande. Com 7 linguagens compilando ao mesmo tempo na máquina
   carregada, podem falhar. O CLAUDE.md já cita o `bridge` como instável com a máquina carregada.

7. **Colisão de arquivo:** `python_backend.rs:258` usa um nome fixo,
   `temp_dir().join("aylis_host_python_test.png")`, sem o pid. Duas sessões rodando o `test-all` ao
   mesmo tempo escrevem no mesmo PNG, e o teste confere o tamanho dele (`:273`). Os outros testes
   usam o pid.

8. **REDUNDANTE (parcial): `websocket::a_backend_drives_the_screen_over_websocket` × `wss`.**
   O `wss` diz que "manda o mesmo roteiro do teste de WebSocket" (`wss.rs:41`), só que por TLS. O
   caminho ws puro também é exercido pelo `bridge` e pelo `system_setup` (`--connect ws://`). Fraco
   como redundância: o teste é barato e é o mais simples para localizar uma falha. O
   `the_host_no_longer_waits_for_a_backend` (`websocket.rs:45-50`) é uma conferência de segurança
   (sem `--listen`) e precisa ficar.

9. **`wss` leva 4,7 s para 1 teste.** Provável: a carga das raízes do sistema
   (`rustls-native-certs`) nos dois hosts lançados, mais o rcgen. Não é sleep. Não investiguei
   além disso.

10. **Peso de link:** os 12 executáveis de `tests/` do `aylis-host` linkam as
    `dev-dependencies`: `aylis-tools`, `aylis-build`, o `aylis` com skia e o
    `anexos` (`examples/Anexos/rust`, só o `api_clients` usa). `websocket`, `wss`,
    `system_setup`, `class_features` e `python_backend` são arquivos de 1 a 3 testes que pagam um
    link inteiro desse tamanho.

11. **Separação proposital:** nenhum teste do host diz que precisa de processo próprio. Os
    diretórios e portas são por pid e por linguagem (`aylis_proj_*`, `aylis_kind_*`,
    `aylis_apilang_*`, `aylis_api_*`, porta 0), então juntar em um executável não cria colisão. A
    exceção é o PNG do item 7. O `api_clients` relança o próprio executável com
    `serve --exact --ignored` (`api_clients.rs:35-36`). Se ele for para um executável de grupo, o
    teste `serve` tem de ir junto com o mesmo nome (o caminho continua o `current_exe`).

#### Agrupamentos propostos

**A. Um executável "linguagens" (`tests/languages/main.rs`)** com `mod demos; mod projects;
mod kinds; mod api; mod api_clients; mod sessions; mod python_backend;`.
- Entram: `languages`, `language_projects`, `kind_projects`, `api_languages`, `api_clients`,
  `bridge` e `python_backend`.
- Ganho: 6 links a menos do executável mais pesado do workspace. Uma entrada só no
  `test-inputs.json`. Os testes de linguagens diferentes rodam em paralelo no mesmo processo; hoje
  os alvos de um pacote rodam um depois do outro. A soma de 19/12 (~65 s) tende a virar o tempo do
  alvo mais lento.
- Abre caminho para o ganho maior: um `OnceLock` por linguagem com a ferramenta achada
  (`hostlang::find` uma vez), e um cliente compilado uma vez para `languages` e `bridge`. Para
  Java e Pascal: um `javac`/`fpc` só, com `Demo.java` e `SessionsBackend.java` na mesma pasta de
  saída.
- Risco: mais compiladores ao mesmo tempo, mais RAM. A memória do autor pede `CARGO_BUILD_JOBS=2`
  com várias sessões; dá para limitar com um semáforo por linguagem dentro do executável. Uma
  falha num teste não esconde as outras, porque cada `#[test]` continua separado. O nome do alvo
  muda (`aylis-host/languages`): o `CLAUDE.md` cita
  `cargo test -p aylis-host --test languages --test language_projects`.

**B. `language_projects`: um projeto por linguagem em vez de dois** (achado 3).
- Ganho: 5 a 6 compilações a menos por rodada completa (Java, C#, C++ e Pascal são as caras).
- Risco: uma falha na subpasta passa a esconder a conferência do form na raiz. Para não perder a
  mensagem, mantenha as duas conferências separadas, com o nome do form em cada `assert`.

**C. Um executável "protocolo do host"** (`tests/transport/main.rs`) com
`mod websocket; mod wss; mod system_setup; mod class_features;`.
- Ganho: 3 links a menos. São 5 testes que hoje somam ~7,9 s.
- Risco: baixo. Portas efêmeras e pastas por pid. O `system_setup` é `always` (região e notify),
  então o grupo inteiro passa a ser `always`. Se isso pesar, deixe o `system_setup` fora: são só
  1,4 s.

**D. `api_languages`: os esqueletos e o código do teste numa compilação só?** Não recomendo.
Conferir que o esqueleto gerado compila e responde 501 é justamente o motivo do primeiro estágio.

---

### aylis-core

Todos os testes montam um `Ui` em memória, sem janela, e cada alvo levou 0,3 a 0,7 s. Ao todo são
36 arquivos de `tests/`, com 22 que usam `mod common`, mais o `lib`.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| lib | 62 | Unitários do src (canvas, keys, path, popup, post, span, text, views, timing...) | 0,3 s; barato; **mede tempo** (`timing.rs:111-114`, atraso < 1 ms) | `always` só por causa do timing |
| anim | 8 | Animação de propriedades e cores, transições de tema, form escondido não pede quadros | 0,6 s; barato | — |
| busy | 2 | Componente ocupado dá erro com o caminho | 0,7 s; barato | — |
| color_names | 5 | Cor pelo nome segue o tema; hex com opacidade | 0,3 s; barato | — |
| contrast | 1 | Texto dos botões coloridos legível em todos os temas | 0,6 s; barato | — |
| damage | 8 | Repintura por área | 0,3 s; barato | — |
| date_features | 3 | `Date` com serde/chrono | 0,3 s; barato | — |
| desktop | 9 | Cursor, monitores, transparência, sessão, captura, border_color, form ativo | 0,3 s; barato | — |
| exceptions | 5 | Pânico vira exceção | 0,3 s; barato | — |
| forms | 10 | Vários forms, modal, close query, posições lembradas | 0,7 s; barato | — |
| fps | 2 | Limite de fps e latência de entrada | 0,3 s; barato; sleep de 5 ms com assert `p50 >= 4 ms` (estável) | — |
| global_tr | 1 | `tr` em outras threads | 0,6 s; barato | **Arquivo próprio de propósito:** "o dicionário vale para o processo" (`global_tr.rs:2`) |
| gpu | 3 | Escolha da placa | 0,7 s; barato | Estado do processo (`gpu::set_choice`, `set_adapter_list`) |
| ico_frames | 1 | Quadro do .ico pelo tamanho | 0,3 s; barato | Relatório C41 |
| icon_pack_headers | 8 | Cabeçalhos do pacote de ícones | 0,3 s; barato | — |
| image_cache | 12 | Cache de imagens e limites | 0,6 s; barato | Limites do processo, serializados por `static LIMITS` (`image_cache.rs:7-8`) |
| indexes | 5 | Índices de referências e nomes | 0,4 s; barato | — |
| input | 20 | Hit test, hover, clique, foco, roda, zoom | 0,4 s; barato | — |
| instances | 9 | Instância por form | 0,3 s; barato | Item 2 |
| keyboard | 2 | Teclado do celular e reveal | 0,3 s; barato | — |
| layout | 16 | Align/anchors/min/max | 0,3 s; barato | — |
| paint | 10 | Pintura, tema, clip, snapshot | 0,6 s; barato | — |
| pinch | 1 | Gesto de dois dedos | 0,7 s; barato | — |
| plural | 6 | Plural CLDR, formatos por idioma | 0,3 s; barato | `set_system_formats` global (`plural.rs:195-199`) |
| prop_limits | 5 | min/max/NaN no `properties!` | 0,3 s; barato | — |
| props | 10 | Propriedades e eventos por nome | 0,3 s; barato | — |
| reported_defects | 7 (+1 ignorado) | Defeitos vistos em apps (layout refeito, âncora escondida, dona do modal, fonte do projeto) | 0,3 s; barato | `measure_the_timer_round_of_64_frames` é `#[ignore]` (medição) |
| second_window | 2 | Segunda janela do mesmo form | 0,3 s; barato | Conferência de 08/11 |
| span | 2 | Form em vários monitores | 0,6 s; barato | — |
| tasks | 3 | post_to, background, spawn_local | 0,3 s; barato; threads; sleep de 20 e 50 ms | — |
| theme_palette_defects | 6 | Link, Switch travado, paleta | 0,3 s; barato | — |
| theme_tokens | 1 | Temas só citam as próprias cores | 0,6 s; barato | Relatório C07 |
| timeout | 1 | `set_timeout` | 0,4 s; barato | — |
| tree | 12 | Árvore, nomes, reentrância | 0,4 s; barato | — |
| typed_handlers | 2 | Handlers tipados | 0,3 s; barato | — |
| values | 10 | Ângulo, sombra, curva, aspect ratio | 0,5 s; barato | — |
| variant_state_colors | 2 | Variante não herda hover/pressed | 0,3 s; barato | — |

#### Achados

1. **`lib` é `always` por uma conferência de 1 ms.** É `timing::tests::requests_are_counted_and_exact_is_exact`
   (`timing.rs:101-115`). Tudo o que ele usa é `pub` (`set_resolution_hook`, `fine_clock`,
   `park_until`, `TimerPrecision`, `SPIN`: `timing.rs:14-72`), então pode ir para um
   `tests/timing.rs`, e o `lib`, com os outros 61 testes, passa a ser `pure` (cacheável). Ganho
   pequeno: o alvo leva 0,3 s, mas obriga a rodar o executável a cada `test-all`. O teste também
   mexe num hook global (`set_resolution_hook`), outro motivo para ficar num executável próprio.
   Alternativa sem arquivo novo: tirar só a conferência do tempo. Ela depende do relógio "de
   mentira" (comentário na linha 110), e o que conta é a contagem `CALLS`. Não recomendo: a
   conferência dos < 1 ms é o motivo do teste.

2. **INEFICIENTE: 36 executáveis para ~5.150 linhas de testes baratos.** Arquivos de 1 a 3 testes:
   `contrast`, `global_tr`, `ico_frames`, `pinch`, `theme_tokens` (14 linhas), `timeout`, `busy`,
   `fps`, `keyboard`, `second_window`, `span`, `typed_handlers`, `variant_state_colors`, `gpu`,
   `tasks`, `date_features`. Cada um paga link e início (0,3 a 0,7 s). O `mod common` já é
   compilado 22 vezes.

3. **Separação proposital, a manter fora de um grupo** ou num grupo próprio com serialização:
   - `global_tr`: o dicionário do processo, dito no cabeçalho;
   - `plural`: `set_system_formats`, global, troca e volta;
   - `gpu`: escolha do processo;
   - `image_cache`: limites do processo, já com mutex próprio;
   - o teste de timing.

   Os outros só usam `Ui` local.

4. **INÚTIL/FRACO:** nada encontrado de vazio ou de assert trivial nos arquivos lidos. Um exemplo
   brando: `gpu::a_form_choice_overrides_the_project_one` termina comparando
   `choice_for("  ")` com `gpu::choice()` (`gpu.rs:33`), que é o próprio global. Correto, mas a
   conferência depende do estado deixado pelo outro teste do arquivo. Hoje funciona porque compara
   com o valor do momento.

#### Agrupamentos propostos

**A. `tests/core/main.rs`** com os 30 arquivos "puros de `Ui`":
- `anim`, `busy`, `color_names`, `contrast`, `damage`, `date_features`, `desktop`, `exceptions`,
  `forms`, `fps`, `ico_frames`, `icon_pack_headers`, `indexes`, `input`, `instances`, `keyboard`,
  `layout`, `paint`, `pinch`, `prop_limits`, `props`, `reported_defects`, `second_window`, `span`,
  `tasks`, `theme_palette_defects`, `theme_tokens`, `timeout`, `tree`, `typed_handlers`, `values`,
  `variant_state_colors`;
- o `common` entra uma vez.

Ganho:
- de 36 executáveis para 6 (core, `global_tr`, `plural`, `gpu`, `image_cache`, `timing`);
- uns 30 links a menos e ~10 s de início de processo a menos por rodada sem cache;
- muito menos disco no `F:\aylis\target`.

Riscos:
- qualquer arquivo mudado invalida o cache do grupo inteiro (hoje o cache é por executável), mas
  rodar o grupo custa ~1 s;
- `fps` e `tasks` têm sleeps curtos e asserts de tempo folgados; com mais threads ao mesmo tempo
  o `p50 >= 4 ms` continua valendo (é um mínimo, não um máximo).

**B.** `plural` e `global_tr` juntos não: os dois mexem em estado de tradução do processo.

---

### aylis-json

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| json | 23 | Carregar e salvar o form, referências, erros, schema, temas, o form de exemplo | 0,5 s; barato; lê `registration.json` | — |
| views | 5 | Vistas por largura, altura e plataforma | 0,5 s; barato | — |
| hidden_anchors | 2 | Âncora do controle que nasce escondido | 0,5 s; barato | Relatado por um app em 18/12 |
| node_graph | 2 | NodeGraph no JSON | 0,5 s; barato | — |
| reload | 2 | Hot reload | 0,5 s; barato | — |
| tab_order | 2 | Ordem do Tab, active_control | 0,5 s; barato | — |
| theme_icon_and_scroll_bar | 5 | Tokens de ícone, barra e menu | 0,3 s; barato | — |
| theme_names | 3 | Cor da sombra pelo nome, peso da fonte | 0,3 s; barato | — |
| theme_project_base | 6 | `base` de tema do projeto, ciclo, caminhos | 0,3 s; barato; disco temporário provável | — |
| lib | 1 | Formato canônico (`format.rs:82`) | 0,3 s; barato | — |

#### Achados

- **AGRUPÁVEL:** 9 executáveis para 1.313 linhas. Os 4 `theme_*`/`theme_names` (14 testes) e
  `hidden_anchors`, `node_graph`, `reload`, `tab_order` (2 testes cada) são pequenos. Nenhum
  declara estado global nem separação proposital.
- Os cinco "(sem declaração)" no `test-inputs.json` são `hidden_anchors`, `node_graph`,
  `theme_icon_and_scroll_bar`, `theme_names` e `theme_project_base`, e por isso rodam sempre. Todos
  parecem puros (não li disco do repositório neles). Provável que só falte a entrada no
  `test-inputs.json`: ganho de cache sem mexer em código.

#### Agrupamentos propostos

**A. `tests/forms/main.rs`** com `json, views, hidden_anchors, node_graph, reload, tab_order` e
**`tests/themes/main.rs`** com os três `theme_*` e `theme_names`. Também dá para fazer tudo num só.
- Ganho: de 9 executáveis para 1 ou 2.
- Risco: baixo. O `json` lê um arquivo de `aylis-platform-winit/examples/forms/` e o grupo
  herdaria essa entrada.

---

### aylis-data

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| data | 19 | Navegação, delta, validação, eventos de campo, formatos, reconcile | 0,4 s; barato | — |
| advanced | 8 | Expressões, máscaras, calculados, lookup, filtro, índice, master-detail, colunar | 0,6 s; barato | Fase 17 |
| batch | 2 | Lotes montados em threads | 0,3 s; barato; threads | — |
| dates | 6 | Fuso local e ISO | 0,3 s; barato | `set_local_offset_fn` global: "o fuso é global, e os testes rodam juntos" (`dates.rs:5`) |
| decimal | 6 | Decimal exato e arredondamento | 0,3 s; barato | — |
| inferred_fields | 4 | Campos inferidos no load_json | 0,4 s; barato | — |
| languages | 1 | Erros de campo no idioma | 0,3 s; barato | **Proposital:** "o idioma vale para o processo: um teste só" |
| master_detail_delta | 4 | Delta mestre-detalhe | 0,4 s; barato | Item 16 (04/11) |
| pending | 3 | Índices nomeados, filtro com parâmetros, situação do registro | 0,3 s; barato | — |
| questions | 5 | before_post/before_delete/on_validate como perguntas | 0,3 s; barato | Item 3.5 |
| lib | 2 | Ordenação paralela e dicionário do store | 0,5 s; barato | — |

#### Achados

- **Proposital:** `languages` usa `messages::set_language` (estado do processo). O `dates` troca o
  fuso do processo, e um grupo junto com `data`/`advanced` (que usam data e `today()`) poderia
  mudar o resultado deles.
- **AGRUPÁVEL:** `data`, `advanced`, `batch`, `decimal`, `inferred_fields`, `master_detail_delta`,
  `pending` e `questions` (51 testes, 8 executáveis) num `tests/dataset/main.rs`.
- `inferred_fields` está "(sem declaração)" no `test-inputs.json`. Parece puro: falta a
  declaração.

#### Agrupamentos propostos

**A. `tests/dataset/main.rs`** com os 8 acima; `dates` e `languages` continuam sozinhos.
- Ganho: de 10 executáveis de `tests/` para 3.
- Risco: baixo. A conferir antes: algum dos 8 depende do idioma padrão `pt` (por exemplo,
  `data::pt_br_display_and_edit_texts`). No mesmo processo, só o `languages` mudaria isso, e ele
  fica fora.

---

### aylis-dbcontrols

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| grid | 20 | DataGrid: colunas, virtualização, teclado, edição, arrastar coluna, automação | 0,4 s; barato; **mede tempo** (`grid.rs:115-119`, pintura com 100 mil < 200 ms) | `always` por esse assert |
| grid_extras | 16 | Caixa de marcar, várias linhas, totais, busca incremental, barras | 0,7 s; barato | — |
| grid_requests | 7 | Editor só leitura, empty_text, row_at, tema, custo × nº de linhas (2 mil × **1 milhão**) | 1,8 s; médio (1 milhão de linhas em debug) | — |
| grid_pictures | 1 | Colunas de ícone e imagem | 0,7 s; barato | Decidido em 22/11 |
| grid_wheel | 3 | Roda do mouse dentro da ScrollBox | 0,8 s; barato | Pedido de 16/11 |
| more | 4 | Ordenar/filtrar, DBImage, máscara, campo sensível | 0,5 s; barato | — |
| server_query | 3 | Consulta no servidor, record_total, max_records | 0,6 s; barato | Item 17 |
| dbcontrols | 13 | Controles DB e navegador | 0,9 s; barato | — |
| bindings | 5 | Ligar qualquer propriedade a campo | 0,7 s; barato | — |
| chart | 2 | DBChart | 0,5 s; barato | — |
| virtual_list | 6 | DataRepeater | 0,6 s; barato | — |
| report | 11 (+1 ignorado) | Relatório de bandas, PDF, memória do write_pdf (1500/3000/30000 registros) | 5,2 s; médio; mede memória (alocador global contado) | `a_huge_report_keeps_the_memory_flat` é `#[ignore]` (300 mil) |
| languages | 1 | Textos dos controles no idioma | 0,9 s; barato | **Proposital:** idioma do processo, um teste só |
| huge_grid | 0 (1 ignorado) | Estresse com 10 milhões × 100 | 0,4 s (compila e lista) | `#[ignore]`: pesado |
| lib | 0 | — | 0,3 s | — |

#### Achados

1. **O `always` do `grid` é redundante com uma conferência determinística.**
   `grid.rs:111-127`: `assert!(elapsed.as_millis() < 200, "pintura com 100 mil registros levou …")`.
   No mesmo teste, `counter.texts <= 3 + 11 * 3 + 2` e `cached_rows() == 11` já provam que só as
   linhas visíveis são preparadas e pintadas. O `grid_requests::the_cost_does_not_depend_on_the_row_count`
   (`grid_requests.rs:251-265`) prova mais forte e sem relógio: as mesmas linhas preparadas e as
   mesmas operações de pintura com 2 mil e com 1 milhão. Tirar o assert de tempo (ou só imprimir
   o tempo, como o `grid_requests` faz) torna o `grid` `pure` sem perder o motivo. Os 200 ms em
   debug numa máquina carregada também são uma fonte provável de instabilidade.
2. **REDUNDANTE (setup):** `grid.rs:57`, `grid_extras.rs:43` e `grid_requests.rs:23` têm cada um
   um `setup(rows)` e um `grid(&Setup)` quase iguais. Num executável só, o setup seria um módulo
   comum.
3. **INEFICIENTE (médio):** `grid_requests` carrega 1 milhão de registros em debug (1,8 s, o maior
   alvo do crate depois do `report`). Para provar "o custo não depende do nº de linhas", 200 mil já
   mostrariam a diferença. Ganho de ~1 s. Risco: o comentário e o CLAUDE.md citam "2 mil ou 1
   milhão" como a regra do DBGrid, então é decisão do autor.
4. **`report` precisa ficar sozinho.** Ele instala um alocador global contado
   (`static METER: meter::Meter`, `report.rs:80`, com `LIVE`/`PEAK`). Num grupo, as alocações dos
   outros testes em paralelo estragariam a medida de memória.
5. **Alvos sem teste que ainda rodam:** `lib` (0 testes, 0,3 s) e `huge_grid` (só ignorado, 0,4 s).
   Um `[lib] test = false` no Cargo.toml tira o primeiro; o segundo é decisão do autor.
6. `grid_requests` está "(sem declaração)": parece puro.

#### Agrupamentos propostos

**A. `tests/grid/main.rs`** com `grid`, `grid_extras`, `grid_requests`, `grid_pictures`,
`grid_wheel`, `more` e `server_query`.
- Ganho: de 7 executáveis para 1 (~5,7 s de alvos que viram ~2 a 3 s) e um `setup` comum.
- Risco: com o assert de tempo do `grid` ainda lá, o grupo inteiro vira `always`, então o achado 1
  vem antes. Os testes rodando em paralelo pioram o tempo medido.

**B. `tests/controls/main.rs`** com `dbcontrols`, `bindings`, `chart` e `virtual_list`. Ganho: 3
executáveis a menos. Risco: baixo. `report` e `languages` ficam sozinhos.

---

### aylis-remote

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| protocol | 29 | Comandos do protocolo: create/set/get, eventos, batch, dados, diálogos, drag, deflate, versão | 0,7 s; barato | — |
| mcp | 17 | McpServer: HTTP em 127.0.0.1, token, ferramentas, recursos, avisos, ponte stdio | 2,9 s; médio: rede/porta, threads, `set_var` (`mcp.rs:290`, nome com o pid) | Auditoria D4, D6, B17 |
| flood | 1 (+1 ignorado) | Enxurrada de 20 mil `set` com Skia CPU 1920×1080: fila limitada e a tela pinta | 1,8 s; médio: threads, Skia | 26/11; o `flood_cost` é `#[ignore]` (medição, grava `medicoes/`) |
| change_events | 3 | set dispara on_change e load/create não; segunda janela; tecla física | 1,1 s; barato | Conferência de 08/11 |
| catalog | 2 | `components.json` em dia com o registro | 0,9 s; barato; lê o catálogo | — |
| dialogs_protocol | 3 | prompt, ícone do message_dlg, show_modal em container | 0,7 s; barato | — |
| hidden_by_default | 3 | Popover escondido no designer | 0,7 s; barato | — |
| remote_profile | 2 | Profiler mede o handler remoto | 0,7 s; barato; sleep de 30 ms no handler (proposital) | **Arquivo próprio de propósito:** "o profiler é um estado global" |
| script_profile | 1 | `"profile"` do roteiro mede os handlers | 0,8 s; barato; sleep nos handlers (proposital); disco temporário | Usa o mesmo profiler global |
| api_calls | 1 | api_call só do backend do app | 0,7 s; barato | — |
| webview_info | 1 | on_message do WebView com a URL no info | 0,7 s; barato | — |
| protocol_cost | 0 (1 ignorado) | Medição do protocolo | 1,0 s (compila e lista) | `#[ignore]` (medição em release) |
| lib | 4 | inbox e respostas grandes da API | 0,9 s; barato | — |

#### Achados

- **Proposital:** `remote_profile` e `script_profile` precisam ficar em processos diferentes um do
  outro e de qualquer grupo, porque os dois ligam o profiler global.
- **AGRUPÁVEL:** `api_calls` (20 linhas, 1 teste), `webview_info` (32 linhas, 1 teste),
  `dialogs_protocol`, `hidden_by_default` e `change_events` repetem o mesmo `fn ui()` do
  `protocol.rs` (`register_all` mais o `execute`). Encaixam como módulos do `protocol`.
- `flood` (não ignorado) confere `run.frames >= 2` durante 20 mil mensagens
  (`flood.rs:203-207`): depende do orçamento de 8 ms por rodada, e é provável que fique instável
  com a máquina carregada. Está no seu próprio executável por causa do Skia e do `#[ignore]` de
  medição. Manter.
- `mcp` usa `set_var` com o nome por pid. Junto com outros testes, continua seguro: ninguém mais lê
  essa variável.
- `dialogs_protocol`, `hidden_by_default` e `remote_profile` estão "(sem declaração)": parecem
  puros.

#### Agrupamentos propostos

**A. `tests/protocol/main.rs`** com `protocol`, `change_events`, `dialogs_protocol`,
`hidden_by_default`, `api_calls` e `webview_info`.
- Ganho: de 6 executáveis para 1 (~4,6 s de alvos que viram ~1 s) e um `fn ui()` comum.
- Risco: baixo; tudo em `Ui` local.

`mcp`, `flood`, `catalog` (lê arquivos), `remote_profile`, `script_profile` e `protocol_cost`
ficam como estão.

---

### aylis-capi

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| capi | 2 | Usa a C ABI como um cliente C: execute, eventos, render; recusa de outra thread | 0,9 s; barato | — |
| post | 0 (`harness = false`) | `aylis_post` de outras threads com janela real e laço de eventos | 1,8 s; janela | **Proposital:** `harness = false`, o laço precisa da thread principal (`Cargo.toml:23-26`; `post.rs:4-5`); `always` |
| lib | 0 | — | 0,5 s | — |

#### Achados

- `post` aparece como "0 testes" no `medicoes/testes.json`. Com `harness = false` o `main` faz as
  conferências, mas a contagem não as vê; o status vem do código de saída. Numa máquina sem tela,
  "o teste avisa e passa" (`post.rs:5`): outro caso de "passou" que pode não ter conferido nada.
- `lib` com 0 testes: `[lib] test = false` economiza o alvo.
- Nada a agrupar: `post` não pode ir para um executável com harness.

### aylis-devlink

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| lib | 3 | Noise NKpsk0: os dois lados conversam, mensagens grandes divididas, segredo errado ou impostor falham; o alvo vai e volta em JSON | 0,9 s; barato; provável porta local | Segurança do canal de desenvolvimento |

Nada a mudar.

### aylis-platform-console

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| lib | 0 | — | 0,3 s | "(sem declaração)" |

Achado: alvo sem nenhum teste, que roda sempre por falta de declaração. Um `[lib] test = false`
(ou declarar `pure`) resolve.

### aylis-platform-winit (fora do `test-all`: `EXCLUDED = "aylis-platform-winit"` em `crates/aylis-tools/src/test_all.rs:41`)

Só o registro, como pedido. Nenhum destes entra na bateria.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| lib | 129 (em 49 arquivos do src; 10 `#[ignore]`) | access (9), win32 (10), single_instance (10), global_hotkey, login, linux_session, system_events, win_wmi (5 cada)... | sem medição; alguns precisam de X11/macOS/VM e estão `#[ignore]` com o motivo (`desktop.rs:1078`, `:1131`, `linux_session.rs:460`, `mac_system.rs:591`, `regional.rs:191`) | — |
| sampler | 1 | Amostragem da pilha (profiler da IDE) | thread ocupada | — |
| three_d | `harness = false` | 3D wgpu no contexto OpenGL do Skia | GPU, janela invisível | feature `gpu` |
| skia_frame_reuse | `harness = false` | Quadros do Skia GPU sem cópia | GPU | feature `gpu`, 30/11 |
| skia_downscale_cost | `harness = false` | Custo da redução no Skia GPU (só mede) | GPU, mede tempo | Item 155 |
| input_under_posts | `harness = false` | Mouse real (`SendInput`) com 81 threads postando: < 100 ms | janela, mouse de verdade, mede tempo | Fora do `test-all` de propósito |
| ui_automation | `harness = false` | O que o Narrador lê (UI Automation) | janela | Fora do `test-all` de propósito |
| window_minimum_size | `harness = false` | Mínimo do form contra o `SetWindowPos` de outro processo | janela, processo (relança a si mesmo) | Item 157 |
| first_frame_maximized | `harness = false` | Primeiro quadro visível da janela maximizada (`PrintWindow`) | janela | Item 10 |

Observação: os 7 com `harness = false` são separados de propósito (o winit precisa da thread
principal). Não dá para agrupá-los com harness.

---

### Resumo desta parte

Os 5 maiores ganhos:

1. **Conferir se as linguagens estão sendo puladas em silêncio no `aylis-host`.** Os tempos de 19/12
   sugerem isso: `languages` com 6 compilações em 2,0 s, `api_languages` com 14 em 19,8 s,
   `kind_projects` com 14 em 9,5 s. Todos contam "pulado" como passou. Antes de otimizar, fazer o
   pulado aparecer (falhar ou contar). Se as ferramentas estiverem presentes, o custo real desses
   alvos é bem maior que o medido, e os itens 2 e 3 ganham peso.
2. **`aylis-host`: um executável "linguagens" e menos compilações por linguagem.** Juntar
   `languages`, `language_projects`, `kind_projects`, `api_languages`, `api_clients`, `bridge` e
   `python_backend`. Hoje rodam em série (~65 s em 19/12) e são 7 links do binário mais pesado (com
   o `anexos` e o `aylis-tools`). Juntos, os testes de cada linguagem rodam em paralelo. Fundir
   `*_project` com `*_subfolder` num projeto só tira 5 a 6 compilações por rodada. Compilar o
   cliente uma vez para `languages` e `bridge` tira mais 5. Hoje são até ~9 compilações da
   biblioteca cliente por linguagem. Risco: mais RAM no pico; limite por semáforo.
3. **`aylis-core`: de 36 executáveis de `tests/` para ~6.** Um `tests/core/main.rs` com os 30
   arquivos que só usam `Ui` local. Ficam fora `global_tr`, `plural`, `gpu` e `image_cache` (estado
   do processo, separação proposital) e o `timing`. Tirar o teste de `timing.rs` do src para um
   `tests/timing.rs` deixa o `lib` cacheável. Ganho: ~30 links e ~10 s de início de processo por
   rodada sem cache, e muito disco.
4. **`aylis-dbcontrols/grid` deixa de ser `always`.** O assert de 200 ms (`grid.rs:119`) é
   redundante com a contagem de pintura do próprio teste e com o
   `grid_requests::the_cost_does_not_depend_on_the_row_count` (determinístico, 2 mil × 1 milhão).
   Depois disso, um `tests/grid/main.rs` com os 7 alvos de grade (de 7 executáveis para 1, setup
   comum). `report` (alocador global contado) e `languages` (idioma do processo) ficam sozinhos.
5. **Grupos pequenos e declarações faltando:**
   - `aylis-remote`: `protocol` mais 5 arquivos de 1 a 3 testes com o mesmo `fn ui()` (6 para 1);
     `remote_profile` e `script_profile` ficam separados (profiler global, proposital);
   - `aylis-json`: de 9 para 1 ou 2;
   - `aylis-data`: de 8 para 1; `dates` e `languages` ficam fora (estado global);
   - `aylis-host`: `websocket`, `wss`, `system_setup` e `class_features` num executável só;
   - declarar `pure` os ~12 alvos "(sem declaração)" que parecem puros, para entrarem no cache;
   - `[lib] test = false` nos 3 `lib` sem testes (`aylis-capi`, `aylis-dbcontrols`,
     `aylis-platform-console`).

## Levantamento dos testes: aylis-ide, aylis-ide-web, aylis-tools, aylis-project, aylis-build, aylis-migrate

Tempos: os da rodada de 19/12. Só leitura, nada compilado nem rodado.
Soma do escopo: cerca de 830 s, e três alvos levam 642 s (77%): `aylis-tools/apps` (311 s),
`aylis-tools/project_kinds` (279 s) e `aylis-tools/prelude_names` (51 s). Os outros ~90 alvos
somam cerca de 190 s, quase todos entre 0,3 e 2 s. Nesses alvos, o que mais pesa é compilar e
linkar cada executável, não rodar o teste.

---

### aylis-tools

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| apps | 5 (+3 ignorados) | Exemplos nas 8 linguagens: nada a portar, ProcessamentoAssincrono em Pascal, cobertura em Python/TS/C# | **311 s**; caro; processo, compila projeto (`cargo build -p aylis-host` + fpc/tsc/dotnet), repete cenário caro (C# roda o roteiro 2×) | item 38 (4c), decisão de 08/12 |
| project_kinds | 5 | Console, serviço e biblioteca compilados e executados; `cargo tree` sem tela; API com campos tipados (`cargo check`) | **279 s**; caro; compila projeto (5 projetos, 3 conjuntos de features + 1 check), processo | aprovado em 11/12; o da API foi "relatado por um app" |
| prelude_names | 1 | Projeto com todas as classes: `use aylis::prelude::*` + `use crate::generated::*` sem nome ambíguo (`cargo check`) | **51 s**; caro; compila projeto | regressão (`ColumnSpec`, `TabItem`) |
| static_crt | 3 | `+crt-static` no `.cargo/config.toml` do projeto, o `.exe` sem `VCRUNTIME140.dll`, clone pelo cargo puro | 11 s; médio; compila projeto (5 `cargo build`, `CARGO_TARGET_DIR` próprio por pid) | publicação Windows |
| lib | 257 (+2 ign.) | Unidades de todos os módulos (toolpacks 25, mcp 19, publish 17, cleanup 17, win_installer 13...) | 11,7 s; médio; **always**; parte usa processo (PowerShell, PING, cargo, javac/jar/d8, WiX, ISCC, makensis, makecab, node), sleep 300 ms, lê o repositório inteiro (lint, translations) | vários |
| dap | 6 | DAP de verdade: CodeLLDB (4 programas `rustc`) e debugpy (2) | 7,4 s; médio; processo, compila (rustc ×4), porta, mede tempo de CPU (instável) | — |
| tools | 8 | Local de erro, diagnóstico do rustc, versões, alvos ARM64/WSL, cancelar processo, `.vscode`, depuradores por linguagem, DXC | 3,1 s; barato; always por 2 testes (PowerShell `Start-Sleep 20` cancelado em 300 ms; `env::check` real de 6 linguagens) | — |
| build_index | 1 | Índice da pasta de compilação com cargo de verdade (build + test --no-run) e `clean_project` | 1,2 s; médio; compila projeto pequeno (`CARGO_TARGET_DIR` próprio por pid) | — |
| bin:aylis-tool | 2 | Os 2 testes do `main.rs` | 0,7 s; barato | — |
| environment | 2 (+1 ign.) | Cache da verificação de ambiente (reaproveitar, forçar, reconferir o que falta) | 0,4 s; barato; always | — |
| lsp_servers | 0 (2 ign.) | Servidores de linguagem de verdade | 0,5 s (só compila) | manual |
| wsl | 0 (1 ign.) | Publicar e rodar no WSL | 0,8 s (só compila) | manual |

#### Achados

1. **INEFICIENTE (provável causa dos 279 s + 51 s): os projetos temporários recompilam o Aylis inteiro a cada rodada.**
   - `tests/project_kinds.rs:13` e `tests/prelude_names.rs:15` criam o projeto em `temp_dir()/..._{pid}` e o apagam no fim (`remove_dir_all(project.dir())`).
   - Um projeto fora da árvore do Aylis ganha `[profile.dev.package."*"]\nopt-level = 2` (o teste `aylis-project/tests/project.rs:789` confere). Então o Aylis e as dependências saem otimizados, com hashes diferentes das unidades de debug do repositório. Cada tipo também tem features próprias: console e serviço sem `ui`, biblioteca e "ApiCampos" com outra combinação.
   - O `cleanup.rs` (cabeçalho, linhas 12-20) tira "as de um projeto apagado", e o `build_index::alive` exclui o projeto cuja pasta sumiu (`cleanup.rs:562, 600`). Com o pid no caminho, cada rodada também é um projeto novo no índice.
   - Conclusão provável: as unidades otimizadas compiladas para esses projetos ficam órfãs e são limpas, e a rodada seguinte compila tudo de novo. Também é provável que cada `Cargo.lock` novo resolva versões diferentes das do repositório.
   - Proposta: pasta fixa por tipo (`CARGO_TARGET_TMPDIR/aylis_project_kinds/<kind>`), sem pid e sem apagar no fim; só os fontes são regravados a cada rodada. Copiar o `Cargo.lock` do workspace. Assim o projeto continua vivo no índice e o cargo reaproveita.
   - Para confirmar: comparar o `.aylis-index.json` antes e depois de uma rodada e ver se as unidades `aylis-*` com opt-level 2 somem.
2. **INEFICIENTE: `project_kinds` compila 4 variantes em paralelo no mesmo binário.**
   - Os 5 testes rodam ao mesmo tempo, cada um com um cargo próprio (`run` → `process::cargo`, `cargo tree`, `cargo check`) disputando a trava da mesma pasta `target`, então na prática rodam um depois do outro.
   - O `the_programs_without_a_window_do_not_carry_the_screen` (`:107`) só usa `cargo tree` (resolve, não compila), por isso é barato.
   - O `the_api_handler_reads_the_typed_fields_of_an_object` (`:134`) faz um `cargo check` de outro projeto console. É o mesmo tipo de conferência do `prelude_names` ("o tipo gerado compila").
3. **AGRUPÁVEL: `prelude_names` com o `cargo check` da API (`project_kinds:134`).**
   - Os dois são "o código gerado compila com `cargo check`". Um único projeto com todas as classes e a API (`add_api`) tiraria um `cargo check` inteiro com outro conjunto de features.
   - Risco: o teste da API é de console, sem `ui`. Se a separação de features fizer parte do que se quer conferir, perde-se isso. Uma falha também esconde a outra, mas as mensagens são distintas.
4. **INEFICIENTE: `apps` compila o `aylis-host` duas vezes ao mesmo tempo.**
   - `processamento_assincrono_runs_the_work_in_a_thread` (`apps.rs:101`) chama `build_host()` direto, e os testes de cobertura usam o `coverage_host()`, que guarda o resultado num `OnceLock` (`:228`).
   - Os dois cargos disputam a trava, e um deles é só conferência das marcas. Usar `coverage_host()` também no Pascal.
5. **INEFICIENTE (proposital): `apps` roda o roteiro do C# duas vezes** (`:303`: com e sem `dotnet-coverage`). O comentário diz que é de propósito: conferir que o coletor repassa o stdio. Fica como está. É provável que o C# (dotnet build + coletor) seja a maior parte dos 311 s, mas não há tempo por teste para confirmar.
6. **DECLARAÇÃO ERRADA: `apps` é "always" por inteiro.** O `every_app_has_all_languages_and_nothing_to_port` (`:43`) é puro (lê `examples/`). Separá-lo num alvo com a lista `examples` não mudaria o tempo (é barato), só deixa a declaração mais clara. Ganho pequeno.
7. **INEFICIENTE: `dap` compila o mesmo programa duas vezes.** `rust_stops_at_a_breakpoint_and_shows_the_variables` (`dap.rs:53`) e `rust_conditional_breakpoint_skips_when_false` (`:188`) rodam `rustc` no mesmo `RUST` em pastas diferentes. Um `OnceLock` com o executável compilado poupa um `rustc` (cada um leva alguns segundos com `-g`; estimativa).
8. **INEFICIENTE: `static_crt` e `build_index` usam um `CARGO_TARGET_DIR` novo por pid** (`static_crt.rs:51,128`, `build_index.rs:16`).
   - O `a_clone_compiles...` compila o `aylis-build` e as dependências dele do zero a cada rodada.
   - Uma pasta fixa em `CARGO_TARGET_TMPDIR` reaproveita, mas só onde o teste não precisa de pasta vazia. O `build_index` precisa conferir o índice limpo: para ele, apagar só o índice, não as unidades.
9. **DECLARAÇÃO DESATUALIZADA: `environment` está "always: verificação de ambiente real".** Os 2 testes que rodam usam `quiet_target()` (`environment.rs:9`: "uma plataforma que não roda processo nenhum nesta máquina: o teste não depende das ferramentas instaladas"). Só o `#[ignore]` usa o ambiente real. Pode ser `pure`.
10. **ALWAYS DEMAIS: `tools`.** Só 2 dos 8 testes dependem do ambiente: `a_cancelled_control_stops_the_process` (`tools.rs:86`, PowerShell) e `each_host_language_checks_its_debugger` (`:130`, `env::check` de 6 linguagens). Os outros 6 são puros. Mover esses 2 para o `dap` (que já é always e trata de depuradores) deixaria o `tools` "pure". Ganho em execução pequeno (3,1 s).
11. **ALWAYS DEMAIS: `lib` do aylis-tools (257 testes).** A grande maioria é pura: parsers, textos de instalador, manifesto, cache, índice em pasta temporária. Os que dependem do ambiente ou do repositório:
    - repositório inteiro: `lint::the_repository_passes_the_lint` (`lint.rs:745`), `translations::no_screen_text_of_the_ide_lacks_a_translation` (`:598`) e `no_message_of_the_framework_lacks_a_translation` (`:612`). O lint e as mensagens percorrem todos os `.rs` dos crates, duas vezes no OneDrive;
    - arquivos do repositório: `installer.rs:742, 814`, `ide_package.rs:587, 607`, `browser_tests` (ignorado);
    - processos: `run::only_the_written_exe_counts_as_busy` (`run.rs:691`, copia o PING.EXE, sleep de 300 ms), `process::the_cargo_does_not_inherit_the_package_variables` (`process.rs:373`, abre o cargo), `agent::the_agent_receives_the_project_runs_it_and_relays_the_debugger` (`agent.rs:501`, PowerShell, TCP, até 10 s), `publish::app_java_and_libraries_reach_the_dex` (`publish.rs:3527`, javac + jar + d8 se o SDK existir), `publish::the_msi_with_the_fixed_webview2_builds_with_wix` (`:3574`), `win_installer::the_service_installers_register_the_service_with_the_exe` e `the_inno_script_compiles_with_iscc` (`:1343, 1405`: ISCC e makensis), `toolpacks::a_cab_is_extracted_with_its_folders` (makecab), `publish::the_service_worker...` (`node --check`), `setup::reads_the_system_path_from_the_registry` (`:466`);
    - medição: `cputime::reads_this_process_and_a_thread_of_it` (tempo de CPU, pode ser instável).

    Proposta: os testes de repositório viram um alvo `tests/repository.rs` declarado com as pastas que leem, e os de processo viram `tests/system_tools.rs` "always". Isso exige expor as funções internas (`in_use`, `android_activity_dex`, `wix_source`...) como `pub` ou `#[doc(hidden)]`, que é o custo da mudança. O lib passaria a ser "pure" e só rodaria de novo quando o executável mudasse. Ganho: cerca de 11,7 s nas rodadas em que o aylis-tools não muda. Os d8/WiX/ISCC são provavelmente a maior parte desse tempo.
12. **FRACO: `tools::ray_tracing_forms_take_the_dxc_compiler_along`** (`tools.rs:152`). A conferência do DXC só vale "se a máquina tem"; sem ele, o teste confere só o `uses_ray_tracing`. Não é inútil, mas a parte do DXC é condicional.

#### Agrupamentos propostos

- **A (maior ganho): projeto fixo e reaproveitado** em `project_kinds` + `prelude_names`, juntando o `cargo check` da API ao do `prelude_names`. Ganho provável: a maior parte dos 330 s, porque o cargo reaproveita as unidades entre rodadas. Risco: estado de uma rodada vazar para a seguinte. Mitigação: regravar os fontes e o `.aylisproj` em toda rodada (como hoje), mantendo só o `Cargo.lock` e o `target`.
- **B: `tools` puro + `dap` com os 2 testes de ambiente.** Um executável deixa de ser always. Risco: nenhum relevante.
- **C: `lib` dividido em puro / repositório / ferramentas** (ver achado 11). Risco: deixar `pub` o que hoje é privado.
- **D: um "manual" só para os ignorados** (`lsp_servers` + `wsl`): um executável a menos para compilar e linkar. Risco: nenhum, porque ambos são `#[ignore]` e rodam à mão.

---

### aylis-ide

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| docs_fresh | 2 (**falhou**) | Docs da Landing iguais ao gerador; toda propriedade com "O que faz" | 11,5 s; médio; disco temporário, **gera as ~275 páginas 2×** | decidido em 14/11 |
| options | 2 | Abas das Opções, abas inteiras à vista (pinta com Skia); fonte do código e zoom aplicados e lembrados | 7,9 s; médio; 3× `app::build` + pintura | — |
| options_sources | 1 | O OK das Opções não apaga espelhos e pastas de pacotes | 6,2 s; médio; `set_var` (HOME, CARGO_HOME) | achado no Fedora em 20/11 |
| ide | 65 | A IDE com mouse e teclado simulados (54× `app::build`) | 4,8 s; barato por teste | vários |
| apiview | 18 | Tela Rotas da API | 4,0 s | — |
| devlink | 5 | Canal de desenvolvimento Noise de ponta a ponta | 3,9 s; porta local; **sleep fixo de 500 ms** (`:144`) e esperas de 15-20 ms | — |
| visual | 7 | Telas comparadas com PNG de referência | 2,7 s; Skia CPU | item 11.3 |
| assets | 4 | Projeto → Fontes, Ícones, Lottie, FBX | 2,7 s | — |
| toolpacks | 1 | Tela de pacotes numa pasta de usuário vazia | 2,3 s; `set_var` (separação proposital) | — |
| mcp_project_tools | 7 | Ferramentas do MCP para os menus do projeto | 2,3 s | relatório M17-M19 |
| mcp | 5 | Servidor MCP HTTP em 127.0.0.1 | 2,1 s; porta local | — |
| form_roundtrip | 1 | Abrir e salvar cada form de exemplo dá o mesmo arquivo | 2,1 s; lê `examples` | item 22 |
| agent_editing | 7 | Agente e usuário editando os mesmos fontes | 2,1 s | relatado em 24/11 |
| mcp_insight | 2 | profile/recording/coverage pelo MCP | 1,9 s; porta | — |
| languages | 2 | Catálogos completos, troca de idioma | 1,6 s | — |
| headless_port | 1 | `aylis-ide --headless` da ponte, registro e fim com a sessão | 1,6 s; processo (o executável da IDE), sleeps de 200 ms; **sem declaração** | — |
| report, mcp_api, headless, grammars, backdrop | 2, 1, 2, 3, 3 | `.aylisreport`; rota inválida no MCP; `--headless --mcp-stdio`; gramáticas do VS Code; fundo do designer | ~1,5 s cada; headless = processo; mcp_api e backdrop **sem declaração** | — |
| linemarks, datamodule, mcp_tokens, variants, <app>, project_colors, mcp_choices, frames, designer_keys, conditions | 3, 1, 1, 1, 2, 1, 3, 1, 3, 2 | Marcas no editor, DataModule, MCP enxuto, variantes, disco mudado por fora, cores do projeto, menu/diálogo/output do MCP, frames, teclado do designer, pontos de parada | 1,1-1,3 s cada; linemarks **sem declaração** | vários relatórios |
| lib | 62 (+1 ign.) | Unidades do src (profiler, tomlview, busca...) | 1,1 s | — |
| views, hidden, save_before_build, rename, editors, bindings, document, code_navigation, code_menu, records_editor, usages | 5, 2, 1, 2 (+1 ign.), 9, 4, 7, 1, 2, 2, 1 | Vistas, escondidos, salvar antes de compilar, renomear, editores do inspetor, ligar a campo, Document, voltar/avançar, menu do editor, editor de coleção, onde é usado | 0,5-1,0 s cada | vários |
| bin:aylis-ide | **0** | nada | 0,5 s para rodar, mas linka a IDE inteira com o harness de teste | — |
| perf, debug, scroll_profile | 0 (9, 2, 1 ign.) | Medições e depuração manuais | 0,7 s cada (só compila e linka) | manual |
| scroll_gpu | 0 (`harness = false`) | Medição da rolagem na GPU | 0,7 s; **always**, mas `main` volta na hora sem `AYLIS_SCROLL_PROFILE` (`scroll_gpu.rs:25`) | manual |

#### Achados

1. **INEFICIENTE: `docs_fresh` gera a documentação inteira duas vezes.** `generate("landing")` e `generate("properties")` (`docs_fresh.rs:31-36`, com o comentário "os testes rodam em paralelo, cada um na sua pasta") chamam `aylis_ide::reference::write` uma vez cada. As duas conferências leem a mesma saída. Um `OnceLock<PathBuf>` com uma geração só corta pela metade o trabalho de um alvo de 11,5 s. O alvo está **falhando** nesta rodada, e falhar não é assunto deste levantamento.
2. **SEPARAÇÃO PROPOSITAL:** `options_sources.rs` ("Um teste só neste binário: ele troca a pasta do usuário do processo") e `toolpacks.rs` (`set_var` com o mesmo comentário) precisam de processo próprio. **Não agrupar.** O mesmo vale para `scroll_gpu` (`harness = false`, o winit precisa da thread principal).
3. **DECLARAÇÃO ERRADA: `scroll_gpu` está "always: GPU e janela".** Sem `AYLIS_SCROLL_PROFILE`, o `main` volta na hora (`:25`), e o `test-all` não põe a variável. Pode ser "ignored" ou "pure".
4. **COMPILAÇÃO À TOA: `bin:aylis-ide` tem 0 testes** (`src/main.rs` sem `#[test]`), mas o cargo monta um executável de teste com a IDE inteira. Basta `test = false` no `[[bin]]` (`Cargo.toml:11`). O mesmo vale para o `aylis-ide-web/lib` (0 testes; `test = false` no `[lib]`, `aylis-ide-web/Cargo.toml:10`). Ganho: um link da IDE inteira a menos a cada mudança no aylis-ide.
5. **SEM DECLARAÇÃO (rodam sempre):** `backdrop`, `headless_port`, `linemarks`, `mcp_api`. Pelo código, `backdrop`, `linemarks` e `mcp_api` leem só os recursos de sempre (`resources/components.json`, `icons`, `lottie`), como os vizinhos. `headless_port` abre o executável da IDE com as pastas de usuário num diretório temporário, então a lista dos recursos basta. Ganho: cerca de 6 s por rodada sem mudança.
6. **SLEEP FIXO: `devlink.rs:144`.** Depois de receber os handlers, ainda espera 500 ms ("os outros dois disparos não repetem"). É uma conferência negativa, então algum prazo é necessário. Dá para reduzir, ou esperar um marcador: disparar um 4º evento diferente e esperar que ele chegue, o que prova que os anteriores já passaram.
7. **REDUNDÂNCIA PARCIAL (não é inútil):** `languages::every_catalog_has_every_text`, `ide::the_new_texts_and_the_messages_with_values_are_translated` (`ide.rs:1111`) e `aylis-tools/lib translations::no_screen_text_of_the_ide_lacks_a_translation` conferem coisas diferentes (catálogos completos, tradução por modelo com valores, texto de tela no fonte sem tradução). Ficam como estão.
8. **CUSTO DE LINK: o aylis-ide tem 45 executáveis em `tests/`**, cada um linkando a IDE inteira (controles, Skia, Direct2D, MCP...). Em tempo de execução, quase todos levam de 0,5 a 2 s, que é praticamente o custo fixo de subir o processo. O ganho de agrupar está na compilação: link e disco por executável, 45 vezes a cada mudança no aylis-ide.

#### Agrupamentos propostos (o `tests/<grupo>/main.rs` com `mod a; mod b;`)

- **designer** (`designer/main.rs`): backdrop, bindings, conditions, datamodule, designer_keys, document, frames, hidden, project_colors, records_editor, variants, views. São 12 executáveis em 1. Todos são `Document`/`app::build` sem variável de ambiente nem porta. Risco baixo: o `config_path` dos testes já é por pid e compartilhado entre os testes de um arquivo (`actions.rs:161`). Ganho: 11 links da IDE.
- **mcp** (`mcp/main.rs`): mcp, mcp_api, mcp_choices, mcp_insight, mcp_project_tools, mcp_tokens, <app>, agent_editing. São 8 em 1. Os servidores abrem porta própria em 127.0.0.1. Antes de juntar, confirmar que o token e o registro de IDE não são globais por processo: o `mcp.rs` usa um `TOKEN` fixo e o `agent_editing` usa `mcp::forget_client_request`, que tem jeito de estado global. **Provável** que precise de um `Mutex` entre os que mexem nesse estado. Ganho: 7 links.
- **code_editor** (`code_editor/main.rs`): code_menu, code_navigation, editors, grammars, linemarks, save_before_build, rename, usages. São 8 em 1. Ganho: 7 links. Risco: a medição de tempo do `grammars` ("uma tecla em 5 mil linhas fica abaixo da meta") pode ficar instável com mais testes em paralelo no mesmo processo. Deixá-lo de fora, se for o caso.
- **project_screens**: apiview, assets, report, languages, form_roundtrip. Ganho: 4 links. Risco: `languages` troca o idioma de um `Ui` (é por `Ui`, não global, mas é **provável** que valha conferir o `lang::apply`).
- **headless**: headless + headless_port. Os dois abrem o executável da IDE em processos próprios, então juntar não traz risco de estado. Ganho: 1 link.
- **manual**: perf + debug + scroll_profile (todos `#[ignore]`). Ganho: 2 links. O `scroll_gpu` fica separado (`harness = false`).
- **Manter sozinhos:** ide (65 testes, já agrupado), visual (imagens de referência), docs_fresh, options, options_sources, toolpacks, devlink, lib.

Resultado: de 45 para cerca de 14 executáveis, com o tempo de execução praticamente igual. O ganho está na compilação.

---

### aylis-project

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| multi_language | 12 | Geração nas 8 linguagens, acesso tipado, handlers | 12,3 s; médio; 26 gerações | — |
| lib | 35 | Unidades (apiclient, bindings, new_project, codegen...) | 5,6 s | — |
| project | 36 | Projeto novo, geração, Cargo.toml, features, variantes, subpastas... | 5,5 s; disco temporário | vários |
| sync_hand_edits | 8 | `code-sync.json` diante de edição à mão | 2,9 s; **always: rustfmt**, mas só 1 dos 8 usa o rustfmt (`:228`) | G22 |
| check | 7 | Verificação antes de compilar; exemplos sem erro | 2,8 s; lê `examples` | item 1b |
| method_features | 3 | `move_to_trash` liga a feature `trash` | 2,5 s | — |
| agents_coverage | 3 | Guia para agentes e cobertura de handlers | 2,4 s | itens 2a, 4b |
| typed_icons | 8 | Ícones tipados | 1,9 s | — |
| published_version | 1 | Versão do projeto ou da tag do git | 1,7 s; processo (git); declarado `pure` | — |
| packages, assets | 4, 7 | Pacote composto; fontes e ícones do projeto | 1,5 s cada | — |
| theme_inheritance | 2 | Tema com `base`; hot reload pela base | 1,2 s; sleep de 50 ms; **sem declaração** | — |
| rename_project, publish_options, project_kinds, frame_instances | 3, 3, 7, 3 (+1 ign.) | Renomear; campos de publicação; tipos de projeto (sem compilar); frame repetido | ~1,0 s cada; rename_project **sem declaração** | aprovado em 11/12 (kinds); G21 |
| system_roots, stroke_svg_import, i18n, examples_typed_access, paths, desktop_shell, blend_compositor, version | 1, 1, 5, 1, 6, 1, 1, 2 | `system_roots`; SVG só de traço; tradução; exemplos com acesso tipado; caminho relativo do aylis; casca desktop; `blend_compositor`; versão pré-release | 0,4-0,8 s cada; system_roots e blend_compositor **sem declaração** | pedidos de 07/11 e 17/11 |

#### Achados

1. **SEPARAÇÃO PROPOSITAL:** `project_kinds` daqui × `aylis-tools/project_kinds`. O cabeçalho diz que "compilar e executar fica no `project_kinds` do `aylis-tools`", então não há redundância.
2. **ALWAYS DEMAIS: `sync_hand_edits`.** Só o `real_rustfmt_is_not_new_logic` (`:228`) chama o `rustfmt`, e ele pula sem a ferramenta. Os outros 7 são puros. Mover esse teste para um alvo que já é "always" deixa o arquivo declarável. Ganho: 2,9 s por rodada.
3. **SEM DECLARAÇÃO:** `blend_compositor`, `rename_project`, `system_roots`, `theme_inheritance` rodam sempre. Pelo código, são puros (disco temporário). Ganho: cerca de 3,5 s por rodada.
4. **DECLARAÇÃO DISCUTÍVEL:** `published_version` (`:8, 36`) chama o `git` e está declarado `pure`. O resultado depende só do git instalado, e o teste pula sem ele. Aceitável; só anoto.
5. **REDUNDÂNCIA PARCIAL:** `aylis-build/tests/build.rs::the_version_comes_from_the_latest_git_tag` e `published_version` montam um repositório git temporário e conferem a versão pela tag. Um confere o `git_tag`/`VersionInfo` (camada do build), o outro o `Project::published_version` e a mensagem sem tag (camada do projeto). Ficam como estão.
6. **ARQUIVOS PEQUENOS QUE CABEM NUM GRUPO:** `blend_compositor` (19 linhas), `system_roots` (33), `version` (21), `desktop_shell` (27), `stroke_svg_import` (40), `published_version`, `publish_options`. Cada um é um executável que linka o aylis-project com o aylis-controls.

#### Agrupamentos propostos

- **settings** (`settings/main.rs`): blend_compositor, system_roots, theme_inheritance, version, published_version, publish_options, desktop_shell. São 7 em 1, todos sobre campos do `.aylisproj` e da publicação. Ganho: 6 executáveis, e as declarações saem de "sem declaração" para `pure`. Risco: baixo. Cada teste usa pasta temporária própria (conferir os nomes com pid + nome do teste).
- **examples** (`examples/main.rs`): `check::the_example_projects_have_no_errors`, `paths::the_examples_have_no_absolute_paths` e `examples_typed_access`. Uma declaração (`examples`) para os três. Ganho: 1-2 executáveis. Risco: separar o `check.rs` em dois (os planted defects ficam onde estão).
- **icons** (`icons/main.rs`): stroke_svg_import + typed_icons + assets (ícones do projeto). Ganho: 2 executáveis.

---

### aylis-build

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| build | 14 | Empacotar os arquivos, `.res` com versão, `.ico`, tag do git, bundle web | 1,2 s; declarado `pure`, mas **compila projeto** (`cargo build --offline`, `:106`), abre o **PowerShell** (`:115`) e o **git** | — |
| icon_pack_headers | 1 | `add_icons` mantém os cabeçalhos `# stroke:` | 0,3 s | — |
| lib | 1 | Unidade | 0,3 s | — |

#### Achados

1. **DECLARAÇÃO:** `aylis-build/build` está `pure`, mas `windows_reads_the_version_of_a_linked_exe` (`build.rs:96`) compila um projeto pequeno com o cargo e lê a versão pelo PowerShell. Como `pure`, roda de novo só quando o executável muda. Isso é aceitável, porque o resultado depende só do toolchain. Anoto porque contradiz a regra de "always" usada no `aylis-tools`.
2. **AGRUPÁVEL:** `icon_pack_headers` (19 linhas, 1 teste) pode virar um módulo do `build`. Ganho: 1 executável. Risco: nenhum.

---

### aylis-migrate e aylis-ide-web

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-migrate/bin:aylis-migrate | 2 | Renomear palavras inteiras; projeto no formato atual sem nada a fazer | 0,9 s; lê `examples/ProcessamentoAssincrono` | — |
| aylis-ide-web/lib | 0 | nada | 0,3 s; compila um executável de teste vazio | — |

Achado: `aylis-ide-web/lib` sem testes → `test = false` no `[lib]` (ver aylis-ide, achado 4).

---

### Resumo desta parte

1. **Projetos de teste em pasta fixa, sem pid e sem apagar** (`aylis-tools/project_kinds` 279 s + `prelude_names` 51 s): o caminho por pid, o `remove_dir_all` no fim e o `opt-level = 2` de projeto fora da árvore levam, provavelmente, o `cleanup` a tirar as unidades otimizadas do Aylis, que voltam a compilar em toda rodada. Com o projeto vivo, o `Cargo.lock` do workspace e o `target` reaproveitado, o ganho provável é a maior parte dos 330 s. Para confirmar, comparar o `.aylis-index.json` antes e depois de uma rodada.
2. **`aylis-tools/apps` (311 s):** um só `aylis-host` compilado (o Pascal usa o `coverage_host()`) e tempo por teste para achar o que domina (provavelmente o C# com `dotnet-coverage`, que roda o roteiro 2× de propósito). O caso puro (`every_app_has_all_languages...`) pode sair do always.
3. **aylis-ide de 45 para cerca de 14 executáveis** (designer, mcp, code_editor, project_screens, headless, manual) e `test = false` no `bin:aylis-ide` e no `aylis-ide-web/lib`, que têm 0 testes. O ganho está na compilação: cerca de 31 links da IDE inteira a menos a cada mudança no aylis-ide. Ficam separados de propósito o `options_sources` e o `toolpacks` (`set_var`) e o `scroll_gpu` (`harness = false`).
4. **Declarações:**
   - sem declaração (rodam sempre): `aylis-ide/backdrop`, `headless_port`, `linemarks`, `mcp_api`; `aylis-project/blend_compositor`, `rename_project`, `system_roots`, `theme_inheritance`; `aylis-tools/static_crt`;
   - "always" que não precisa: `aylis-tools/environment` (usa `quiet_target`) e `aylis-ide/scroll_gpu` (volta na hora sem a variável);
   - always por 1-2 testes: `aylis-tools/tools` e `aylis-project/sync_hand_edits`.

   Juntas, cerca de 25 s por rodada sem mudança.
5. **`aylis-tools/lib` (257 testes, always, 11,7 s):** separar os que leem o repositório (lint, translations, installer, ide_package) e os que abrem ferramentas (d8, WiX, ISCC/makensis, makecab, PowerShell, PING, cargo, node, registro) em alvos próprios, deixando o lib `pure`. Também: `docs_fresh` gera as ~275 páginas uma vez em vez de duas (~5 s), e o `dap` compila o programa Rust repetido uma vez só.

## Levantamento dos testes: aylis-api, aylis-db, aylis-media, aylis-providers, aylis (fachada) e exemplos

Escopo: 115 alvos, que somam **167,9 s** de execução na rodada de 19/12. O custo de
compilar e ligar não está nesses números, e é o maior neste escopo: cada arquivo em `tests/` liga um
executável próprio. Os executáveis da fachada `aylis` levam todas as features padrão (3D/wgpu, mídia,
WebView, Skia, docview, API...). Os da `aylis-media` levam, pelas dev-dependencies, o
`aylis-platform-winit` com d2d, o `aylis-skia` e o `aylis-d2d`. Os dos exemplos levam o app inteiro.

Duas regras do `test-all` (`crates/aylis-tools/src/test_all.rs:257-260` e `:659-662`) pesam muito
aqui:
- alvo **sem declaração** ou com `always` nunca vem do cache (`key` devolve `None`);
- esses alvos vão para a fila **serial** do fim, um por vez. Os alvos de um mesmo pacote também rodam
  um depois do outro, então o tempo de um pacote é a **soma** dos alvos dele.

Legenda de custo: o número é o tempo real da rodada de 19/12; depois vêm as marcas.

---

### aylis-api

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-api/auth | 9 | sessões JWT (renovar, sair, token roubado), provedor OpenID de mentira | 3,1 s; rede/porta (1 servidor por teste, ~11 no total), sleep 1,1 s (`auth.rs:119`), 16 e 32 threads concorrentes | auditoria da autenticação |
| aylis-api/cache | 7 | `cache_time`: por usuário, pedidos iguais juntos, 304, limpeza entre cópias | 2,8 s; rede/porta (~10 servidores), sleep 350 ms (`cache.rs:160`), handler com sleep de 100 ms (`cache.rs:43`), mede tempo (`cache.rs:131`) | — |
| aylis-api/database | 9 | a API com banco de verdade (triggers, pool, duas cópias, métricas, avisos) | 0,9 s; `always`, mas **pula** sem `AYLIS_TEST_*` (nesta máquina: link + 0,9 s, sempre na fila serial); com bancos: sleeps de 300/400 ms e de 2,5 s (`database.rs:415`) | — |
| aylis-api/files | 7 | `ApiFiles`: pasta, memória, assets, link para fora | 0,7 s; rede/porta (~9 servidores), disco temporário | — |
| aylis-api/https | 4 | HTTP/1.1 e HTTP/2 na mesma porta, TLS errado, parada | 1,1 s; rede/porta, certificado rcgen, disco temporário, sleeps de 400 e 200 ms | — |
| aylis-api/legacy | 9 | API antiga: maiúsculas, `%2F`, nomes de formulário com ponto, vários métodos | 0,9 s; rede/porta (~12 servidores) | relatado por um app |
| aylis-api/lib | 36 | unidades: cache, form multipart, histórico, openapi, openid, live, store... | **8,8 s**; `always` por causa de 3 testes do `store.rs` que usam bancos; `what_a_copy_that_died_was_holding` dorme ~7,8 s por banco (`src/store.rs:690-740`, `SHORT` = 1,5 s) | — |
| aylis-api/limits | 11 | um por vez, por valor, por minuto, repetição, métricas, duas cópias | 3,2 s; rede/porta (~15 servidores), sleeps de 450 e 800 ms (`limits.rs:131`, `:232`), mede tempo (`>= 590 ms`, `limits.rs:124`) | — |
| aylis-api/live | 8 | WebSocket e SSE: conversa, limites, quem não lê, sessão que acaba | **10,9 s**; rede/porta; **sleep de 6,5 s** (`live.rs:380`) mais a espera do token vencido (até mais 5 s): o servidor confere as credenciais de 5 em 5 s (`src/server.rs:803`, `CREDENTIALS_EVERY`) | — |
| aylis-api/load | 6 (+8 ignorados) | carga: respostas certas, arquivos aos pedaços, upload cortado, cliente que não lê | 3,2 s; rede/porta, tokio; as medições ficam `#[ignore = "medição: em release, uma por vez"]` | — |
| aylis-api/requests | 9 | proxy confiável, número do pedido, gzip, multipart, health, limite somado das cópias | 3,2 s; rede/porta (~13 servidores), 2×150 + 230 pedidos em série (`requests.rs:305-327`) | — |
| aylis-api/server | 22 | o pedido conferido, CORS, chaves, log, documentação, estatísticas | 1,8 s; rede/porta (~25 servidores), `set_var` (`server.rs:66`, `:465`) | — |
| aylis-api/tables | 5 | `ApiTable` com `ClientDataSet` de verdade | 0,8 s; `always` (bancos pelas variáveis; sem elas, só SQLite) | — |
| aylis-api/tasks | 4 | `ApiTask`: roda, não se atropela, refresh, uma cópia por segundo | **7,6 s**; sleeps de 2,3 s, 1,5 s, 0,3 s e 2,1 s (`tasks.rs:84`, `:96`, `:115-117`), `every: 1000` com espera de 3 a 6 execuções, SQLite temporário | — |

Os alvos `pure` do pacote rodam em série e somam **38,5 s**. Só `live` + `tasks` dão 18,5 s, e quase
tudo isso é espera de relógio.

#### Achados

- **INEFICIENTE (sleep fixo preso a constante do servidor)**: `live.rs:380` dorme 6,5 s porque a
  conferência das credenciais roda de 5 em 5 s (`src/server.rs:803`). Depois disso,
  `end(&mut c)` (`live.rs:387`) ainda espera o próximo ciclo para o token vencido. É o maior tempo do
  pacote (10,9 s). Tornar o intervalo configurável só para teste (um campo interno ou uma propriedade
  `credentials_check`, que nasce com 5 s) deixaria o teste em menos de 1 s, sem mudar o que ele confere.
- **INEFICIENTE**: `tasks.rs` usa o `every` mínimo de 1000 ms (`tasks.rs:37`). Com isso:
  - `a_slow_task_does_not_run_over_itself...` dorme 2,3 s por execução, com 2 execuções, mais 1,5 s
    "parado, nenhuma começa" (`:96`);
  - `refresh_reads_the_tasks_again...` espera 2,1 s para provar que não rodou (`:117`);
  - `every_time_runs_in_one_copy_only` espera 6 segundos de relógio diferentes (`:152`), e isso é
    inerente: ele confere "uma por segundo".

  Com um `every` menor nos testes (se o componente aceitar, ou um relógio injetável), dá para reduzir
  para cerca de 1/3. Provável.
- **INEFICIENTE + classificação**: `src/store.rs` tem 3 testes com bancos
  (`what_a_copy_that_died_was_holding`, `notices_reach_every_copy_once_and_in_order`,
  `old_metrics_leave`, a partir de `:690`; `#[path = "../../aylis-db/tests/support/mod.rs"]` em
  `:678`). Por causa deles, o `lib` inteiro, com 36 testes, é `always`: nunca vem do cache e vai para a
  fila serial. Só o primeiro dorme ~7,8 s por banco (0,75×2 + 0,15 + 1,65 + 3,0 + 1,5 s). Movê-los
  para `tests/database.rs` (que já é `always`), deixando o `lib` como `pure`, tira **8,8 s de toda
  rodada** sem mexer no código. A ressalva é que eles usam itens privados do `store` (`DbStore`,
  `Cursor`), que teriam de ficar `pub(crate)` com um `#[doc(hidden)] pub` de teste ou continuar num
  módulo `#[cfg(test)]`. Alternativa sem mexer na visibilidade: um alvo de teste só com eles, `[lib]`
  sem eles.
- **INEFICIENTE (servidor por teste)**: há cerca de 110 `start(&mut ui)` nos 13 arquivos (cada um com um
  runtime tokio, porta 0 e `run_timers`). Ligar o servidor custa pouco (o `server` sobe ~25 em 1,8 s).
  Compartilhar um servidor entre testes **não** compensa: cada teste muda as propriedades do
  `ApiServer`, das rotas e dos limites, e o isolamento (contadores de limite, cache, sessões) é o que
  ele confere. O custo real está nos sleeps e no link.
- **INEFICIENTE (helpers repetidos)**: `files.rs:38`, `requests.rs:43` e `server.rs:31` reescrevem cada
  um o seu `send` com `TcpStream`, apesar do `support::send` (`tests/support/mod.rs:34`). É só código
  duplicado, sem efeito no tempo.
- **SOBREPOSIÇÃO PARCIAL (não redundante)**: `server::limits` (`server.rs:177`: `max_body`,
  `request_timeout` e `rate_limit` do servidor) × `limits.rs` (limites por rota) ×
  `requests::the_limit_of_the_server_counts_all_the_copies` (`requests.rs:305`). Conferem coisas
  diferentes; não há o que tirar.
- **`database` sem bancos**: os 9 testes pulam (`AYLIS_TEST_*` ausentes) e passam como `ok`. Mesmo
  assim, o alvo liga e roda na fila serial a cada rodada. Não é inútil, mas nesta máquina hoje é só
  custo de link.
- **Separação proposital**: `load.rs` deixa as medições como `#[ignore]` com motivo e pede
  `--test-threads=1` (`load.rs:9-11`). `database`/`tables` são `always` de propósito.

#### Agrupamentos propostos

1. **`tests/api/main.rs`** com `mod auth; mod cache; mod files; mod https; mod legacy; mod limits;
   mod live; mod load; mod requests; mod server; mod tasks;` (os 11 `pure`; o `support` vira
   `mod support;` uma vez só).
   - Ganho:
     - 10 executáveis a menos para ligar, cada um com hyper, tokio, rustls, os 4 drivers do
       `aylis-db` e o `aylis-controls-system`;
     - a execução deixa de ser a soma (38,5 s, em série no pacote) e passa a ser o mais lento em
       paralelo, por volta de 11 s (`live`), ou ~4 s com os sleeps acima corrigidos. Provável.
   - Risco:
     - libtest roda todos ao mesmo tempo: os testes com prazo superior (`server.rs:184` `< 5 s`,
       `requests.rs:305` pela contagem, `cache.rs:131`) podem ficar instáveis com 100+ threads de
       servidor ao mesmo tempo;
     - os `set_var` têm nomes distintos (`AYLIS_API_TEST_SECRET`, `AYLIS_API_TEST_STATS`;
       `AYLIS_TEST_API_SECRET`/`AYLIS_TEST_DOWN` ficam no grupo dos bancos), mas `set_var` em
       paralelo é `unsafe` no Rust 2024;
     - o comando das medições do `load` muda para `--test api load:: -- --ignored --test-threads=1`.
2. **`tests/api_banks/main.rs`** com `mod database; mod tables;` e os 3 testes de banco do `store.rs`
   (`always`).
   - Ganho: 1 executável a menos, e o `lib` passa a `pure` (8,8 s por rodada).
   - Risco: o `database` e o `tables` dividem os bancos de verdade (tabelas `t_api`); hoje já rodam em
     sequência no pacote. Em paralelo, teriam de usar nomes de tabela distintos ou um `Mutex` por banco.

---

### aylis-db

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-db/databases | 28 | a bateria em Postgres/MySQL/MariaDB/SQL Server: valores, erros, transações, pool, triggers, migrações, criptografia | 0,7 s; `always`; **pula tudo** sem `AYLIS_TEST_*` (`tests/support/mod.rs:80-86`); com bancos: sleeps de 1,2 s e 0,5 s (`databases.rs:677`, `:685`) por banco | docs/testes-do-banco.md |
| aylis-db/lib | 26 | SQL, valores, migrações, monitor, provedores | 0,7 s; barato | — |
| aylis-db/sqlite | 10 | o mesmo contrato no SQLite, em arquivo temporário | 1,2 s; disco temporário; `Drop` com sleep de 50 ms (`sqlite.rs:57`) | — |

#### Achados

- **SUÍTE PARALELA (manutenção, não tempo)**: `sqlite.rs` repete o contrato de `databases.rs` com os
  mesmos nomes:
  - `every_value_goes_and_comes_back`;
  - `each_error_has_its_kind`;
  - `all_or_nothing`;
  - `many_threads_writing(_lose_nothing)`;
  - `the_trigger_knows_who_is_calling`;
  - `a_slow_command_is_stopped`;
  - `wrong_place(_or_password)`.

  Não é redundante, porque é outro banco. Mas o `each_bank_and_sqlite` (`tests/support/mod.rs:97`) já
  existe e é usado pela `aylis-api`. Pôr o SQLite como mais um `Bank` no `each_bank` (com o
  `pick`/SQL dele) juntaria as duas suítes. O ganho é de manutenção (uma regra nova entra nos 5
  bancos de uma vez) e de 1 executável. Risco: as diferenças do SQLite (tipos, sem `kill`, sem
  procedures) viram `if bank == Sqlite`.
- **Custo só de link**: `databases` não roda nada nesta máquina e vai para a fila serial a cada
  rodada. Sem achado de lógica.

#### Agrupamentos propostos

- Juntar `databases` e `sqlite` num só executável. Ganho: 1 link. Risco: `sqlite` (`pure`) passaria a
  `always`, ou seja, sem cache. **Não recomendo** enquanto a classificação for por alvo; melhor deixar
  como está.

---

### aylis-media

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-media/audio_devices | 2 | entradas/saídas como registros, loopback sem o próprio app | 3,1 s; **FALHOU** na rodada; áudio real; sleep 1,2 s (`audio_devices.rs:132`); **sem declaração** | — |
| aylis-media/audio_outputs | 3 | várias saídas, loopback de cada saída, mixer | 1,7 s; áudio real; sleeps de 300, 800 e 2×150 ms | — |
| aylis-media/busy_windows | 0 (harness = false) | janelas, timers e 81 vídeos com a tela ocupada | **8,9 s**; **janela** na tela, 2 + 3 s de espera (`busy_windows.rs:69-71`), espera condicional de até 30 s; **sem declaração** | defeito de 01/12 (PostMessage) |
| aylis-media/camera | 1 | a primeira câmera dá quadros | 1,6 s; câmera | — |
| aylis-media/decoder_pool | 1 | o decodificador MF reaproveita os buffers | 0,8 s; `#[global_allocator]` próprio; **sem declaração** | arquivo próprio **de propósito** (conta as alocações do processo, `decoder_pool.rs:6`) |
| aylis-media/grade | 1 (+1 ignorado) | correção de cor GPU × CPU iguais | 0,6 s; GPU (MF + D3D); `#![cfg(windows)]`; **sem declaração** | decisão de 29/11 |
| aylis-media/http | 5 | som por endereço com `Range` | 0,9 s; servidor HTTP local (porta) | relatório do <app>, W11 |
| aylis-media/lib | 37 | unidades: grade, opus, mp4, ringtone, stretch... | 4,6 s; `capture.rs`/`sound.rs`/`audio.rs`/`mf.rs` têm sleeps | — |
| aylis-media/media | 15 | VideoPlayer: arquivo, WAV, decodificador registrado, fim, primeiro quadro, sink, MF, música | 3,6 s; MF, áudio real; sleeps de 150 a 250 ms (`media.rs:156`, `:457`, `:503`, `:617`, `:663`) | pedidos de um app (vários) |
| aylis-media/media_info | 1 | `MediaInfo` trocando de provedor de tags | 0,6 s; **sem declaração** | — |
| aylis-media/microphone | 1 | grava 1 s do microfone padrão em WAV | 1,4 s; microfone; sleep 1 s | — |
| aylis-media/players | 19 | casos de borda de players, Playlist, MediaInfo, MediaSession, espectro, mixer, Sound, Microphone | 1,6 s; áudio real; espera condicional | auditoria de 10/12 |
| aylis-media/rate | 2 | 2x com o tom preservado | 2,5 s; áudio real; mede tempo; sleeps de 500 e 600 ms; **sem declaração** | — |
| aylis-media/recording | 4 | MP4 incremental, YUV, microfone em 4 formatos com pausa, câmera + foto | **6,5 s**; microfone e câmera; **sleeps fixos de 500 ms × 3 × 4 formatos = 6 s** (`recording.rs:117-122`); **sem declaração** | — |
| aylis-media/repaint | 5 | quadros de câmera repintam só o player | 0,5 s; barato | relatado por um app (13/11) |
| aylis-media/session | 1 | MediaSession com serviço falso | 1,3 s | — |
| aylis-media/system | 1 | o decodificador do sistema abre o MP4 de teste | 0,6 s; MF/GStreamer | — |
| aylis-media/texture | 2 | o quadro como textura D3D e o caminho de pixels | 1,0 s; GPU; `#![cfg(windows)]` | relatório do <app>, W15 |
| aylis-media/video_mirror | 1 | `mirror` do VideoPlayer | 0,6 s; **sem declaração** | — |

`busy_ui_thread` e `opus_webm` têm `required-features` (`Cargo.toml:109-118`) e ficam fora do `test-all`
de propósito.

#### Achados

- **REDUNDANTE**: `microphone.rs` (`records_a_second_from_the_default_microphone`) abre o microfone
  padrão, grava ~1 s e salva em WAV. `recording.rs:106`
  (`the_microphone_pauses_and_records_in_each_format`) faz o mesmo com o WAV mono, e a pausa e os
  outros formatos a mais. Sobra só a faixa `(0.7..1.5).contains(&seconds)` e o tamanho mínimo
  (`microphone.rs:23-25`), que caberiam no `recording`. Tirar o `microphone.rs` economiza 1 executável
  e 1,4 s.
- **SOBREPOSIÇÃO**:
  - `camera.rs` (API crua `open_camera`/`next_frame`) × `recording.rs:166` (`CameraView` grava MP4 e
    tira foto). O segundo só passa se a câmera dá quadros, mas usa o componente. Manter os dois, num
    executável só;
  - `audio_devices.rs:11` (lista de entradas com o padrão) × `audio_outputs.rs:76` (a lista tem o
    loopback de cada saída). Partes diferentes da mesma lista: juntar no mesmo executável.
- **INEFICIENTE**: em `recording.rs:117-122`, cada formato grava 500 ms, pausa 500 ms e grava 500 ms,
  nos 4 formatos (6 s de sleep fixo). O que se confere é "o que entra pausado não fica" e o
  formato/canais. Com 150 ms por fase dá ~1,8 s. Provável que baste, se a conferência da duração
  aceitar.
- **INEFICIENTE**: `audio_devices.rs:132` toca o tom por 1,2 s fixos. Daria para esperar até o
  `tone_share` passar do limiar, com prazo.
- **FALHA**: `audio_devices` falhou na última rodada (1 de 2). Provavelmente o
  `the_exclude_self_loopback_does_not_hear_this_app` (`audio_devices.rs:136-137`: `share_all > 0.2`),
  que depende do volume e da saída da máquina. Não investiguei a saída.
- **DECLARAÇÃO**: `audio_devices`, `busy_windows`, `decoder_pool`, `grade`, `media_info`, `rate`,
  `recording` e `video_mirror` não têm declaração. Já rodam sempre e em série, como os `always`; falta
  o motivo (hardware, janela, GPU). `media_info` e `video_mirror` parecem `pure` (provável) e
  sairiam da fila serial.
- **Separação proposital**:
  - `decoder_pool` (alocador global);
  - `busy_windows` (`harness = false`: precisa da thread principal para o laço de janelas);
  - `busy_ui_thread` (mouse de verdade, só com feature).

  Manter os três.
- **Custo de link alto por alvo**: as dev-dependencies (`Cargo.toml:95-106`) põem o
  `aylis-platform-winit` (d2d), o `aylis-skia` e o `aylis-d2d` em **todos** os 18 executáveis de teste,
  mesmo nos que não pintam (`http`, `session`, `camera`, `microphone`).

#### Agrupamentos propostos

1. **`tests/devices/main.rs`** (hardware, `always`): `audio_devices`, `audio_outputs`, `camera`,
   `microphone` (ou só o `recording`, se o `microphone` sair), `recording`, `rate`, `players`,
   `media`, `system`, `texture`, `grade`.
   - Ganho: 10 executáveis a menos, com skia, d2d e winit em cada um.
   - Risco: hoje cada arquivo roda sozinho. Num executável, libtest roda em paralelo e os testes
     disputam a câmera (exclusiva), o microfone e a saída de áudio (o `rate` mede tempo, o
     `audio_devices` mede o loopback). Precisa de um `static DEVICE: Mutex<()>` no `main.rs`,
     tomado pelos testes de hardware. Uma falha de hardware (como a de hoje) passa a marcar o grupo
     todo como falho no relatório por alvo.
2. **`tests/media/main.rs`** (`pure`): `http`, `repaint`, `session`, `media_info`, `video_mirror`.
   - Ganho: 4 executáveis a menos, e o cache volta para os que hoje estão sem declaração.
   - Risco: baixo (porta 0, sem estado global).
3. Manter à parte: `decoder_pool`, `busy_windows` e `busy_ui_thread` (de propósito).

---

### aylis-providers

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-providers/csv | 7 | CSV exportado (separador, `\t`, fórmulas, NaN) e lido (BOM, "PK", 1252) | 0,6 s; **sem declaração** | — |
| aylis-providers/documents | 9 | PDF (Hayro), planilhas (Calamine), DOCX, zip bomb | 0,7 s; lê `crates/aylis-docview/tests/data` | — |
| aylis-providers/events | 5 | `EventStreamClient` contra servidor local | 1,7 s; porta; espera condicional; mede tempo (`events.rs:128`, `:181`) | — |
| aylis-providers/lib | 25 | códigos de barras, calamine, office_text, api_client, proxy | 0,5 s | — |
| aylis-providers/net | 11 | `HttpClient` e `WebSocketClient`: método, redirecionamento, limites, download, proxy, progresso | **4,0 s**; porta; servidor com sleep de 3 s para o prazo (`net.rs:82`), espera de até 15 s pelo backoff (`net.rs:363`); **sem declaração** | issues 6 e 17 do GitHub |
| aylis-providers/ocr | 3 (+1 no Windows) | `TextRecognizer` com provedor falso e `WindowsOcr` real | 0,8 s; OCR do sistema; **sem declaração** | — |
| aylis-providers/ocr_macos | 0 | Vision do macOS | 0,3 s; `#![cfg(target_os = "macos")]` e `#[ignore]`: no Windows é um **executável vazio**; **sem declaração** | precisa de Mac |
| aylis-providers/office | 3 | `OfficeConverter` (LibreOffice por processo) | 0,4 s; processo, se instalado | — |
| aylis-providers/ole | 7 | `OleObject` com programa falso | 0,9 s | — |
| aylis-providers/pdf | 2 | krilla com a fonte embutida, página acima do limite | 0,9 s | decidido em 15/11 |
| aylis-providers/providers | 8 | export CSV/XLSX, códigos de barras, mapa | 0,6 s | itens 23 e 25 |
| aylis-providers/spell | 5 | `spell_provider`, lista de palavras, Hunspell | 0,6 s; lê `tests/dictionaries`; **sem declaração** | 09/12 |
| aylis-providers/update | 8 | manifesto, versões, SHA-256, assinatura, troca do `.exe` | 0,5 s; disco temporário | — |
| aylis-providers/websocket | 1 | endereço recusado não reconecta | **2,0 s**; `pump(&mut ui, 1.5)` fixo (`websocket.rs:37`); **sem declaração** | — |
| aylis-providers/wmi | 8 | `WmiQuery` com WMI falso | 0,6 s | — |

#### Achados

- **SOBREPOSIÇÃO + arquivo pequeno**: `websocket.rs` tem 1 teste. O que ele confere (o `ws://` para
  fora não entra no laço de reconexão) fica ao lado de
  `net.rs:353 the_websocket_client_backs_off_and_refuses_insecure_urls`, que já recusa o
  `ws://example.com` (mas com `auto_reconnect: false`, então não prova a falta de laço). Mover o teste
  para dentro do `net.rs` economiza 1 executável. O `pump` fixo de 1,5 s com `reconnect_delay` de
  100 ms poderia ser de 0,5 s (5 ciclos) sem perder o sentido. Provável.
- **INÚTIL NESTA PLATAFORMA**: `ocr_macos.rs` vira um executável com 0 testes no Windows (link +
  0,3 s, sem cache). Como `#[cfg(target_os = "macos")] mod macos { ... }` dentro do `ocr.rs`, some o
  alvo.
- **SOBREPOSIÇÃO PEQUENA**: leitura de CSV em três lugares:
  - `csv.rs:71-91` (`sheets_read_*`);
  - `documents.rs:79` (`csv_is_read_without_styles`);
  - `src/docs/calamine_sheets.rs:525` (`csv_with_quotes_and_semicolons`).

  Casos diferentes (BOM, PK, 1252 × estilos × aspas). Não tirar; só juntar no mesmo executável.
- **DECLARAÇÃO**: `csv`, `net`, `ocr`, `ocr_macos`, `spell` e `websocket` não têm declaração: rodam
  em série a cada rodada (8,3 s somados).
  - `csv`, `net` e `websocket` parecem `pure` (só `127.0.0.1` e memória). Provável.
  - `spell` lê `crates/aylis-providers/tests/dictionaries`.
  - `ocr` usa o OCR do Windows (`always`).

#### Agrupamentos propostos

1. **`tests/providers/main.rs`** com `csv`, `documents`, `ole`, `pdf`, `providers`, `spell`, `update`,
   `wmi`, `office` e `ocr` (+ `ocr_macos` como módulo `cfg`).
   - Ganho: 9 executáveis a menos, cada um com krilla, calamine, hayro, hunspell, rust_xlsxwriter etc.
   - Risco: baixo. A declaração do grupo vira a união das pastas lidas (`aylis-docview/tests/data`,
     `tests/dictionaries`); o `ocr` real puxaria o grupo para `always`. Por isso, deixar o teste do
     `WindowsOcr` no grupo de rede ou num módulo à parte.
2. **`tests/net/main.rs`** com `net`, `events` e `websocket`.
   - Ganho: 2 executáveis a menos e execução em paralelo (hoje 4,0 + 1,7 + 2,0 s em série).
   - Risco: os testes que medem tempo (`events.rs:128`, `:181`; `net.rs:220`) com mais threads ao
     mesmo tempo.

---

### aylis (fachada: crates/aylis/tests e src)

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis/application_hook | 2 | classe registrada no gancho antes dos forms do início | 0,7 s; **sem declaração** | — |
| aylis/blend | 5 | `blend_mode` igual no Skia e no Direct2D, pintura por parte | 1,1 s; d2d | marca d'água em `difference` |
| aylis/catalog_enums | 1 | enums do catálogo no `prelude` | 0,4 s | — |
| aylis/classes | 3 | listas de classes do `aylis-build` = `register_all`; cada `aylis::classes::X` | 0,7 s; ~297 `Ui::new` | regra "classe nova completa" |
| aylis/color_edit | 1 | `ColorEdit` no `Headless`, pintura por parte | 0,9 s; **sem declaração** | — |
| aylis/colors_and_fonts | 2 | cores e fonte próprias em **toda classe** | 0,7 s | — |
| aylis/combo_search | 3 | busca do `ComboBox`, pintura por parte | 0,9 s; **sem declaração** | — |
| aylis/focus_every_class | 1 | foco, teclas e desligado em **toda classe** | 0,9 s; **sem declaração** | auditoria N2 (10/12) |
| aylis/headless | 6 | `aylis::headless`: clicar, digitar, foto (também d2d), conferência da pintura por parte | 0,7 s | relatório do <app>, B04 |
| aylis/lib | 3 | unidades da fachada | 0,3 s | — |
| aylis/manual | 2 | o exemplo de docs/criar-componente.md compila e roda | 0,7 s | — |
| aylis/no_delphi | 1 | nenhuma menção às ferramentas que o autor pediu para tirar (decidido em 14/11) | **3,5 s**; `always`; percorre `crates`, `clients`, `examples`, `resources` e `docs` no OneDrive; **só usa `std`** | decidido em 14/11 |
| aylis/password_never_leaves | 1 | a senha de **toda classe** não sai pelo protocolo, MCP nem gravação | 0,9 s; porta (McpServer); **FALHOU** na rodada | auditoria N3 |
| aylis/popups | 8 | serviço de popup em toda classe que abre camada | 1,1 s; **sem declaração** | — |
| aylis/prop_limits | 11 | valores extremos em **toda propriedade de toda classe**, mais 10 casos pontuais | **12,1 s**; um teste só percorre tudo em série (`prop_limits.rs:122-175`); **sem declaração** | auditoria N7 |
| aylis/readmes | 1 | README e `readme =` em cada crate publicado | 0,3 s; `always`; **só usa `std`** | crates.io |
| aylis/samples | 2 | conteúdo de exemplo (ReportPreview, Sankey/waffle) | 0,7 s | — |
| aylis/system_components | 16 | Timer, MessageDialog, Tray, LocalStorage, Updater, Permissions, Clipboard, OLE, McpServer | 0,7 s; porta (MCP); **sem declaração** | auditoria de 10/12 |

#### Achados

- **CUSTO DE LINK (o maior do escopo)**: são 17 executáveis, e cada um liga a fachada com as features
  padrão (`crates/aylis/Cargo.toml:15`: ui, data, providers, pdf, media, markdown, vector, webview,
  3d, docview, hunspell, tray, remote, mcp, api, http, websocket, update, skia...). A execução soma
  27,3 s, mas o link de 17 executáveis desse tamanho provavelmente pesa mais (não medido).
- **INEFICIENTE**: `prop_limits.rs:122` é um único `#[test]` que percorre todas as classes, todas as
  propriedades e todos os valores extremos, com layout, pintura, teclas e clique, numa thread só
  (12,1 s, o maior alvo do escopo). Dividir por família ou por fatia da lista de classes (vários
  `#[test]` que chamam a mesma função com uma faixa) deixaria o libtest rodar em paralelo. O gancho de
  pânico já filtra pela thread (`prop_limits.rs:41-54`, `PANICS` com `thread::current().id()`), então
  a divisão é segura. Ganho provável: de 12 s para 2 a 4 s.
- **DECLARAÇÃO (ganho imediato)**: `application_hook`, `color_edit`, `combo_search`,
  `focus_every_class`, `popups`, `prop_limits` e `system_components` não têm declaração: rodam a cada
  rodada, em série, somando **17,3 s** (12,1 s só do `prop_limits`). Pelo código, parecem `pure`
  (provável).
  - Conferir o `LocalStorage` do `system_components.rs:235`, que pode gravar no disco do usuário.
  - O `McpServer` só usa `127.0.0.1`.
- **TESTE NO LUGAR ERRADO / SOBREPOSIÇÃO**:
  - `system_components.rs:261 updater_versions` testa `aylis::providers::update::{is_newer,
    valid_version, parse_manifest, safe_relative}`, as mesmas funções de
    `aylis-providers/tests/update.rs:35 newer_versions_follow_the_numbers_and_the_pre_releases`
    (`is_newer`). Os casos são diferentes (o `v` na frente, versões inválidas, nomes reservados do
    Windows), então é mover, não apagar;
  - `system_components.rs:330 ole_numbers` testa `aylis::providers::ole::number` e pertence a
    `aylis-providers/tests/ole.rs`.

  Assim, o que é do provedor roda sem ligar a fachada inteira.
- **SOBREPOSIÇÃO DE CENÁRIO (não redundante)**: `prop_limits`, `focus_every_class`, `colors_and_fonts`,
  `password_never_leaves` e `popups` montam "toda classe registrada" num `Ui` com `register_all`. Cada
  um confere outra regra; cabem no mesmo executável.
- **`no_delphi` e `readmes`**: só usam `std` (`no_delphi.rs:1-84`, `readmes.rs`) e não precisam do
  `aylis`, mas ligam a fachada inteira. Ver o agrupamento 2.
- **FALHA**: `password_never_leaves` falhou na rodada (0 de 1). Não investiguei (fora do pedido).

#### Agrupamentos propostos

1. **`crates/aylis/tests/framework/main.rs`** com `mod application_hook; mod blend; mod catalog_enums;
   mod classes; mod color_edit; mod colors_and_fonts; mod combo_search; mod focus_every_class;
   mod headless; mod manual; mod password_never_leaves; mod popups; mod prop_limits; mod samples;
   mod system_components;`.
   - Ganho: 14 links da fachada inteira a menos; os 15 rodam em paralelo (hoje em série no pacote).
   - Risco:
     - o gancho de pânico global do `prop_limits` (já filtrado por thread);
     - `blend`/`headless` com Direct2D em várias threads (COM por thread: provavelmente ok);
     - o `password_never_leaves` e o MCP do `system_components` sobem servidores (porta 0 ou fixa:
       conferir);
     - hoje um alvo que falha (`password_never_leaves`) marca só ele. No grupo, o relatório por alvo
       marca o grupo, e o `medicoes/testes.json` passa a mostrar a falha pelo nome do teste.
2. **"Conferências do repositório"**: `no_delphi` + `readmes` num executável só, **fora** da fachada.
   - Opções: um crate leve sem dependências (por exemplo `tests` de um crate pequeno como o
     `aylis-migrate`) ou `crates/aylis/tests/repo/main.rs`, este último ainda ligando a fachada.
   - Ganho: 1 a 2 links da fachada a menos; os dois são `always` e de leitura de disco, então ficam
     na mesma declaração.
   - Candidatos de outros escopos para o mesmo executável, a conferir pelas outras sessões:
     `aylis-project/tests/examples_typed_access.rs` e `aylis-ide/tests/docs_fresh.rs` (provável).
   - Risco: nenhum de estado. A declaração vira uma só (`always`).

---

### Exemplos (examples/*/rust e examples/pacotes)

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| abas/arrastar | 1 | aba arrancada abre outra instância e volta | 0,7 s; lê `examples/Abas` | — |
| anexos/attachments | 6 | o servidor de verdade (o executável) pela rede | 3,9 s; **processo** (um `anexos` por teste, `attachments.rs:67`), porta, disco temporário; `always` | — |
| anexos/client_app | 2 | o cliente gerado (a tela do AnexosApp) e o cliente TypeScript no Bun | 2,0 s; processo, porta, Bun (pula sem ele); `always` | — |
| calculadora/motor | 5 | as contas da calculadora | 0,7 s; puro | — |
| counter-button-aylis/lib | 1 | o botão do tutorial | 0,5 s | — |
| docs_usage/usage | 53 | os exemplos de uso da documentação, sem janela | 1,0 s; lê `examples/DocsUsage` | — |
| galeria/galeria | 1 | um cartão por componente, a busca filtra | 0,9 s | — |
| landing/documentacao | 4 | a documentação em página inteira: navegação, busca, celular | 1,4 s; lê `examples/Landing` | 05/11, 07/11, 11/11 |
| landing/lib | 4 | funções puras do `documentacao.rs` (títulos traduzidos, imagens, marcas, demo) | 0,4 s | — |
| landing/pagina | 3 | a landing carrega, vira celular, rolagem e menu do topo | 1,0 s; lê `examples/Landing` | — |
| marca_dagua/marca | 4 | o texto da marca d'água em linhas, xadrez e número da célula | 0,5 s; **sem declaração** | — |
| medidor-aylis/lib | 1 | o pacote de exemplo | 0,3 s | — |
| ola_nome/saudar | 1 | o tutorial "Seu primeiro projeto" | 0,7 s | — |
| player/seek_bar | 1 | a barra de reprodução com música de verdade | 0,7 s; áudio real; sleeps fixos de 600 e 300 ms (`seek_bar.rs:62`, `:76`); `always` | — |
| relatorios/relatorios | 2 | os dois relatórios e o PDF | 1,9 s | — |
| **31 alvos `bin:*` e `lib` com 0 testes** | 0 | nada | 0,4 a 0,8 s cada (~15 s somados) + **31 links do app inteiro** | — |

Os 31 alvos vazios:
- `bin:` e `lib` de abas, anexos, anexos_app, calculadora, docs_usage, estresse3_d, galeria,
  grade_gigante, ibge, marca_dagua, ola_nome, paint, player, relatorios e teste_aparelho;
- `landing/bin:landing`.

#### Achados

- **INÚTIL (o maior do escopo em nº de alvos)**: 31 executáveis de teste sem nenhum teste. Cada `[lib]`
  e cada `[[bin]]` de exemplo vira um executável de teste que liga o app inteiro (a fachada `aylis`
  com `ui` + `d2d`) só para rodar o harness vazio. Com `test = false` no `[[bin]]` e no `[lib]` (e
  `doctest = false` no `[lib]`, já que os `lib.rs` gerados não têm exemplos de documentação),
  somem os 31 links e ~15 s de execução.
  - O `CARGO_BIN_EXE_anexos` dos testes do Anexos continua valendo: `test = false` não impede o
    binário de ser compilado para os testes de integração.
  - O `doctest = false` também tira o rustdoc desses crates do `workspace/doc`, que é de outro escopo
    (provável ganho).
- **Onde mudar**: os `Cargo.toml` dos exemplos são escritos pelo gerador
  (`crates/aylis-project/src/codegen.rs:983-1002`, as seções `[lib]`/`[[bin]]` por tipo de projeto, e
  `:1981`). A mudança é no gerador, com o `GENERATOR_VERSION` subindo (CLAUDE.md), o que vale também
  para os projetos dos usuários.
  - **Exceção**: o Landing tem 4 testes no `src/forms/documentacao.rs:623-666` (`landing/lib`), então
    ou o `[lib]` dele mantém `test = true`, ou esses 4 vão para `tests/documentacao.rs`. Mas eles
    usam funções privadas (`titulo_na_traducao`, `imagens_do_projeto`, `sem_marcas`, `demo_de`).
  - Os pacotes (`BotaoContador`, `Medidor`) têm o teste no `lib.rs`: manter.
- **DECLARAÇÃO**: `marca_dagua/marca`, `marca_dagua/lib` e `marca_dagua/bin:marca_dagua` não têm
  declaração e rodam sempre. São puros (`marca.rs` só testa funções de texto): `pure`.
- **ARQUIVO PEQUENO**: `calculadora/motor` (5 testes de `src/motor.rs`) e `marca_dagua/marca` (4 testes
  de funções puras) poderiam ser `#[cfg(test)]` no próprio `src`. Mas aí o `[lib]` precisaria do teste
  ligado, e o número de executáveis fica igual. Sem ganho, a menos que o `lib` fique sem teste; deixar
  como está.
- **INEFICIENTE (pequeno)**: `player/seek_bar` dorme 600 + 300 ms fixos (`seek_bar.rs:62`, `:76`) para
  o áudio andar. É inerente ao que se confere (a posição andou), e o custo é baixo.
- **Fora do workspace**: o `ERP/rust` (excluído de propósito, comentário no `Cargo.toml` da raiz) e o
  `RevisaoComponentes` não aparecem no `medicoes/testes.json`.

#### Agrupamentos propostos

1. `landing/documentacao` + `landing/pagina` → `tests/landing/main.rs`.
   - Ganho: 1 link do app Landing (o maior dos exemplos).
   - Risco: baixo; os dois leem `examples/Landing` e montam o form sem janela.
2. `anexos/attachments` + `anexos/client_app` → um executável.
   - Ganho: 1 link; os dois já são `always` e ligam o mesmo `anexos`.
   - Risco: cada teste sobe o próprio processo com a sua pasta, e em paralelo isso pesa (Bun + 7
     servidores), mas hoje já rodam um depois do outro.
3. **`test = false`/`doctest = false` no gerador**: o ganho maior desta seção (acima).

---

### Resumo desta parte

1. **31 executáveis vazios nos exemplos** (`bin:*` e `lib` sem testes): `test = false` (e
   `doctest = false` no `[lib]`) no gerador (`aylis-project/src/codegen.rs:983-1002`, subindo o
   `GENERATOR_VERSION`). São 31 links do app inteiro a menos e ~15 s de execução. A exceção é o
   `landing/lib`, que tem 4 testes.
2. **Fachada `aylis`: 17 executáveis com todas as features** → 2: `framework/main.rs` com 15 módulos e
   "conferências do repositório" (`no_delphi` + `readmes`, que só usam `std`, de preferência fora da
   fachada). São 15 ou 16 links da fachada inteira a menos.
   - Junto: dividir o `prop_limits` (12,1 s, um `#[test]` só) em fatias paralelas;
   - e declarar os 7 alvos sem declaração (17,3 s em série a cada rodada).
3. **`aylis-api`: 13 executáveis** → 2 (`api` com os 11 `pure`, `api_banks` com `database`, `tables` e
   os 3 testes de banco do `store.rs`).
   - Com isso, o `lib` deixa de ser `always`: 8,8 s a menos por rodada, porque o `store.rs` dorme
     ~7,8 s;
   - o pacote passa de 38,5 s em série para ~11 s em paralelo;
   - os sleeps presos a constantes do servidor (`live.rs:380`: 6,5 s pelo `CREDENTIALS_EVERY` de 5 s;
     `tasks.rs` com `every` de 1 s) são os próximos ~15 s.
4. **`aylis-media`: 18 executáveis com winit, d2d e skia nas dev-deps** → ~5 (`devices` com `Mutex`
   para o hardware, `media` puro, e os 3 separados de propósito: `decoder_pool`, `busy_windows`,
   `busy_ui_thread`).
   - `microphone.rs` é redundante com `recording.rs:106`;
   - o `recording.rs:117-122` dorme 6 s fixos (pode ser ~1,8 s);
   - 8 alvos sem declaração.
5. **`aylis-providers`: 14 executáveis** → 2 (`providers` e `net`).
   - `websocket.rs` (1 teste, 1,5 s de `pump` fixo) vai para dentro do `net.rs`;
   - `ocr_macos.rs` é um executável vazio no Windows (vira módulo `cfg` do `ocr.rs`);
   - `updater_versions` e `ole_numbers` saem da fachada (`system_components.rs:261`, `:330`) para os
     testes do provedor;
   - 6 alvos sem declaração (8,3 s em série a cada rodada).

## Levantamento dos testes: renderizadores, mídia vetorial, documentos, 3D, WebView, demos e doctests

Escopo: `aylis-d2d`, `aylis-skia`, `aylis-web`, `aylis-markdown`, `aylis-vector`, `aylis-docview`,
`aylis-3d`, `aylis-webview`, `aylis-demos`, `aylis-icons`, `aylis-accesskit-android` (a cópia em
`third_party/accesskit_android`) e `workspace/doc`. São 61 alvos. Os tempos vêm da rodada de 19/12
(a rodada de 19/12). Eles medem só a execução, sem a compilação e o link de cada executável.
Para quase todos os alvos daqui, o que pesa é o link: cada arquivo em `tests/` linka o crate e as
dependências de desenvolvimento usadas (`aylis-controls`, `aylis-skia`, `aylis-providers`, `aylis`
com todas as features...).

Dois fatos do `aylis-tool test-all` (`crates/aylis-tools/src/test_all.rs`) explicam boa parte do custo:

- **Alvo sem declaração roda sempre, e no fim, um por vez** (`test_all.rs:648-662`: `matches!(inputs, None | Some(Inputs::Always(_)))` vai para `serial`). No escopo há **20 alvos sem declaração**: 8 do d2d, 4 do skia, 5 do markdown, 2 do vector e o `aylis-web/web_canvas` nativo. Somam **≈13 s de fila serial a cada rodada**, mesmo sem mudança nenhuma. Nenhum deles lê arquivo em execução. O `color_glyphs` usa `include_bytes!` (lido na compilação). O `disk_images` grava só na pasta temporária. O `code_blocks_bench` só lê arquivo no teste `#[ignore]`. Todos podem ser `"pure"` no `resources/test-inputs.json`.
- **`workspace/doc` roda quase sempre.** A chave é a marca de **todos** os `/lib` (`test_all.rs:637-645`), então qualquer mudança em qualquer biblioteca refaz o `cargo test --doc --workspace` (27,4 s). Os do navegador (`browser:*`) também rodam sempre (`exe.browser.is_some()`, linha 661): mais 36,9 s.

---

### aylis-d2d

12 alvos e 29 testes rodando (mais 3 `#[ignore]` de medição). Todos são `#![cfg(windows)]`, menos o primeiro teste de `present.rs`.

| alvo | nº testes | o que cobre (1 linha) | custo | motivo |
|---|---|---|---|---|
| aylis-d2d/lib | 1 | `disjoint` (retângulos sobrepostos viram pedaços disjuntos), `src/compositor.rs:352` | 0,7 s; barato | apoio da pintura por parte na placa |
| aylis-d2d/blend_compositor | 5 | os dois compositores de mistura (efeito D2D × shader D3D11) contra o Skia em todos os modos, recortes, exclusion sem cópia, pintura por parte | 1,1 s; GPU; estado global (mutex `ONE_AT_A_TIME`); sem declaração | separado de propósito: "O compositor e o contador são do processo" (linha 10) |
| aylis-d2d/color_glyphs | 1 | `color_glyphs: false` desenha emoji com a Noto Emoji sem cor, igual no D2D e no Skia | 0,5 s; registra fonte no processo; sem declaração | separado de propósito: "a fonte registrada vale para o processo inteiro" (linha 3) |
| aylis-d2d/compare_skia | 4 (+1 ign.) | `letter_spacing`, `measure_text_wrapped` × `draw_text`, camada de opacidade com mistura dentro, xadrez tracejado; tudo D2D × Skia | 0,5 s; GPU indireto; sem declaração | item 70; pedido de marca d'água de um app |
| aylis-d2d/deep_color | 5 (+1 ign.) | saída de 10 bits e HDR: degradê, janela nos 3 modos de apresentar, imagem de 16 bits | 0,7 s; GPU; janela (escondida, fora da tela); sem declaração | `color_output = deep/hdr` |
| aylis-d2d/downscale | 2 (+1 ign.) | redução forte vira cinza liso; quadro de vídeo vai pelo linear | 0,3 s; sem declaração | item 155 |
| aylis-d2d/emoji_presentation | 1 | U+FE0F após `❤` sai colorido no D2D e no Skia, em 4 fontes | 0,5 s; sem declaração | defeito: coração preto |
| aylis-d2d/frame_reuse | 1 | quadros de vídeo reaproveitam o bitmap anterior; `frame_reuse_kb = 0` desliga | 0,3 s; janela; contador global | separado de propósito: "o contador de bitmaps criados é do processo inteiro" (linha 8) |
| aylis-d2d/images | 1 | bomba de imagem recusada pelo WIC; PNG normal decodifica | 0,6 s; barato | segurança |
| aylis-d2d/present | 3 | `PresentMode::parse`/`present_for`; janela no modo `composed`; cópia parcial mantém cada buffer inteiro nos 3 modos | 0,5 s; janela; GPU; estado global (`set_present`) | relato de um app (cursor congelando com MPO) |
| aylis-d2d/text_and_layers | 4 | símbolos de apresentação de texto, opacidade exata da camada, texto longo medido em blocos, emoji do Unicode 16/17 | 0,3 s; mede tempo (`< 3 s`, linha 106); sem declaração | itens 69 e 70; JSON minificado (29/11) |
| aylis-d2d/text_antialias | 1 | cinza por padrão, ClearType só sobre fundo opaco, por partes = inteira | 0,3 s; estado global; sem declaração | separado de propósito: "Um teste só: a opção é do processo" (linha 2) |

#### Achados

- **INEFICIENTE (sem declaração):** 8 dos 12 alvos não têm entrada no `test-inputs.json` (blend_compositor, color_glyphs, compare_skia, deep_color, downscale, emoji_presentation, text_and_layers, text_antialias), então rodam sempre e em série: ≈4,2 s por rodada. Nenhum lê arquivo em execução e todos podem ser `"pure"`. Os que dependem da placa (deep_color, blend_compositor) já se pulam sem GPU ("sem placa de vídeo: pulado"). Se o autor quiser que rodem sempre por causa do driver, o certo é `always` com motivo, não a falta de declaração.
- **REDUNDANTE/AGRUPÁVEL (o mesmo cenário em 3 lugares):** `present.rs:59` (`the_partial_copy_keeps_every_buffer_whole`), `deep_color.rs:46` (`a_deep_window_presents_by_parts_and_switches_back`) e `deep_color.rs:146` (`an_hdr_window_presents_by_parts`) fazem o mesmo. Cada um monta o vetor `expected` com o mesmo laço (as linhas 77-90, 59-72 e 159-172 são cópias), cria uma janela por modo de apresentar (`Window`, `Composition`, `Composed`) e confere o buffer de trás depois de cada quadro. Só muda o `ColorOutput` (Standard, Deep, Hdr). Dá para fazer um teste parametrizado por `ColorOutput`, com o laço de quadros numa função, e cair de 9 janelas criadas para 3, trocando a saída com `set_color_output` (que os próprios testes já conferem). Ganho em tempo: pequeno (<0,5 s). Ganho em código: ~80 linhas.
- **INEFICIENTE (leve):** `text_and_layers.rs:16`: `text()` cria um `D2dRenderer::new()` a cada chamada (≈17 chamadas no arquivo). O alvo leva 0,3 s, então só vale arrumar junto com o agrupamento.
- **INSTÁVEL (mede tempo):** `text_and_layers.rs:98-106` (`a_long_text_is_measured_in_blocks`) mede 40 prefixos de 2 MB e exige `< 3 s` em debug. Com a máquina carregada (várias sessões), pode falhar. Melhor conferir a propriedade (sem cópia por prefixo, por um contador) ou mover a parte do tempo para `#[ignore]`.
- **FORA DO LUGAR:** `present.rs:10` (`the_mode_is_read_from_the_form_or_the_project`) só testa `aylis_core::gpu::PresentMode::parse`/`present_for`. É o único teste do arquivo sem `cfg(windows)` e roda em todas as plataformas. É do `aylis-core` (teste de unidade em `gpu.rs`). Ele mexe no global `set_present`. Os outros testes do arquivo passam o modo explícito (`hwnd_target_with`), então não há corrida hoje.
- **Separação proposital (manter):** `frame_reuse`, `color_glyphs` e `text_antialias` (estado do processo, dito no doc comment). Junto deles, `blend_compositor`: ele troca o `set_blend_compositor` global, e `compare_skia`/`deep_color` usam `save_layer_blend` e `render_rgba_on_gpu`, que leem esse global. Juntar `blend_compositor` com eles exigiria pôr o mesmo mutex em todos.

#### Agrupamentos propostos

1. **`tests/render/main.rs`** com `mod images; mod emoji_presentation; mod text_and_layers; mod downscale; mod compare_skia; mod deep_color; mod present;`.
   - Ganho: 7 executáveis viram 1 (6 links a menos do d2d + skia + windows; provavelmente o maior ganho do crate, porque o link do Skia é grande). Execução quase igual (~3 s somados).
   - Risco: `present::the_mode_is_read...` mexe no `set_present` global. Melhor movê-lo para o `aylis-core` antes de juntar. Os testes de janela usam o modo explícito. `deep_color` e `present` criam janelas fora da tela em paralelo, o que já acontece hoje dentro de cada arquivo.
2. **Ficam separados**, por estado global: `frame_reuse`, `color_glyphs`, `text_antialias`, `blend_compositor`. Alternativa: um executável `tests/process_state/main.rs` com `harness = false` que roda os quatro em sequência numa `main`, restaurando cada global no fim. Ganho: mais 3 links. Risco: uma falha (pânico) interrompe os seguintes. A ordem importa: `color_glyphs` registra a fonte sem cor e não desfaz, então teria de vir por último.

---

### aylis-skia

7 alvos e 15 testes rodando (mais 1 `#[ignore]`).

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-skia/lib | 3 | `move_pixels` (rolagem por cópia) e `emoji_presentation_ranges` | 0,6 s; barato | rolagem por cópia; U+FE0F |
| aylis-skia/downscale | 2 (+1 ign.) | redução forte lisa; quadro de vídeo pelo linear | 0,4 s; sem declaração | item 155 |
| aylis-skia/frame_reuse | 1 | quadros sem cópia; `frame_reuse_kb = 0` copia | 0,4 s; contador global | separado de propósito: "o contador de cópias e o limite são do processo inteiro" (linha 7) |
| aylis-skia/images | 3 | `checked_size`, bomba de imagem, imagem de 16 bits | 0,7 s; barato | segurança |
| aylis-skia/text_and_layers | 3 | símbolos de texto, opacidade da camada, emoji novos | 0,5 s; sem declaração | itens 69/70 |
| aylis-skia/text_antialias | 1 | cinza/ClearType, por partes | 0,4 s; estado global; sem declaração | separado de propósito ("a opção é do processo") |
| aylis-skia/text_widths | 2 | medida guardada igual em qualquer cor e alinhamento; medir antes não muda o desenho | 0,5 s; sem declaração | grade de 1000 células (26/11) |

#### Achados

- **INEFICIENTE (sem declaração):** `downscale`, `text_and_layers`, `text_antialias` e `text_widths` rodam sempre e em série (≈1,8 s). Todos podem ser `"pure"`.
- **Cópias do d2d (proposital, por renderizador):** `skia/tests/text_and_layers.rs`, `downscale.rs` e `text_antialias.rs` são cópias linha a linha dos arquivos do d2d, trocando `D2dRenderer` por `SkiaRenderer`. No Skia, rodam em todas as plataformas, então não são inúteis. Mas a lógica podia ficar num módulo de conformidade só (`#[path = "../../aylis-skia/tests/common/conformance.rs"]` ou um crate de apoio de testes) chamado com cada renderizador. Ganha manutenção, não tempo.
- **Não é redundante:** `images::a_16_bit_image_is_drawn` (Skia CPU, 8 bits) × `d2d/deep_color::a_16_bit_image_keeps_its_tones...` (10 bits): são caminhos diferentes.

#### Agrupamentos propostos

1. **`tests/render/main.rs`** com `mod downscale; mod images; mod text_and_layers; mod text_widths;`. Ganho: 4 executáveis viram 1 (3 links do Skia a menos). Risco: baixo, porque nenhum mexe em global. O `images` usa `render_png` de 1.000.000 px, recusado antes de reservar memória.
2. **Ficam separados:** `frame_reuse` (contador do processo) e `text_antialias` (opção do processo).

---

### aylis-web

5 alvos: 3 nativos com **0 testes** e 2 no navegador.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-web/lib | 0 | nada (a biblioteca não tem `#[cfg(test)]`) | 0,5 s; executável vazio | — |
| aylis-web/http_download | 0 | nada no nativo (o arquivo é `#![cfg(target_arch = "wasm32")]`) | 0,3 s; executável vazio | — |
| aylis-web/web_canvas | 0 | nada no nativo (idem); **sem declaração** | 0,3 s; executável vazio, roda sempre e em série | — |
| aylis-web/browser:http_download | 1 | `HttpClient` com `save_to` sai pelo download do navegador; `max_response_size` | **5,6 s**; navegador (Edge/Chrome headless + CDP); servidor local; sempre | download na web |
| aylis-web/browser:web_canvas | 11 | Canvas 2D: recorte/máscara/padrão do SVG, `letter_spacing`, medida com quebra, emoji sem cor, `PaintCanvas`, transformações, sombra, painel em escala, pintura por parte × inteira com todas as classes, grade de 1000 textos | **31,3 s**; navegador; sempre; mede tempo (a grade) | as mesmas contas do D2D e do Skia; 26/11 |

#### Achados

- **INÚTIL (3 alvos vazios):** `aylis-web/lib`, `aylis-web/http_download` e `aylis-web/web_canvas` (nativos) compilam, linkam e rodam um executável com 0 testes a cada rodada. O último é "sem declaração", então roda sempre e em série. Correção: `[lib] test = false` no `crates/aylis-web/Cargo.toml` e, no `test_all.rs`, não montar os alvos nativos de `tests/` dos `BROWSER_PACKAGES` (eles só existem para o wasm). Alternativa: `autotests = false` com `[[test]]` explícitos, mas o Cargo não aceita `cfg` de alvo em `[[test]]`, então o filtro no `test_all` é mais simples.
- **INEFICIENTE (dois wasm, dois navegadores):** `http_download.rs` (1 teste, 5,6 s) é quase só o custo de subir o `wasm-bindgen-test-runner`, abrir o navegador sem janela e carregar o wasm. Como `mod` do mesmo wasm do `web_canvas`, economiza **~5 s por rodada** e um link de wasm, que linka `aylis-controls`, `aylis-providers[http]` e `aylis-vector`. Risco: o teste põe um `click` listener no `document` e o tira no fim. Os testes do `wasm-bindgen-test` rodam um por vez na página, então o risco é baixo. Uma falha no meio deixaria o listener, mas ele só faz `prevent_default` em cliques.
- **INEFICIENTE (o teste dominante, provável):** `web_canvas.rs:398` (`painting_only_the_damaged_area_gives_the_same_image_in_the_browser`) cria ~104 controles (8 × 13) num form de 1280 × 960. Para cada um, faz 4 passos, e cada passo pinta por parte **e** pinta o form inteiro (`paint_ui(..., None)`) com `getImageData` de 1280 × 960 × 4 bytes. São ~830 pinturas inteiras e ~1.660 leituras de 4,9 MB. É provavelmente a maior parte dos 31,3 s. Opções sem perder o motivo:
  - comparar só dentro da área danificada mais uma margem (`getImageData` da área, não do quadro);
  - pintar a referência inteira só quando houve dano (já é assim no `partial`, mas `full` é pintado sempre, linha ~446);
  - usar um form menor (as linhas que cabem em 640 × 480) e repetir a grade em lotes.
- **INSTÁVEL (mede tempo):** `web_canvas.rs:470` (`a_grid_of_a_thousand_different_texts`) compara o custo por célula de 256 e 1000 células (`per_cell[1] < per_cell[0] * 2.0 + 0.05`). Depende da carga da máquina. Pinta 2 × 6 quadros de uma grade de até 1000 rótulos girados, então também é caro.
- **Cobertura cruzada, não redundante:** `clip_mask_and_pattern_like_skia` repete os pontos do `aylis-vector/svg_effects` (Skia e D2D). É proposital ("Os mesmos pontos do teste do Skia e do Direct2D"): cada renderizador tem de dar o mesmo.

#### Agrupamentos propostos

1. **Um wasm só no navegador:** `tests/browser/main.rs` com `mod web_canvas; mod http_download;`. Ganho: ~5 s por rodada (uma subida de navegador a menos) e um link de wasm a menos. Risco: baixo (o listener de clique, já desfeito no fim).
2. **Sem os 3 executáveis nativos vazios:** ganho de 3 links e ~1,1 s.

---

### aylis-markdown

7 alvos e 46 testes rodando (mais 2 `#[ignore]`). Os 6 de `tests/` linkam `aylis-controls` e `aylis-skia`.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-markdown/lib | 16 | parse, layout (quebra, japonês, tabelas, abas de código, realce), busca, caminhos de imagem | 0,4 s; barato | — |
| aylis-markdown/code_blocks_and_spans | 18 | faixa do bloco de código, recolher, prévias md/csv, rolagem lateral, blocos do app (também em `VirtualList`), cores do tema, realce HTML/CSS/Bash, gramática registrada, menções, `selectable`, link sob o mouse, `highlight_mode`, link visitado | 0,6 s; sem declaração | recursos de conversa |
| aylis-markdown/code_blocks_bench | 0 (+2 ign.) | medição de 200 Markdown com código | 0,6 s para rodar 0 testes; sem declaração | medição |
| aylis-markdown/disk_images | 1 | `images_folder` desligado por padrão, lido noutra thread, `auto_size` refeito | **3,6 s**; sleep fixo de 5 × 600 ms; disco temporário; sem declaração | — |
| aylis-markdown/markdown | 4 | desenha, rola, link, barra de rolagem clicável, `highlight`, seleção e cópia | 0,7 s | documentação |
| aylis-markdown/sizing_focus_cursor | 6 | `auto_size` (sozinho e em `VirtualList`), seleção some com o foco, `cursor` declarado, cópia com linhas vazias | 0,6 s; sem declaração | defeitos de altura, foco e cursor |
| aylis-markdown/streaming_text | 1 | texto que continua o anterior não volta a rolagem | 0,5 s; sem declaração | chat com IA |

#### Achados

- **INEFICIENTE (sleep fixo):** `disk_images.rs:29-35`: `height()` roda um laço de **600 ms fixos** (`while started.elapsed() < Duration::from_millis(600) { ...; sleep(20ms) }`) e é chamado 5 vezes (linhas 46-50). São **3 s de espera fixa** num alvo de 3,6 s. Os dois casos positivos podem sair assim que a altura passar de 200. Os três negativos podem conferir, sem esperar, que nenhuma leitura foi pedida, por um contador ou pelo `process_posted() == 0` depois de um `layout`. Ganho: ~3 s.
- **INÚTIL na bateria:** `code_blocks_bench` só tem testes `#[ignore]`. Mesmo assim, compila, linka (com `aylis-controls`) e roda a cada vez sem declaração (0,6 s). Pode ir para `examples/` (como os outros `AYLIS_BENCH`) ou virar módulo do executável único.
- **INEFICIENTE (sem declaração):** 5 dos 7 alvos (≈5,9 s em série a cada rodada).
- **FORA DO LUGAR (leve):** `sizing_focus_cursor.rs:155` (`the_empty_line_is_on_the_screen`) só usa `parse` + `Layout::build`, sem `Ui`. Seria teste de unidade em `src/layout.rs`.
- **Complementares, não redundantes:** os testes de unidade `occurrences_ignore_case...`/`words_mode_finds_each_term...` (`src/lib.rs:1772-1782`) e o `highlight_words_marks_each_term` (pixel e rolagem).

#### Agrupamentos propostos

1. **`tests/markdown/main.rs`** com `mod markdown; mod sizing_focus_cursor; mod streaming_text; mod disk_images; mod code_blocks_and_spans; mod code_blocks_bench;`. Ganho: 6 executáveis viram 1 (5 links com `aylis-controls` + Skia a menos). Risco: `page_code_uses_the_registered_grammar` e o bench registram gramática do TextMate, mas o registro é por thread (o comentário em `code_blocks_bench.rs:59` diz isso), e cada teste roda na sua. `disk_images` usa uma pasta com o pid; os outros não usam disco.

---

### aylis-vector

6 alvos e 21 testes rodando (mais 1 `#[ignore]`).

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-vector/lib | 8 | geometria, keyframes, caminho do Lottie, SVG (formas, ids, cores, efeitos lidos) | 0,3 s | — |
| aylis-vector/lottie_playback | 3 | `playing` mantém a posição, fim sem `repeat`, duração zero sem pedir quadros | 0,8 s | auditoria mídia 10/12 |
| aylis-vector/noto | 4 | as 55 animações Noto abrem e desenham (1 teste real) + 3 que só gravam PNG com `AYLIS_SHOTS` | 0,7 s; lê `resources/lottie/noto` | pacote padrão |
| aylis-vector/svg | 1 | `sample.svg`: `view_box` e contagem de formas (+ PNG com `AYLIS_SHOTS`) | 0,6 s | — |
| aylis-vector/svg_effects | 3 (+1 ign.) | recorte/máscara/padrão no Skia e no D2D; imagem guardada enquanto não muda | 0,5 s; sem declaração | B1/D12 |
| aylis-vector/svg_nesting | 2 | 5000 níveis recusados sem estourar a pilha; desenho até 100 níveis | 0,3 s; thread de 1 MB; sem declaração | auditoria D12 |

#### Achados

- **INÚTIL na bateria (contam como "passou" sem conferir nada):** `noto.rs:88` (`contact_sheet`), `noto.rs:112` (`chosen_frames`) e `noto.rs:137` (`contact_sheet_direct2d`) retornam na primeira linha sem `AYLIS_SHOTS` (`let Ok(dir) = std::env::var("AYLIS_SHOTS") else { return };`). São ferramentas de conferência visual: viram `#[ignore = "gera PNG com AYLIS_SHOTS"]` ou um exemplo.
- **FRACO/FORA DO LUGAR:** `svg.rs` (1 teste, 18 linhas) confere `view_box` e `shape_count` com `include_str!`. Seria teste de unidade em `src/svg.rs`, e o resto é o mesmo padrão de `AYLIS_SHOTS`.
- **INEFICIENTE (sem declaração):** `svg_effects`, `svg_nesting`.
- **Arquivo pequeno como executável próprio:** `svg_nesting.rs` (27 linhas) e `svg.rs` (18 linhas).

#### Agrupamentos propostos

1. **`tests/vector/main.rs`** com `mod lottie_playback; mod noto; mod svg; mod svg_effects; mod svg_nesting;`. Ganho: 5 executáveis viram 1 (4 links a menos, com `aylis-controls`, Skia e D2D no Windows). Risco: baixo. O `svg_nesting` cria a própria thread de 1 MB, então não depende da pilha do teste.

---

### aylis-docview

7 alvos e 19 testes. Os 6 de `tests/` linkam `aylis-controls-base` e `aylis-providers[documents]` (PDF `hayro`, planilhas, textos), mais `rust_xlsxwriter` e `zip`.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-docview/lib | 1 | `html.rs`: estilos, mescladas e escape da tabela HTML | 0,3 s | — |
| aylis-docview/pdf_async | 3 | PDF lido fora da thread, `on_load`, `wait_page_count`, PDF quebrado, `async_load` desligado | 0,6 s; thread; espera por condição (até 10 s); disco temporário | `async_load` |
| aylis-docview/pdf_colors | 1 | fundo e pílula da página pelo tema | 0,8 s | tema |
| aylis-docview/selection | 4 | seleção e cópia: PDF (arrasto, duplo clique), células, DOCX pelas setas, menu Copiar | 0,5 s | — |
| aylis-docview/sheet_format | 3 | formatação das células, cópia texto + HTML, provedor de planilha ligado | 1,0 s; monta XLSX no disco temporário | Word/e-mail |
| aylis-docview/viewer_close_and_errors | 3 | `file` vazio fecha, PDF cortado = corrompido, "carregando" só com o nome, `page_count` não trava | 1,4 s; sleep em laço de 10 ms (até 5 s); disco temporário | — |
| aylis-docview/viewer_events | 4 | `on_page_change`/`on_zoom_change`, `page_indicator`, `error_kind` sem o caminho, provedor de documentos | 1,9 s; disco temporário | — |

#### Achados

- **REDUNDANTE (parcial):**
  - `viewer_close_and_errors.rs:71` (`loading_shows_only_the_file_name_and_page_count_does_not_wait`) repete `pdf_async.rs:37` (`the_pdf_loads_off_the_ui_thread...`): carrega `sample.pdf` assíncrono, espera o `on_load` e confere `page_count() > 0`. Só a conferência do nome na tela (sem a pasta) é nova, e ela vale só `if ... loading()` (pode não conferir nada se a leitura for rápida). Juntar a conferência do nome no teste do `pdf_async`.
  - `viewer_close_and_errors.rs:51` (PDF cortado), `pdf_async.rs:57` (texto que não é PDF) e `viewer_events.rs:92` (XLSX quebrado) conferem `DocErrorKind::Corrupt` com entradas diferentes. Os três valem (são caminhos de leitura diferentes), mas cabem num teste de tabela (`entrada → error_kind`).
- **CÓDIGO MORTO:** `viewer_close_and_errors.rs:57-64`: o PDF cortado é aberto com `viewer(&mut ui, false)` (síncrono), então o laço `for _ in 0..200 { ...sleep(10ms) }` sai na primeira volta. Não custa tempo, mas engana quem lê.
- **Arquivos pequenos como executáveis:** `pdf_colors.rs` (42 linhas, 1 teste).

#### Agrupamentos propostos

1. **`tests/docview/main.rs`** com os 6 módulos. Ganho: 6 executáveis viram 1 (5 links com o leitor de PDF, planilha e DOCX a menos), provavelmente o maior ganho de compilação do crate. Risco: baixo. As pastas e arquivos temporários têm nomes distintos com o pid (`aylis_pdf_async_`, `aylis_truncado_`, `aylis_viewer_events_`, `aylis_viewer_provider_`, `aylis_sheet_format_`). O `aylis_pasta_secreta` é só lido, não criado. Os provedores são instalados por `Ui` (`install_documents(&mut ui)`). Provável que não haja global.

---

### aylis-3d

8 alvos e 31 testes. `gpu`, `pbr` e `rays` são `always` (GPU), em série no fim de toda rodada: 10,4 s.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-3d/lib | 1 | `ingot_model_is_complete` | 0,3 s | — |
| aylis-3d/clip | 2 | evento de fim de clipe do `Model3D` (sem repetir e em laço) | 1,7 s (provavelmente o `Model3D` abre o motor) | — |
| aylis-3d/fbx | 5 | importa FBX (cubo à mão e um do Blender), pele, ida e volta pelo GLB, lixo recusado | 0,3 s | — |
| aylis-3d/gpu | 6 | desenho com fundo transparente, brilho, animação, quadro compartilhado no D3D12 sem cópia, nunca espera a GPU, GPU escolhida pelo nome | **5,3 s**; GPU; always; estado global (`gpu::set_choice`) | — |
| aylis-3d/model | 7 | glTF, clipes, juntas, exportação GLB, cena de demonstração, extensão desconhecida, cores de vértice | 0,3 s | — |
| aylis-3d/pbr | 6 | sombra, normal map, oclusão/metal/emissão, luzes do arquivo, luzes e câmeras pelo GLB, clearcoat | 1,7 s; GPU; always | — |
| aylis-3d/rays | 2 | lista o suporte a traçado de raios; sombras por raios acumulando | **3,4 s**; GPU (DXC); always | — |
| aylis-3d/touch | 2 | um dedo gira, pinça aproxima, girar dois dedos não gira | 0,5 s | celular |

#### Achados

- **INÚTIL:** `rays.rs:4` (`lists_ray_tracing_support`) só faz `println!` de cada placa, sem nenhum `assert`. O comentário admite ("só informa; não falha sem suporte"). Vira `#[ignore]`, ou parte do `aylis-tool doctor`/verificação de ambiente.
- **INEFICIENTE (um motor por teste):** cada teste de GPU cria o seu `Engine::new(None)` (instância wgpu, adaptador, device e pipelines): 6 no `gpu.rs`, 6 no `pbr.rs` (`fn engine()`, linha 78) e 1 no `rays.rs`, mais um por placa em `the_engine_opens_the_gpu_chosen_by_name`. Um motor compartilhado (um teste por arquivo que roda os cenários em sequência, ou um `OnceLock<Mutex<Engine>>`) corta a criação de ~13 motores para 2 ou 3. O ganho provável é de segundos, porque a compilação dos shaders e o DXC dominam (`rays` leva 3,4 s com 1 teste real).
- **CORRIDA EXISTENTE:** `gpu.rs:190` (`the_engine_opens_the_gpu_chosen_by_name`) faz `aylis_core::gpu::set_choice(GpuChoice::Named(..))` enquanto os outros 5 testes do mesmo executável chamam `Engine::new(None)` em paralelo, e o `None` lê essa escolha global. Numa máquina com duas placas, um desenho pode abrir a placa errada. Hoje não falha porque os testes não conferem a placa. Esse teste precisa de exclusão (mutex) ou de processo próprio.
- **`always` discutível:** GPU e driver mudam pouco. Com `"pure"`, os 3 alvos viriam do cache quando o executável não mudou (10,4 s por rodada). O motivo atual ("GPU (wgpu)") é que o hash não pega o driver. Fica para o autor decidir.

#### Agrupamentos propostos

1. **`tests/scene/main.rs`** (sem GPU): `mod model; mod fbx; mod clip; mod touch;`. Ganho: 4 executáveis viram 1 (3 links com wgpu e gltf a menos). Risco: baixo.
2. **`tests/gpu/main.rs`**: `mod gpu; mod pbr; mod rays;`, com um mutex para `the_engine_opens_the_gpu_chosen_by_name` (ou o motor compartilhado). Ganho: 3 executáveis viram 1, e uma inicialização do DX12 por processo em vez de três. Risco: um travamento do driver derruba os três de uma vez. Uma falha de GPU num cenário passa a esconder os outros, se forem reunidos num teste só; é melhor manter testes separados com o motor no `OnceLock`.

---

### aylis-webview

3 alvos e 12 testes, todos baratos (0,5 s cada).

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-webview/lib | 5 | descrição da vista nativa e fila de comandos, `html` sem navegar, origens permitidas, devtools, lista de navegação | 0,5 s | — |
| aylis-webview/environment | 3 | fundo, pasta de dados e argumentos chegam à vista, sem depuração remota; devtools e porta desligados; `scripts` desligado chega ao sandbox | 0,5 s | relatório de um app (W07); segurança |
| aylis-webview/native_slot | 4 | vista em caixa rolada (move e recorta), buraco da lista do ComboBox, do que vem depois e da dica | 0,5 s | Landing |

#### Agrupamentos propostos

1. **`environment` + `native_slot` num executável** (`tests/webview/main.rs`). Ganho: 1 link com `aylis-controls` a menos. Risco: nenhum aparente, porque cada teste tem o seu `Ui`.

---

### aylis-demos

3 alvos e 4 testes. Os de `tests/` linkam `aylis` com todas as features (`skia-cpu`, `data`, `dbcontrols`, `media`, `vector`, `markdown`, `docview`, `3d`) **e** `aylis-tools`: são os executáveis mais pesados do escopo.

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-demos/lib | 0 | nada | 0,9 s; executável vazio (cdylib + rlib) | — |
| aylis-demos/demos | 3 | componente no meio do form; cada classe da web em exatamente uma família; query da página | 1,0 s | documentação ao vivo |
| aylis-demos/visible | 1 | toda demonstração desenha algo e cabe no quadro | **5,4 s**; um `Ui` + `register_all` por classe | documentação ao vivo |

#### Achados

- **INÚTIL:** `aylis-demos/lib` não tem nenhum teste e ainda leva 0,9 s. Correção: `[lib] test = false` no `crates/aylis-demos/Cargo.toml`.
- **AGRUPÁVEL (2 links pesados):** `visible.rs` e `demos.rs` linkam o mesmo `aylis` completo + `aylis-tools`. Num executável, sai um link pesado.
- **INEFICIENTE (provável):** `visible.rs:68-69` cria um `Ui::new()` e chama `aylis::register_all` para **cada classe** de cada família (centenas). Reaproveitar um `Ui` por família (liberando o form da demonstração depois de cada classe) tiraria a maior parte do registro repetido. Risco: um componente que vaza estado no `Ui` contaminaria o seguinte, mas isso é justamente o que o teste deve pegar.

#### Agrupamentos propostos

1. `visible` como `mod` do `demos` (ou os dois em `tests/demos/main.rs`), mais `[lib] test = false`. Ganho: 2 executáveis pesados a menos.

---

### aylis-icons

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-icons/lib | 4 | constantes = textos do pacote, nomes antigos sugerem os atuais, `names/` = `resources/icons`, cada sugestão existe | 0,3 s; lê `resources/icons` | — |

#### Achados

- **REDUNDANTE (doctest):** o doctest de `crates/aylis-icons/src/lib.rs:4` confere `material::ADD.as_str() == "material:add"` e `material_rounded::PLAY_ARROW == "material-rounded:play_arrow"`. O teste de unidade `the_constants_are_the_pack_texts` (`src/lib.rs:251`) confere exatamente isso e mais. O doctest compila um binário que linka um crate com milhares de constantes, só para repetir. Marcar como ` ```ignore ` (o exemplo continua na documentação) ou `[lib] doctest = false`.

---

### aylis-accesskit-android (`third_party/accesskit_android`)

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| aylis-accesskit-android/lib | 0 | nada (sem `#[cfg(test)]`) | 0,3 s; executável vazio | cópia do AccessKit com a correção do Android 9 |

#### Achados

- **INÚTIL:** a cópia entra no workspace por ser dependência por caminho, e o `test-all` compila, linka e roda o executável de teste vazio dela. Também passa pelo `rustdoc --test` no `workspace/doc`. Correção: `test = false` e `doctest = false` na seção `[lib]` do `third_party/accesskit_android/Cargo.toml` (o arquivo já é a cópia do Aylis, com comentários próprios). Ou excluir o pacote no `test_all.rs`, como o `aylis-platform-winit`.

---

### workspace/doc (os doctests)

| alvo | nº testes | o que cobre | custo | motivo |
|---|---|---|---|---|
| workspace/doc | 14 (+21 `ignore`) | exemplos da documentação: `aylis-core` (6), `aylis-data` (3), `aylis-icons` (1), e 4 `no_run` (`aylis-controls-device` `device.rs:127`, `aylis-dbcontrols` `grid.rs:987`, `aylis-media` `components.rs:106`, `aylis` `headless.rs:6`) | **27,4 s**; roda o `cargo` (`cargo test --doc --workspace --exclude aylis-platform-winit`); roda de novo a qualquer mudança em qualquer `/lib` | exemplos compilados da documentação |

O levantamento, por um analisador de cercas nos comentários `///`/`//!` de `crates/*/src`, deu:

- 10 blocos sem marca, que compilam e rodam: `aylis-core/src/files.rs:9`, `forms.rs:16`, `post.rs:3`, `profile.rs:8`, `prop.rs:793`, `ui.rs:107`; `aylis-data/src/delta.rs:5`, `lib.rs:17`, `store.rs:463`; `aylis-icons/src/lib.rs:4`.
- 6 `no_run`, só compilados. 4 deles estão fora do `aylis-platform-winit`, que é excluído.
- 22 `ignore`, 33 `text`, 14 `json` e 1 `c`, que não compilam.

O total bate com a rodada de 19/12 (14 ok, 21 ignorados).

#### Achados

- **INEFICIENTE (a chave):** a chave do `workspace/doc` é a marca de todos os `/lib` do workspace (`test_all.rs:637-645`). Só 7 crates têm doctest que compila (`aylis-core`, `aylis-data`, `aylis-icons`, `aylis-controls-device`, `aylis-dbcontrols`, `aylis-media`, `aylis`), mas uma mudança no `aylis-d2d` ou no `aylis-markdown` refaz os 27,4 s.
  - Proposta 1: `[lib] doctest = false` nos ~30 crates sem nenhum doctest que compila (todos os deste escopo, menos `aylis-icons`), para o `rustdoc --test` não passar por eles.
  - Proposta 2: no `test_all`, a chave do doc só com os `/lib` dos crates com doctest, ou `cargo test --doc -p <esses>` em vez de `--workspace`.
- **CARO (os `no_run`):** os 4 `no_run` compilam um binário que linka crates pesados (`aylis` com o headless, `aylis-media`, `aylis-dbcontrols`, `aylis-controls-device`) e não rodam nada. Na edição 2024, o rustdoc junta os doctests de um crate num binário só, mas ainda é um link pesado por crate. Provável que sejam boa parte dos 27,4 s. Se o objetivo é só garantir que o exemplo compila, um `examples/` (já coberto pelo `cargo check`/`--no-run`) ou `ignore` fica mais barato.
- **REDUNDANTE:** o doctest do `aylis-icons` (ver acima). Vale também conferir se os 6 do `aylis-core` e os 3 do `aylis-data` repetem testes de unidade. Isso fica fora deste escopo e é para a sessão do core/data. O `post.rs:3` (`process_posted() == 1`) e o `files.rs:9` (`put_memory`/`read`) têm cara de ter teste de unidade equivalente (provável).

---

### Resumo desta parte

Hoje são 61 alvos no escopo. Com as propostas, ficam ~26: d2d 6, skia 4, web 1 (navegador), markdown 2, vector 2, docview 2, 3d 3, webview 2, demos 1, icons 1, doc 1, accesskit 0.

Os 5 maiores ganhos:

1. **`workspace/doc` (27,4 s a cada rodada, quase sempre refeito).** Chave só pelos 7 crates com doctest, `[lib] doctest = false` nos demais (incluindo `aylis-accesskit-android`), o doctest repetido do `aylis-icons` como `ignore`, e os 4 `no_run` de crates pesados como `ignore` ou `examples/`. Ganho: a maior parte dos 27,4 s nas rodadas em que nenhum desses 7 crates mudou.
2. **`aylis-web` no navegador (36,9 s sempre).**
   - `http_download` como módulo do wasm do `web_canvas`: ~5 s e um link de wasm a menos.
   - O teste de pintura por parte com ~830 pinturas inteiras de 1280 × 960 lidas por `getImageData` comparando só a área (provável redução grande dos 31,3 s).
   - Os 3 executáveis nativos vazios fora (`[lib] test = false` + filtro no `test_all`).
3. **20 alvos sem declaração no `test-inputs.json`** (d2d 8, skia 4, markdown 5, vector 2, web 1). Rodam sempre e em série: ≈13 s por rodada que podem vir do cache, declarando `"pure"`.
4. **Menos executáveis (link e disco).** De 61 para ~26 alvos. Os mais pesados de linkar:
   - docview: 6 viram 1, com PDF, planilha e DOCX;
   - markdown: 6 viram 1, com `aylis-controls` e Skia;
   - d2d: 7 viram 1, com D2D e Skia; os 4 que mexem em estado do processo ficam separados, de propósito;
   - vector: 5 viram 1;
   - demos: 3 viram 1, com `aylis` completo e `aylis-tools`;
   - 3d: 7 viram 2.
5. **Esperas e motores repetidos.**
   - `markdown/disk_images`: 3 s de sleep fixo viram espera por condição.
   - `aylis-3d` GPU: ~13 `Engine::new` viram 2 ou 3, e a corrida do `set_choice` com os outros testes do `gpu.rs` sai.
   - `demos/visible`: um `register_all` por classe vira um por família.
   - Os testes que não conferem nada saem da contagem: `rays::lists_ray_tracing_support`, os 3 `AYLIS_SHOTS` do `noto`, `code_blocks_bench`.
