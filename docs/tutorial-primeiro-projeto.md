# Seu primeiro projeto

Em uns dez minutos: uma tela que pergunta o seu nome e responde "Olá, …!". Você vai criar o
projeto, montar a tela no designer, ligar o clique do botão e executar.

![O app pronto](img/tutorial-app.png)

## 1. Instale a IDE

Baixe o instalador nas [versões do Aylis](https://github.com/e-rust/aylis/releases) e abra a
IDE. Em **Ferramentas → Verificar ambiente**, ela confere o que falta para compilar (o Rust e
o que ele pede no sistema).

## 2. Crie o projeto

Na tela inicial, clique em **Novo projeto…** e dê o nome `OlaNome`. A IDE cria a pasta do projeto
com um form vazio, o `frmPrincipal`, e abre o designer.

![A tela inicial da IDE](img/tutorial-inicio.png)

## 3. Monte a tela

Da **Paleta**, à direita, arraste para o form, nesta ordem: um `Label`, um `Edit`, um
`Button` e outro `Label`. Depois, com cada um escolhido, ajuste no **Object Inspector**, à
esquerda:

| Componente | Nome | Propriedades |
|---|---|---|
| Label | `lblPergunta` | `text` = Qual é o seu nome? |
| Edit | `edtNome` | `placeholder` = Digite o seu nome |
| Button | `btnSaudar` | `text` = Saudar |
| Label | `lblResposta` | `font_size` = 20, `bold` ligado |

Em todos, `align` = `top`: um fica embaixo do outro, na largura do form.

![O designer com o form montado](img/tutorial-designer.png)

## 4. Ligue o clique

Dê dois cliques no botão **Saudar**, no designer. A IDE cria o handler `btn_saudar_click`,
liga ao evento `on_click` do botão e abre o código no lugar dele (**F12** alterna entre o
designer e o código).

## 5. Escreva o código

O handler lê o nome do `Edit` e escreve a saudação no `Label`:

```rust
// rust/src/forms/principal.rs
impl FrmPrincipal {
    pub fn btn_saudar_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let nome = self.edtNome.text(ui);
        self.lblResposta.set_text(ui, format!("Olá, {nome}!"));
    }
}
```

Os nomes `edtNome` e `lblResposta` vêm do form: a IDE gera o acesso tipado a cada
componente, então um nome errado é erro de compilação, não uma falha na hora de rodar.

O handler recebe quem disparou já com a classe dele (`sender`, o `Button`) e, nos eventos que
levam um valor, o valor no tipo: o `on_change` de um `DateEdit` recebe a data, o de um
`TrackBar` o número, o de um `CheckBox` o `bool`. O handler escrito do jeito de antes (com o
evento inteiro, `args: &EventArgs`) continua funcionando.

## 6. Execute

Aperte **F9**. A IDE gera o código, verifica o projeto, compila e abre o app. Digite um nome
e clique em **Saudar**.

![O app rodando](img/tutorial-app.png)

O projeto pronto está no repositório, em `examples/OlaNome` (com um detalhe a mais: sem nome,
ele saúda o mundo).

## Próximos passos

- [Seu primeiro componente](tutorial-componente.md): um botão novo, feito a partir do
  `Button`.
- [Como o Aylis funciona](funcionamento.md): componentes, layout, eventos e temas.
- [Gravar as alterações no banco](gravar-alteracoes.md): telas de cadastro com o
  `ClientDataSet`.
