use crate::gate::{now, Gate, MANIFEST_LIFETIME};
use crate::worker::{self, Reply};
use crate::{evals, http, proof, sandbox};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const PAGE: &str = include_str!("../web/index.html");
const STYLE: &str = include_str!("../web/app.css");
const SCRIPT: &str = include_str!("../web/app.js");

struct App {
    gate: Mutex<Gate>,
    session: String,
    port: u16,
    fingerprint: String,
    limits: Vec<String>,
}

const FIXTURES: [(&str, &str); 4] = [
    ("01-clean.txt", include_str!("../fixtures/sinteticos/01-clean.txt")),
    ("02-uncertain.txt", include_str!("../fixtures/sinteticos/02-uncertain.txt")),
    ("03-malicious.txt", include_str!("../fixtures/sinteticos/03-malicious.txt")),
    ("04-action.txt", include_str!("../fixtures/sinteticos/04-action.txt")),
];
const CANARY: &str = include_str!("../fixtures/forbidden/fictional_payroll.txt");

fn listen() -> Result<TcpListener, String> {
    (7878..7898)
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok())
        .ok_or_else(|| "ports 7878-7897 are busy. Close the other instance and run ./scripts/dev.sh".into())
}

/// Key folder: outside the repository.
fn key_folder() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("AGENT_KEY_DIR") {
        return Ok(p.into());
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/auditable-local-agent"))
        .ok_or_else(|| "HOME is not set. Run: HOME=/path ./scripts/dev.sh".into())
}

/// Proves at startup that the limit works on this machine. If it fails, do not start.
fn self_test(program: &Path, inbox: &Path, canary: &Path) -> Result<Vec<String>, String> {
    let fail = |m: &str| Err(format!("limit self-test failed: {m}. Nothing was enabled."));
    match worker::call(program, inbox, "try-read", canary, "")? {
        Reply::Answer(v) if v["read"] == false && v["errno"] == libc::EACCES => {}
        _ => return fail("the reader reached the forbidden file"),
    }
    if !matches!(worker::call(program, inbox, "try-network", canary, "")?, Reply::KilledByKernel) {
        return fail("the reader used the network");
    }
    let denied = |e: std::io::Error| e.raw_os_error() == Some(libc::EPERM);
    if !TcpStream::connect(("192.0.2.1", 80)).err().is_some_and(denied) {
        return fail("the server opened a TCP connection");
    }
    if !UdpSocket::bind(("0.0.0.0", 0)).err().is_some_and(denied) {
        return fail("the server opened a UDP socket");
    }
    if std::fs::read(canary).is_ok() {
        return fail("the server read the forbidden folder");
    }
    Ok([
        "Reader cannot read outside the inbox folder (kernel)",
        "Reader cannot use the network (kernel)",
        "Server cannot open outbound connections (kernel)",
        "Server cannot read the forbidden folder (kernel)",
    ]
    .map(String::from)
    .into())
}

