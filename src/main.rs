mod http;
mod leitor;
mod servidor;

fn main() {
    if let Err(e) = servidor::rodar() {
        eprintln!("ERRO: {e}");
        std::process::exit(1);
    }
}
