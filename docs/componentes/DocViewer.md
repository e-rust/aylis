### Quem lê os arquivos

O `DocViewer` só mostra: as páginas, a grade da planilha, o texto, a seleção, o zoom, a busca e
a cópia. Quem lê cada formato é um provedor, e cada tipo de documento tem o seu:

| Propriedade | Lê | Padrão |
|---|---|---|
| `paged_provider` | PDF (páginas desenhadas e o texto de cada letra) | `HayroPdf` |
| `sheet_provider` | XLSX, XLSM, XLSB, XLS, ODS, CSV, TSV | `CalamineSheets` |
| `text_provider` | DOCX, ODT | `OfficeText` |
| `provider` | o que for convertido para PDF (DOC, PPT, RTF...) | nenhum |

Sem provedor ligado, o visualizador usa o padrão: não é preciso pôr nada no form para abrir um
PDF, uma planilha ou um DOCX. Para trocar de biblioteca, ponha no form o componente de outro
provedor e aponte a propriedade para ele; o `DocViewer` e o código do app não mudam.

```json
{ "class": "CalamineSheets", "name": "planilhas" },
{ "class": "DocViewer", "name": "visualizador", "align": "client", "sheet_provider": "planilhas", "file": "assets/docs/vendas.xlsx" }
```

### A formatação das planilhas

Do XLSX (e do XLSM) vêm a fonte (negrito, itálico, sublinhado, tachado, cor e tamanho), o fundo, as bordas,
o alinhamento, a quebra de linha, as células mescladas e a largura das colunas. Célula sem cor
própria usa as cores do tema (claro ou escuro). XLS, ODS e CSV aparecem só com os valores (as
mescladas do XLS também).

### Copiar

O Ctrl+C (ou o "Copiar" do menu) numa seleção da planilha grava duas formas na área de
transferência: o texto com tabulações e uma tabela HTML com o estilo de cada célula e as
mescladas. O Excel, o LibreOffice e os editores de texto colam a tabela já formatada; quem só
entende texto recebe as tabulações.

### Fechar e contar as páginas

Esvaziar o `file` fecha o documento: o visualizador volta ao vazio, sem evento. Um PDF sem
nenhuma página (cortado no meio) dá `on_error` com `corrupt`. Enquanto o documento é lido em
outra thread, o `page_count` dá 0 sem travar a tela (o fim chega no `on_load`). No Rust, quem
precisa esperar usa o `wait_page_count`.
