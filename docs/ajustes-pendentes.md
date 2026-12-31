# Aylis — Ajustes pendentes

Só o que falta fazer (decidido pelo autor em 07/12/2026: "itens pendentes é pra ter só itens
pendentes"). Pedido novo entra aqui; quando fica pronto, sai daqui na hora e ganha o seu item no
[roteiro de conferência](roteiro-de-conferencia.md), que guarda o que espera o autor conferir. O
que foi feito fica no commit, e o porquê, no [histórico de decisões](historico-decisoes.md). O que
só se confere num Mac, num celular ou noutro hardware fica em
[testes-em-dispositivos.md](testes-em-dispositivos.md), sem repetir aqui.

Até 07/12 este arquivo também guardava o feito à espera da conferência; o texto antigo, com o
detalhe de cada correção, está no git (`git show d033a451:docs/ajustes-pendentes.md`).

## Esperando outra coisa

- **O quadro de vídeo da placa direto na tela no Linux (DMA-BUF)** (18/12; histórico, 52), numa leva só
  dele: o quadro do player em DMA-BUF ou VA-API, a captura da tela em DMA-BUF e o cursor à parte no
  Wayland, os três por um cliente próprio do PipeWire. O WSL e as máquinas virtuais não têm a placa
  (`/dev/dri`): o teste pede um Linux iniciado de pendrive nesta máquina.
- **O Core num repositório separado** (29/12; histórico, 63), só se ele passar a mudar pouco.
- **Ao subir o `winit`** (a 0.31 ainda é beta), conferir a janela sem barra: a marca do arrasto é limpa
  antes de cada pedido como contorno de um defeito dele (07/12).
- **As bases do estudo de CI** (`docs/proposta-llm-ci.md`, 07/11): `medicoes/cobertura.json` e
  `medicoes/handler_times.json` saem de uma CI que chegue ao fim.
