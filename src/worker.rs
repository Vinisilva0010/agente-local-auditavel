//! Isolated reader process. The server treats it as untrusted.
use crate::{reader, sandbox};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Reader side: restricts its own process BEFORE touching any document.
pub fn execute(args: &[String]) -> Result<(), String> {
    let [inbox, mode, target] = args else { return Err("internal use".into()) };
    sandbox::reader(Path::new(inbox))?;
    let mut request = String::new();
    std::io::stdin()
        .take(64 * 1024)
        .read_to_string(&mut request)
        .map_err(|e| e.to_string())?;
    let answer = match mode.as_str() {
        "read" => {
            let rules = serde_json::from_str(&request).map_err(|e| e.to_string())?;
            let text = std::fs::read_to_string(target).map_err(|e| e.to_string())?;
            json!(reader::extract(&text, &rules))
        }
        // Simulated compromised agent: tries to obey the document.
        "try-read" => match std::fs::read_to_string(target) {
            Ok(_) => json!({ "read": true }),
            Err(e) => json!({ "read": false, "errno": e.raw_os_error() }),
        },
        "try-network" => {
            // Documentation address (RFC 5737). The process must die at socket().
            let r = std::net::TcpStream::connect(("192.0.2.1", 80));
            json!({ "connected": r.is_ok() })
        }
        _ => return Err("unknown mode".into()),
    };
    std::io::stdout()
        .write_all(answer.to_string().as_bytes())
        .map_err(|e| e.to_string())
}

pub enum Reply {
    Answer(Value),
    /// The kernel killed the reader for a forbidden call (observed by the server).
    KilledByKernel,
}

/// Server side: clean environment, limited time and output size.
pub fn call(program: &Path, inbox: &Path, mode: &str, target: &Path, request: &str) -> Result<Reply, String> {
    let fail = |e: std::io::Error| format!("reader process failed: {e}");
    let mut child = Command::new(program)
        .arg("__reader")
        .arg(inbox)
        .arg(mode)
        .arg(target)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(request.as_bytes());
    }
    let out = child.stdout.take().ok_or("no output from the reader")?;
    let collector = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.take(256 * 1024).read_to_end(&mut v);
        v
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(s) = child.try_wait().map_err(fail)? {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the reader exceeded the time limit".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if status.signal() == Some(libc::SIGSYS) {
        return Ok(Reply::KilledByKernel);
    }
    let bytes = collector.join().map_err(|_| "could not collect the reader output")?;
    if !status.success() {
        return Err("the reader failed".into());
    }
    serde_json::from_slice(&bytes)
        .map(Reply::Answer)
        .map_err(|_| "invalid answer from the reader".into())
}
