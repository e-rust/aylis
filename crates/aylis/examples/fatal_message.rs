//! A mensagem de erro sem `Application` nem `Ui` (`aylis::fatal_message`): a janela do Aylis só
//! com a caixa de erro, que espera o OK. `AYLIS_SNAPSHOT=pasta` grava a imagem e fecha.

fn main() {
    aylis::fatal_message("Não deu para abrir", "O arquivo de configuração está corrompido.\nApague-o e abra o app de novo.");
    println!("depois do OK");
}
