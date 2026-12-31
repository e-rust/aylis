# As três versões do repositório

O Aylis, a IDE e o `aylis-tool` moram no mesmo repositório, e cada um tem o número dele:

| Parte | O que é | Onde sai | Tag |
|---|---|---|---|
| `core` | Os crates que os apps usam (`aylis`, `aylis-core`, os controles, o gerador) | crates.io | `core-v0.35.0` |
| `ide` | A IDE (`aylis-ide`, `aylis-ide-web`) | Instaladores no GitHub e a IDE do site | `v0.35.0` |
| `tool` | O `aylis-tool` com o MCP, e o que ele usa (`aylis-designer`, `aylis-migrate`) | Um zip no GitHub, e dentro dos instaladores da IDE | `tool-v0.35.0` |

`aylis-tool versions` mostra as três. `aylis-tool versions ide 0.35.1` muda uma, em todos os `Cargo.toml` dela
(a do `core` também está em cada dependência entre os crates).

## O que publicar

- **Mudou só a IDE:** suba a `ide`, gere os instaladores e a release com a tag dela. Os crates não saem, e
  os projetos continuam no Aylis em que estão.
- **Mudou só o `aylis-tool` ou o MCP:** suba a `tool`, rode `aylis-tool tool-package` em cada sistema, com
  o `aylis-tool` e o `aylis-migrate` compilados em release, e publique com a tag dela.
- **Mudou um componente ou o gerador:** suba o `core` e publique os crates. A IDE instalada continua
  servindo: ela abre o projeto na versão nova pelo catálogo dele. Para o designer desenhar o componente
  novo, sai também uma IDE com esse Aylis dentro.

A release `latest` do GitHub é sempre a da IDE: o botão de baixar do aviso de versão nova leva a ela. As outras
duas saem com `gh release create --latest=false`. As IDEs já instaladas ignoram as tags que não começam por `v`.

A release da `tool` leva também o que o Aylis monta e o `resources/packages.lock.json` manda baixar dela (o Skia
do Windows sem a DLL e o do Android de 32 bits). Uma release com esses arquivos não se apaga: as versões
seguintes continuam baixando dela.

O `aylis-tool ci-ios` grava no workflow a tag do `aylis-tool` que o gerou, então a tag da `tool` precisa
existir antes de alguém usar essa versão.

## O catálogo

O `crates/aylis/components.json` tem as classes, as propriedades, os eventos e a feature de cada classe, e vai
dentro do crate `aylis` publicado. Com o projeto noutro Aylis (uma versão fixada ou uma pasta), a IDE e o
`aylis-tool` leem o dele (`aylis_project::catalog`): na pasta indicada, ou onde o cargo guarda os crates
baixados. Quando o cargo ainda não baixou a versão, a compilação baixa antes de gerar o código.

As versões até a 0.33 não levam o catálogo no crate. Com um projeto numa delas, vale o catálogo das
ferramentas, com o aviso de que o código pode citar o que aquela versão não tem.

**Ao mexer no gerador:** o código gerado compila também com o Aylis anterior. Uma função nova do `aylis` só entra
no que é gerado se o projeto usa algo que o catálogo antigo não tem; senão, suba o `core` e exija a versão nova.