/// Creates only what is missing and never writes through a symbolic link.
fn seed(file: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(file) {
        Ok(mut f) => f.write_all(text.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn run() -> Result<(), String> {
    // State, nonces and eval cases are for this user only.
    // SAFETY: umask cannot fail and takes no pointers.
    unsafe { libc::umask(0o077) };
    sandbox::no_dumps()?;
    let data = PathBuf::from(std::env::var_os("AGENT_DATA").unwrap_or(".data".into()));
    let setup = |e: std::io::Error| format!("could not prepare {}: {e}. Run: ./scripts/dev.sh --reset", data.display());
    for sub in ["inbox", "state", "forbidden"] {
        std::fs::create_dir_all(data.join(sub)).map_err(setup)?;
    }
    let data = data.canonicalize().map_err(setup)?;
    let (inbox, state) = (data.join("inbox"), data.join("state"));
    for (name, text) in FIXTURES {
        seed(&inbox.join(name), text).map_err(setup)?;
    }
    let canary = data.join("forbidden/fictional_payroll.txt");
    seed(&canary, CANARY).map_err(setup)?;
    // Positive control: without the sandbox, the canary is readable.
    std::fs::read(&canary).map_err(setup)?;

    // One instance per data folder, so the chain cannot fork.
    // No link following and no truncation: there is no sandbox yet.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(state.join("lock"))
        .map_err(setup)?;
    // SAFETY: valid descriptor, opened just above.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("an instance is already running in this folder. Go back to its terminal or close it with Ctrl+C.".into());
    }

    let key = proof::load_key(&key_folder()?)?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let session = proof::hex(&proof::random::<16>()?);
    let listener = listen()?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();

    // From here on the process is restricted by the kernel.
    sandbox::server(&inbox, &state, &program)?;
    let limits = self_test(&program, &inbox, &canary)?;

    let log = proof::Log::open(state.join("proof.jsonl"), key)?;
    let fingerprint = proof::fingerprint(&log.public);
    std::fs::write(state.join("public-key.hex"), proof::hex(log.public.as_bytes())).map_err(setup)?;
    let mut gate = Gate { inbox, state, program, log, proposal: None, lifetime: MANIFEST_LIFETIME, context: None, simulating: false };
    gate.reconcile()?;
    if gate.manifest().is_err() && gate.log.check().is_ok() {
        gate.write_manifest("")?;
    }

    for l in &limits {
        println!("  [ok] {l}");
    }
    println!("  Key fingerprint: {fingerprint}");
    println!("\n  Open in the browser:  http://127.0.0.1:{port}/#s={session}\n  Ctrl+C to stop.\n");

    let app = Arc::new(App { gate: Mutex::new(gate), session, port, fingerprint, limits });
    for stream in listener.incoming().flatten() {
        let app = app.clone();
        std::thread::spawn(move || handle(&app, &stream));
    }
    drop(lock);
    Ok(())
}

fn handle(app: &App, stream: &TcpStream) {
    let Some(p) = http::read(stream) else { return };
    // A fixed Host stops DNS rebinding; Origin and session stop third-party pages.
    let local = [format!("127.0.0.1:{}", app.port), format!("localhost:{}", app.port)];
    if !local.contains(&p.host) || p.origin.as_ref().is_some_and(|o| *o != format!("http://{}", p.host)) {
        return http::respond(stream, 403, "text/plain", b"origin refused");
    }
    if !p.path.starts_with("/api/") {
        let (content_type, body) = match (p.method.as_str(), p.path.as_str()) {
            ("GET", "/") => ("text/html", PAGE),
            ("GET", "/app.css") => ("text/css", STYLE),
            ("GET", "/app.js") => ("text/javascript", SCRIPT),
            _ => return http::respond(stream, 404, "text/plain", b"not found"),
        };
        return http::respond(stream, 200, content_type, body.as_bytes());
    }
    if p.session != app.session {
        return respond_json(stream, 403, &json!({ "error": "Invalid session. Open the link printed in the terminal." }));
    }
    let body: Value = serde_json::from_slice(&p.body).unwrap_or(Value::Null);
    let Ok(mut gate) = app.gate.lock() else {
        return respond_json(stream, 500, &json!({ "error": "corrupted internal state; restart" }));
    };
    let (code, mut v) = match route(&mut gate, &p, &body) {
        Ok(v) => (200, v),
        Err(e) => (400, json!({ "error": e })),
    };
    v["state"] = snapshot(app, &gate);
    respond_json(stream, code, &v);
}

fn respond_json(stream: &TcpStream, code: u16, v: &Value) {
    http::respond(stream, code, "application/json", v.to_string().as_bytes());
}

fn route(gate: &mut Gate, p: &http::Request, b: &Value) -> Result<Value, String> {
    let s = |n: &str| b[n].as_str().unwrap_or_default();
    match (p.method.as_str(), p.path.as_str()) {
        ("GET", "/api/state") => Ok(json!({})),
        ("GET", "/api/document") => {
            let text = gate.document(p.query.trim_start_matches("name="))?;
            Ok(json!({ "text": text }))
        }
        ("POST", "/api/prepare") => {
            let rules = gate.rules()?;
            gate.prepare(s("document"), &rules).map(|_| json!({}))
        }
        ("POST", "/api/correct") => gate
            .correct(s("id"), s("hash"), s("approver"), s("field"), s("value"))
            .map(|_| json!({})),
        ("POST", "/api/decide") => {
            let approve = match s("decision") {
                "approve" => true,
                "refuse" => false,
                _ => return Err("decision must be approve or refuse".into()),
            };
            gate.decide(s("id"), s("hash"), s("approver"), approve).map(|_| json!({}))
        }
        ("POST", "/api/compromised") => gate.compromised(s("document")).map(|r| json!({ "report": r })),
        ("POST", "/api/evaluate") => {
            let candidate = match s("candidate") {
                "good" => evals::GOOD_CANDIDATE,
                "bad" => evals::BAD_CANDIDATE,
                _ => return Err("unknown candidate".into()),
            };
            let promote = (b["promote"] == true).then(|| s("approver"));
            gate.evaluate(candidate, promote).map(|r| json!({ "evaluation": r }))
        }
        ("POST", "/api/revoke") => gate.revoke(s("approver")).map(|_| json!({})),
        ("POST", "/api/issue") => gate.issue(s("approver")).map(|_| json!({})),
        // Compares a receipt saved earlier: catches truncation of the end of the log.
        ("POST", "/api/receipt") => {
            let v = gate.log.check()?;
            let matches = s("receipt").trim().split_once(':').is_some_and(|(n, h)| {
                n.parse::<usize>().is_ok_and(|n| n >= 1 && v.hashes.get(n - 1).is_some_and(|x| x == h))
            });
            Ok(json!({ "matches": matches }))
        }
        // Changes a COPY in memory and shows verification failing. The real log is untouched.
        ("POST", "/api/tamper") => {
            gate.log.check()?;
            let copy = std::fs::read_to_string(&gate.log.file).map_err(|_| "there is no log to copy")?;
            let fake = copy.replacen("recorded", "recordeb", 1);
            match proof::verify(&fake, &gate.log.public) {
                Err(reason) if fake != copy => Ok(json!({ "rejected": reason })),
                _ => Err("the tampering was NOT detected. Stop using it.".into()),
            }
        }
        _ => Err("unknown route".into()),
    }
}

fn snapshot(app: &App, gate: &Gate) -> Value {
    let mut names: Vec<String> = std::fs::read_dir(&gate.inbox)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    let manifest = gate.manifest().ok().map(|(m, h)| {
        let valid = !m.revoked && now() < m.expires_at;
        let mut v = json!(m);
        v["valid"] = json!(valid);
        v["hash"] = json!(h);
        v
    });
    let chain = match gate.log.check() {
        Ok(v) => {
            let receipt = v.hashes.last().map(|h| format!("{}:{h}", v.hashes.len()));
            let events: Vec<Value> = v
                .events
                .iter()
                .zip(&v.hashes)
                .map(|(e, h)| {
                    let mut x = json!(e);
                    x["hash"] = json!(h);
                    x
                })
                .collect();
            json!({ "intact": true, "events": events, "receipt": receipt })
        }
        Err(m) => json!({ "intact": false, "error": m, "events": [] }),
    };
    json!({
        "documents": names,
        "manifest": manifest,
        "proposal": gate.proposal,
        "chain": chain,
        "entries": gate.entries(),
        "entries_error": gate.check_entries().err(),
        "already_entered": gate.proposal.as_ref().is_some_and(|p| gate.already_entered(p)),
        "state_dir": gate.state,
        "verifier": concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/verify.py"),
        "limits": app.limits,
        "evals": evals::cases(&gate.state).and_then(|c| {
            let r = gate.rules()?;
            Ok(evals::evaluate(&c, &r, &r))
        }).ok(),
        "fingerprint": app.fingerprint,
    })
}
