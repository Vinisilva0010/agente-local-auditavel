mod evals;
mod gate;
mod http;
mod proof;
mod reader;
mod sandbox;
mod server;
mod worker;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        None => server::run(),
        Some("eval") => evals::cli(&args[1..]),
        Some("__reader") => worker::execute(&args[1..]),
        Some(_) => Err("unknown command. Run: ./scripts/dev.sh".into()),
    };
    if let Err(e) = r {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}
