//! HTTP mínimo: uma requisição por conexão, tamanhos limitados.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub struct Pedido {
    pub metodo: String,
    pub caminho: String,
    pub consulta: String,
    pub host: String,
    pub origem: Option<String>,
    pub sessao: String,
    pub corpo: Vec<u8>,
}

pub fn ler(fluxo: &TcpStream) -> Option<Pedido> {
    fluxo.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    fluxo.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut r = BufReader::new(fluxo.take(80 * 1024));
    let mut linha = String::new();
    r.read_line(&mut linha).ok()?;
    let mut partes = linha.split_whitespace();
    let metodo = partes.next()?.to_string();
    let alvo = partes.next()?;
    let (caminho, consulta) = alvo.split_once('?').unwrap_or((alvo, ""));
    let mut p = Pedido {
        metodo,
        caminho: caminho.into(),
        consulta: consulta.into(),
        host: String::new(),
        origem: None,
        sessao: String::new(),
        corpo: Vec::new(),
    };
    let mut tamanho = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            return None;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (n, v) = h.split_once(':')?;
        let v = v.trim();
        match n.to_ascii_lowercase().as_str() {
            "host" => p.host = v.into(),
            "origin" => p.origem = Some(v.into()),
            "x-sessao" => p.sessao = v.into(),
            "content-length" => tamanho = v.parse().ok()?,
            _ => {}
        }
    }
    if tamanho > 64 * 1024 {
        return None;
    }
    p.corpo = vec![0; tamanho];
    r.read_exact(&mut p.corpo).ok()?;
    Some(p)
}

pub fn responder(mut fluxo: &TcpStream, codigo: u16, tipo: &str, corpo: &[u8]) {
    let cabecalho = format!(
        "HTTP/1.1 {codigo} -\r\nContent-Type: {tipo}; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\r\n",
        corpo.len()
    );
    let _ = fluxo.write_all(cabecalho.as_bytes());
    let _ = fluxo.write_all(corpo);
}
