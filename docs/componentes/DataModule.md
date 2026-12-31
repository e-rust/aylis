### Quando usar

Um DataModule guarda o que não aparece na tela e serve a vários forms: os `ClientDataSet` e os
`DataSource`, os `Timer`, os diálogos, o `HttpClient` e a regra de negócio que os usa. Ele aparece
no designer como uma área vazia, com um ícone para cada componente, e nunca abre janela. Nos
projetos de console, de serviço e de API não há forms: o programa inteiro parte de DataModules.

### Usar em um form

O form diz em `uses` quais DataModules usa, e as ligações dele valem pelo caminho:

```json
{
  "class": "Form", "name": "frmClientes", "uses": ["dmDados"],
  "children": [
    { "class": "DataGrid", "name": "grdClientes", "data_source": "dmDados.dsClientes" }
  ]
}
```

No código, o acesso tipado é o mesmo dos forms: `dmDados.cdsClientes`. O aplicativo cria os
DataModules marcados para o início antes do primeiro form.

### Quando o `on_create` dispara

O `on_create` é disparado pelo `Application`, no `run`, quando todos os DataModules do início já
existem e o app já registrou os handlers: um DataModule pode contar com os outros ali. O de um
DataModule criado depois (`create_form`, ou pelo `uses` de um form) dispara assim que ele é criado.

Quem carrega o JSON por conta própria, com o `aylis_json::load`, recebe só os componentes: ninguém
dispara o `on_create`. É o caso de um teste sem o `Application`; se ele precisa do que o `on_create`
faz, chame o método do handler.
