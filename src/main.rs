mod avaliacao;
mod http;
mod leitor;
mod portao;
mod prova;
mod sandbox;
mod servidor;
mod trabalhador;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        None => servidor::rodar(),
        Some("eval") => avaliacao::cli(&args[1..]),
        Some("__leitor") => trabalhador::executar(&args[1..]),
        Some(_) => Err("comando desconhecido. Rode: ./scripts/dev.sh".into()),
    };
    if let Err(e) = r {
        eprintln!("ERRO: {e}");
        std::process::exit(1);
    }
}
