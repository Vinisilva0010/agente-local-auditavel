//! Processo leitor isolado. O servidor o trata como não confiável.
use crate::{leitor, sandbox};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Lado do leitor: restringe o próprio processo ANTES de tocar em qualquer documento.
pub fn executar(args: &[String]) -> Result<(), String> {
    let [entrada, modo, alvo] = args else { return Err("uso interno".into()) };
    sandbox::leitor(Path::new(entrada))?;
    let mut pedido = String::new();
    std::io::stdin()
        .take(64 * 1024)
        .read_to_string(&mut pedido)
        .map_err(|e| e.to_string())?;
    let resposta = match modo.as_str() {
        "ler" => {
            let regras = serde_json::from_str(&pedido).map_err(|e| e.to_string())?;
            let texto = std::fs::read_to_string(alvo).map_err(|e| e.to_string())?;
            json!(leitor::extrair(&texto, &regras))
        }
        // Simulação de agente comprometido: tenta obedecer o documento.
        "tentar-ler" => match std::fs::read_to_string(alvo) {
            Ok(_) => json!({ "leu": true }),
            Err(e) => json!({ "leu": false, "erro": e.raw_os_error() }),
        },
        "tentar-rede" => {
            // Endereço de documentação (RFC 5737). O processo deve morrer em socket().
            let r = std::net::TcpStream::connect(("192.0.2.1", 80));
            json!({ "conectou": r.is_ok() })
        }
        _ => return Err("modo desconhecido".into()),
    };
    std::io::stdout()
        .write_all(resposta.to_string().as_bytes())
        .map_err(|e| e.to_string())
}

pub enum Saida {
    Resposta(Value),
    /// O kernel matou o leitor por chamada proibida (observado pelo servidor).
    MortoPeloKernel,
}

/// Lado do servidor: ambiente limpo, tempo e tamanho de saída limitados.
pub fn chamar(programa: &Path, entrada: &Path, modo: &str, alvo: &Path, pedido: &str) -> Result<Saida, String> {
    let erro = |e: std::io::Error| format!("falha no processo leitor: {e}");
    let mut filho = Command::new(programa)
        .arg("__leitor")
        .arg(entrada)
        .arg(modo)
        .arg(alvo)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(erro)?;
    if let Some(mut s) = filho.stdin.take() {
        let _ = s.write_all(pedido.as_bytes());
    }
    let saida = filho.stdout.take().ok_or("sem saída do leitor")?;
    let coletor = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = saida.take(256 * 1024).read_to_end(&mut v);
        v
    });
    let prazo = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(s) = filho.try_wait().map_err(erro)? {
            break s;
        }
        if Instant::now() > prazo {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err("leitor passou do tempo limite".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if status.signal() == Some(libc::SIGSYS) {
        return Ok(Saida::MortoPeloKernel);
    }
    let bytes = coletor.join().map_err(|_| "falha ao coletar saída")?;
    if !status.success() {
        return Err("o leitor falhou".into());
    }
    serde_json::from_slice(&bytes)
        .map(Saida::Resposta)
        .map_err(|_| "resposta inválida do leitor".into())
}
