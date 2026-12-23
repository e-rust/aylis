# Publicar na App Store

O Aylis gera o `.ipa` de loja e o envia ao App Store Connect, num Mac e sem projeto do Xcode. Vale
para qualquer projeto do Aylis com tela. O envio põe a compilação no TestFlight; pedir a revisão e
pôr à venda é feito no site da Apple.

> Conferido por teste no Windows (os perfis, o `Info.plist`, o comando e a leitura da resposta).
> O `codesign`, o `actool` e o `altool` ainda não rodaram num Mac por este caminho: veja
> [testes-em-dispositivos.md](testes-em-dispositivos.md).

## O que é preciso

- Um Mac com o Xcode 26 ou mais novo (a App Store exige o SDK do iOS 26 desde 28/04/2026). O
  Xcode 27 só roda em Apple Silicon.
- A conta paga do Apple Developer Program.
- O ícone do app, em Projeto → Publicar.

## Uma vez por conta

1. **O certificado:** no Xcode, Settings → Accounts → Manage Certificates, crie um "Apple
   Distribution".
2. **A chave da API:** no App Store Connect, Usuários e acesso → Integrações, crie uma chave com
   acesso App Manager. Guarde o `AuthKey_<Key ID>.p8` (a Apple só deixa baixar uma vez) em
   `~/.appstoreconnect/private_keys` e anote o Key ID e o Issuer ID.

## Uma vez por app

1. Registre o bundle id (o Identificador do Publicar) em Certificates, Identifiers & Profiles.
2. Crie um perfil do tipo **App Store Connect** para ele, com o certificado de cima, e baixe.
3. Crie o app no App Store Connect com o mesmo bundle id. Sem isso, o envio é recusado.

## As configurações

Na IDE, Ferramentas → Opções → App Store (só no macOS), ou por variável de ambiente:

| O quê | No `tools.json` | Variável |
|---|---|---|
| O perfil baixado | `ios_profile` | `AYLIS_IOS_PROFILE` |
| O certificado (vazio: o que o perfil aceita) | `ios_sign_identity` | `AYLIS_IOS_IDENTITY` |
| O Key ID | `asc_key_id` | `AYLIS_ASC_KEY_ID` |
| O Issuer ID | `asc_issuer_id` | `AYLIS_ASC_ISSUER_ID` |
| O arquivo da chave, fora das pastas da Apple | `asc_key_file` | `AYLIS_ASC_KEY_FILE` |

Tudo fica na máquina, nunca no projeto. Da chave, o Aylis guarda só o caminho.

## Gerar e enviar

Na IDE: Publicar → iOS → "App Store: gerar e enviar". Pela linha de comando:

```bash
aylis-tool publish app.aylisproj --target ios --store              # só o .ipa
aylis-tool publish app.aylisproj --target ios --upload --build 2   # gera e envia
```

- **`--build`** é o número da compilação. A Apple recusa um número repetido na mesma versão: suba-o
  a cada envio. Sem ele, vale a versão do projeto.
- A versão tem até três números (`1.2.3`); a parte depois do `-` de uma beta não vai.
- O que a loja recusaria (sem ícone, SDK antigo, sem perfil de loja, sem a chave) para a publicação
  antes de compilar.
- O envio só é dado como feito com a confirmação da Apple; uma recusa mostra o texto dela.

## O que é decisão do autor do app

- **Privacidade:** o Aylis põe um `PrivacyInfo.xcprivacy` com os motivos das APIs que ele e o Rust
  usam, sem rastreamento nem coleta. Se o app coleta dados ou usa outras dessas APIs, ponha o seu
  `PrivacyInfo.xcprivacy` na pasta do `.aylisproj`, que vai no lugar do padrão.
- **Criptografia:** o App Store Connect pergunta a cada compilação se o app usa criptografia. O
  Aylis não responde por você.
- As telas, a descrição, a classificação e a revisão ficam no App Store Connect.
