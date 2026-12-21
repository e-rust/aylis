//! Cria um projeto do Aylis pela linha de comando (como um `cargo new`).
//!
//! ```text
//! cargo run -p aylis-project --example new_project -- <pasta> <nome>
//! ```

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(dir), Some(name)) = (args.first(), args.get(1)) else {
        eprintln!("uso: novo <pasta> <nome>");
        std::process::exit(2);
    };
    match aylis_project::create(std::path::Path::new(dir), name) {
        Ok(project) => println!("projeto criado: {}", project.path.display()),
        Err(e) => {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
    }
}
