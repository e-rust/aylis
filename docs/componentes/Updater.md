### O manifesto

A publicação do Windows grava o `update.json` ao lado do `.exe` quando um form tem o
`Updater` (depois de assinar, para o SHA-256 ser o do arquivo que sobe):

```json
{ "aylis_update": 1, "version": "1.4.0", "url": "Loja.exe", "sha256": "9f2c…", "size": 18432000 }
```

Suba os dois para a mesma pasta de um servidor HTTPS e ponha o endereço do manifesto no
`manifest_url`. O `url` relativo é lido a partir do endereço do manifesto.

Com arquivos ao lado do `.exe` (as DLLs), o manifesto leva todos em `files`, e a atualização
baixa cada um para `<arquivo>.new` e troca um a um (uma falha desfaz os já trocados). Com o
instalador publicado, o manifesto leva o `installer`, e a atualização roda o instalador em
silêncio (o NSIS e o Inno reabrem o app no fim; o MSI, que instala para todos, pede o
administrador pelo UAC):

```json
{ "aylis_update": 1, "version": "1.4.0", "url": "Loja.exe", "sha256": "9f2c…",
  "installer": { "url": "Loja-1.4.0-setup.exe", "sha256": "41ab…", "kind": "nsis", "all_users": false } }
```

Suba o instalador junto. Os caminhos de `files` são relativos à pasta do app, sem `..` e sem os
nomes que o Windows não grava (`CON`, `NUL`, `COM1`..., o nome que termina em ponto).

A `version` é como a publicação grava: números separados por ponto (`1.4.0`), com a
pré-release (`-beta.2`) e a compilação (`+5`) opcionais; `v1.4.0` ou um texto solto tornam o
manifesto inválido. Na versão atual do app (`current_version` ou a do projeto), o `v` da frente
não conta (`v1.3.0` é `1.3.0`); sem ela, o `check` não roda e o `on_error` avisa (toda versão
pareceria mais nova, e o app baixaria a mesma atualização a cada vez).

### O fluxo

1. `check()` (num timer, na partida ou num botão "Procurar atualização"): o `on_update_available`
   traz a versão, o endereço, o SHA-256 e o tamanho; sem versão mais nova, o `on_no_update`.
2. O app pergunta ao usuário (o `MessageDialog`) e chama `download()`.
3. O `on_downloaded` avisa que o que foi baixado está conferido; o app chama `apply()`, que troca o
   `.exe` (ou os arquivos, ou roda o instalador), abre o novo e fecha este.

Em Rust, sem componente: `aylis::update::check`, `download` e `apply`.

### Segurança

- Só HTTPS, no manifesto e no `.exe` (nem `http://localhost`): o SHA-256 só vale se o
  manifesto chegou cifrado. Manifesto sem SHA-256 não baixa nada.
- O arquivo baixado tem de ter o SHA-256 do manifesto.
- Com o `.exe` atual assinado (Authenticode), o novo tem de estar assinado, válido e pelo mesmo
  publicador (o nome do certificado); senão, é recusado e apagado.
- A troca renomeia o atual para `<app>.exe.old` (o Windows deixa renomear o executável aberto),
  põe o novo no lugar e solta a instância única antes de abrir o novo.
- O instalador e cada arquivo de `files` passam pelas mesmas conferências (SHA-256 e, nos
  executáveis, DLLs e MSIs, a assinatura). O instalador para todos os usuários (`all_users`)
  pede o administrador pelo UAC; recusado, a atualização para e o app segue como estava.

### Onde funciona

No Windows (o app publicado é um `.exe` que se troca). Nos outros sistemas o componente existe
e os métodos respondem pelo `on_error` que a plataforma não tem atualização: o macOS, o Linux e o
celular se atualizam pelo pacote ou pela loja.
