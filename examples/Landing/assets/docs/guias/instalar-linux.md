# Instalar a IDE no Linux

A partir do código, na própria distribuição: as bibliotecas do sistema, o Rust, a compilação e o
`instalar.sh` que a IDE gera. Serve para usar o Aylis nesta máquina e para trabalhar no próprio
framework (a IDE acha o código do clone, `aylis_project::codegen::aylis_root`).

Para gerar o pacote que vai para outras máquinas, veja o fim: o mínimo de glibc (2.35) manda
compilar num Ubuntu 22.04, e é isso que o "Publicar" do Windows faz pelo WSL.

## 1. As bibliotecas do sistema

São as mesmas de `aylis_tools::linux_deps` (janela, teclado, fontes, OpenGL, áudio e controles).
No Debian, no Ubuntu e no Mint:

```bash
sudo apt-get install -y build-essential pkg-config curl libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libfontconfig1-dev libfreetype-dev libgl1-mesa-dev libegl1-mesa-dev libasound2-dev libudev-dev
```

No Fedora os mesmos pacotes têm outro nome, e o "Verificar ambiente" da IDE mostra a lista já
com o nome do gerenciador da distribuição, com o "Corrigir" que instala o que falta.

## 2. O Rust

O Aylis pede o Rust 1.101 ou mais novo (`rust-version` do workspace). Pelo `rustup`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## 3. Compilar a IDE e as ferramentas

```bash
cargo build -p aylis-ide -p aylis-tools -p aylis-migrate
```

Os executáveis saem em `target/debug`. Depois da primeira abertura da IDE, o cargo passa a
usar a pasta de compilação compartilhada desta máquina (`~/.cache/aylis/target` no Linux, pelo
`config.toml` que a IDE grava); nos comandos abaixo, troque `target/debug` por ela se for o
caso. Com `--release`, a IDE fica mais leve e mais rápida, ao custo de uma compilação demorada.

## 4. Montar o pacote da IDE

```bash
target/debug/aylis-tool ide-package --target linux --binary target/debug/aylis-ide \
  --out dist --allow-newer-glibc
```

O `--allow-newer-glibc` é para **esta** máquina: compilada aqui, a IDE pede a glibc daqui (a 2.41
do Debian 13, a 2.39 do Ubuntu 24.04), e sem a opção o empacotamento se recusa — o mínimo do
Aylis é a 2.35, para o executável publicado abrir nas distribuições mais antigas. O pacote gerado
abre nesta máquina e nas distribuições com a mesma glibc ou mais nova.

A pasta `dist/aylis-ide` leva a IDE, o `aylis-tool`, o `aylis-migrate` e o código
do Aylis (`aylis/`, que os projetos usam para compilar), além do `.desktop`, dos tipos de arquivo
e dos ícones.

## 5. Instalar

```bash
dist/aylis-ide/instalar.sh
```

O script copia tudo para `~/.local/share/aylis-ide`, põe o `aylis-ide` e o `aylis-tool` em
`~/.local/bin`, instala o atalho, os ícones e a associação dos arquivos do Aylis (`.aylisproj`,
`.aylispkg`, `.aylisrec`, `.aylisreport`), e atualiza os bancos do sistema. Depois disso a IDE
abre pelo menu e o `aylis-ide` abre um projeto:

```bash
aylis-ide ~/Projetos/OlaNome/OlaNome.aylisproj
```

Para o pacote do sistema (Debian e Ubuntu), compile com `--release`
(`cargo build --release -p aylis-ide -p aylis-tools -p aylis-migrate`) e, no lugar
do `instalar.sh`:

```bash
target/debug/aylis-tool ide-package --target linux --binary target/release/aylis-ide \
  --out dist --deb --allow-newer-glibc
sudo apt install ./dist/aylis-ide_*_amd64.deb
```

O `.deb` instala em `/opt/aylis-ide`, com o lançador em `/usr/bin/aylis-ide`, e pede pelo apt as
bibliotecas do item 1.

## Onde cada coisa fica

| O quê | Onde |
|---|---|
| A IDE instalada e o código do Aylis | `~/.local/share/aylis-ide` |
| Os lançadores | `~/.local/bin/aylis-ide` e `~/.local/bin/aylis-tool` |
| As compilações de todo o Rust da máquina | `~/.cache/aylis/target` |
| As opções das ferramentas e os pacotes de ferramentas | `~/.aylis` |
| A gravação de uso da IDE, as chaves e o `mcp.json` | `~/.local/share/aylis` |

## Publicar para outras máquinas

O executável de um app do Linux só abre numa distribuição cuja glibc seja igual ou mais nova que
a de quem compilou. Para distribuir, compile num Ubuntu 22.04 (glibc 2.35), como o "Publicar →
Linux" do Windows faz pelo WSL (`Ubuntu-22.04`), e publique o `.deb`, o `.rpm`, o AppImage ou o
Flatpak pelo próprio Aylis.

Numa distribuição mais nova, sem trocar de máquina:

```bash
aylis-tool publish app.aylisproj --installer --container
```

O `--container` compila num contêiner do Ubuntu 22.04, pelo `podman` (ou pelo `docker`), e monta o
pacote aqui. Pede o Rust do `rustup` (o da distribuição é preso à glibc dela). Na primeira vez, baixa
a imagem e as bibliotecas de compilação (centenas de MB); depois, só compila. Para valer em toda
publicação desta máquina, ponha `linux_container` com o valor `on` no `~/.aylis/tools.json`.
