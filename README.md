<p align="center">
  <img src="logo.png" alt="Aylis" width="640">
</p>

# Aylis

O Aylis é uma ferramenta para criar aplicativos com tela: você desenha os formulários,
arrasta os componentes, ajusta as propriedades e escreve só o que acontece quando o usuário
clica, digita ou escolhe algo.

O mesmo aplicativo roda no **Windows**, no **Linux**, no **macOS**, no **Android**, no
**iOS** e no **navegador**, com a mesma aparência em todos.

<p align="center">
  <img src="docs/imagens/ide-calculadora.png" alt="A IDE do Aylis com o form da Calculadora aberto no designer" width="900">
</p>

## O que ele oferece

- **Uma IDE completa**, feita com o próprio Aylis: paleta de componentes, designer de
  formulários, inspetor de propriedades e eventos, editor de código, depurador e publicação
  para cada plataforma.
- **Centenas de componentes prontos**: os de formulário (botões, campos, listas, abas), grades
  de dados, gráficos, relatórios, mapas, vídeo e áudio, câmera, 3D, animações, Markdown,
  documentos (PDF, Word, Excel) e controles industriais.
- **Visual moderno e personalizável**: temas claros e escuros, estilos Material, iOS e outros,
  e a possibilidade de criar o seu.
- **Telas que se ajustam sozinhas**: alinhamento, âncoras e margens fazem o formulário se
  adaptar a qualquer tamanho de janela ou de celular.
- **Dados sem complicação**: os componentes de dados guardam, filtram e mostram os registros, e
  as alterações vão para o servidor do seu jeito.
- **Tudo em Rust**: o formulário fica em JSON e o código do aplicativo, em Rust, compilado
  junto com o Aylis.
- **Aplicativos leves**: o aplicativo final leva só o que usa.
- **Assistente de IA integrado**: a IDE conversa com o Claude, que pode montar telas, escrever
  e corrigir o código junto com você.

## A IDE por dentro

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-erp.png" alt="O designer com um cadastro de funcionários"><br>
      <b>Designer</b><br>
      Os componentes entram arrastando, com as propriedades e os eventos ao lado. Os de dados ficam embaixo do formulário.
    </td>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-codigo.png" alt="O editor com o código da Calculadora em Rust"><br>
      <b>Código</b><br>
      Editor com cores, minimapa, blocos que dobram e vários cursores. O F12 leva do formulário ao código e de volta.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-celular.png" alt="A página do Aylis na moldura de um iPhone"><br>
      <b>Celulares e tablets</b><br>
      O mesmo formulário na moldura do aparelho, em pé ou deitado, com ajustes só para telas pequenas.
    </td>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-galeria.png" alt="A galeria mostrando os gráficos"><br>
      <b>Galeria de componentes</b><br>
      Cada componente e cada variação, desenhados no tema do projeto e prontos para usar.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-api.png" alt="A lista de rotas de uma API na IDE"><br>
      <b>APIs</b><br>
      As rotas do servidor numa lista: método, permissão e a função que atende cada uma, com aviso do que falta.
    </td>
    <td width="50%" valign="top">
      <img src="docs/imagens/ide-gravacao.png" alt="A lista de acontecimentos de uma gravação de uso"><br>
      <b>Gravação de uso</b><br>
      O que o usuário fez até o erro, passo a passo, para descobrir o que aconteceu. A gravação fica só no computador.
    </td>
  </tr>
</table>

## Exemplos

O projeto traz aplicativos de exemplo, como uma calculadora, um editor de desenho, um player de
vídeo, um painel com os dados dos estados e municípios do Brasil e um ERP com mais de mil
telas, além de uma galeria com todos os componentes.

<p align="center">
  <img src="docs/imagens/calculadora.png" alt="A Calculadora de exemplo rodando, com duas contas no histórico" width="480">
</p>

A Calculadora (`examples/Calculadora`) refaz o modo padrão da Calculadora do Windows 11, com
memória, histórico e os atalhos de teclado.

## Documentação

A [documentação](docs/README.md) explica como o Aylis funciona, passo a passo, com tutoriais e
a descrição de cada componente.

## Situação

O Aylis começou em 25/10/2026 e está em desenvolvimento ativo. Sugestões e relatos de problemas
são bem-vindos.

## Licença

[MIT](LICENSE): pode usar, modificar e distribuir à vontade, inclusive em aplicativos
comerciais.
