//! Minimal HTTP: one request per connection, bounded sizes.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub host: String,
    pub origin: Option<String>,
    pub session: String,
    pub body: Vec<u8>,
}

pub fn read(stream: &TcpStream) -> Option<Request> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut r = BufReader::new(stream.take(80 * 1024));
    let mut first = String::new();
    r.read_line(&mut first).ok()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut p = Request {
        method,
        path: path.into(),
        query: query.into(),
        host: String::new(),
        origin: None,
        session: String::new(),
        body: Vec::new(),
    };
    let mut length = 0usize;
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
            "origin" => p.origin = Some(v.into()),
            "x-session" => p.session = v.into(),
            "content-length" => length = v.parse().ok()?,
            _ => {}
        }
    }
    if length > 64 * 1024 {
        return None;
    }
    p.body = vec![0; length];
    r.read_exact(&mut p.body).ok()?;
    Some(p)
}

pub fn respond(mut stream: &TcpStream, code: u16, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {code} -\r\nContent-Type: {content_type}; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}
