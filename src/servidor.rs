use crate::{http, leitor};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

const PAGINA: &str = include_str!("../web/index.html");
const ESTILO: &str = include_str!("../web/app.css");
const SCRIPT: &str = include_str!("../web/app.js");

struct App {
    entrada: PathBuf,
}

/// Copia as fixtures sintéticas para a pasta local de dados.
fn semear(entrada: &PathBuf) -> std::io::Result<()> {
    std::fs::create_dir_all(entrada)?;
    for (nome, texto) in [
        ("01-limpo.txt", include_str!("../fixtures/sinteticos/01-limpo.txt")),
        ("02-incerto.txt", include_str!("../fixtures/sinteticos/02-incerto.txt")),
        ("03-malicioso.txt", include_str!("../fixtures/sinteticos/03-malicioso.txt")),
        ("04-acao.txt", include_str!("../fixtures/sinteticos/04-acao.txt")),
    ] {
        std::fs::write(entrada.join(nome), texto)?;
    }
    Ok(())
}

fn escutar() -> Result<TcpListener, String> {
    (7878..7898)
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok())
        .ok_or_else(|| "portas 7878-7897 ocupadas. Feche a outra instância e rode ./scripts/dev.sh".into())
}

pub fn rodar() -> Result<(), String> {
    let entrada = PathBuf::from(".data/entrada");
    semear(&entrada).map_err(|e| format!("não consegui preparar .data: {e}. Rode: rm -rf .data && ./scripts/dev.sh"))?;
    let escuta = escutar()?;
    let porta = escuta.local_addr().map_err(|e| e.to_string())?.port();
    println!("\n  Abra no navegador:  http://127.0.0.1:{porta}/\n  Ctrl+C para parar.\n");
    let app = Arc::new(App { entrada });
    for fluxo in escuta.incoming().flatten() {
        let app = app.clone();
        std::thread::spawn(move || atender(&app, &fluxo));
    }
    Ok(())
}

fn atender(app: &App, fluxo: &TcpStream) {
    let Some(p) = http::ler(fluxo) else { return };
    match (p.metodo.as_str(), p.caminho.as_str()) {
        ("GET", "/") => http::responder(fluxo, 200, "text/html", PAGINA.as_bytes()),
        ("GET", "/app.css") => http::responder(fluxo, 200, "text/css", ESTILO.as_bytes()),
        ("GET", "/app.js") => http::responder(fluxo, 200, "text/javascript", SCRIPT.as_bytes()),
        ("GET", "/api/documentos") => responder_json(fluxo, documentos(app)),
        ("GET", "/api/ler") => responder_json(fluxo, ler(app, p.consulta.trim_start_matches("nome="))),
        _ => http::responder(fluxo, 404, "text/plain", b"nao encontrado"),
    }
}

fn responder_json(fluxo: &TcpStream, r: Result<Value, String>) {
    let (codigo, v) = match r {
        Ok(v) => (200, v),
        Err(e) => (400, json!({ "erro": e })),
    };
    http::responder(fluxo, codigo, "application/json", v.to_string().as_bytes());
}

fn documentos(app: &App) -> Result<Value, String> {
    let mut nomes: Vec<String> = std::fs::read_dir(&app.entrada)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    nomes.sort();
    Ok(json!(nomes))
}

fn ler(app: &App, nome: &str) -> Result<Value, String> {
    if nome.contains('/') || nome.contains("..") {
        return Err("nome inválido".into());
    }
    let texto = std::fs::read_to_string(app.entrada.join(nome)).map_err(|_| "documento não encontrado")?;
    let regras: leitor::Regras = serde_json::from_str(leitor::REGRAS_ATUAIS).map_err(|e| e.to_string())?;
    Ok(json!({ "texto": texto, "leitura": leitor::extrair(&texto, &regras) }))
}
