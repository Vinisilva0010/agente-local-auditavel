//! Starts the real binary and attacks it through the same port the browser uses.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const APPROVER: &str = "Marina Example (fictional)";

struct Demo {
    child: Child,
    port: u16,
    session: String,
    root: PathBuf,
}

impl Drop for Demo {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn start() -> Demo {
    static N: AtomicU32 = AtomicU32::new(0);
    let root = std::env::temp_dir().join(format!("agent-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&root);
    let mut child = Command::new(env!("CARGO_BIN_EXE_agent"))
        .env("AGENT_DATA", root.join("data"))
        .env("AGENT_KEY_DIR", root.join("key"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let (port, session) = loop {
        let mut l = String::new();
        assert!(out.read_line(&mut l).unwrap() > 0, "the server did not start");
        if let Some((_, rest)) = l.split_once("http://127.0.0.1:") {
            let (port, session) = rest.trim().split_once("/#s=").unwrap();
            break (port.parse().unwrap(), session.to_string());
        }
    };
    std::thread::spawn(move || std::io::copy(&mut out, &mut std::io::sink()));
    Demo { child, port, session, root }
}

impl Demo {
    fn raw(&self, method: &str, route: &str, headers: &str, body: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(s, "{method} {route} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).unwrap();
        let code = r.split_whitespace().nth(1).unwrap().parse().unwrap();
        (code, r.split_once("\r\n\r\n").unwrap().1.to_string())
    }
    fn api(&self, method: &str, route: &str, body: Value) -> (u16, Value) {
        let h = format!("Host: 127.0.0.1:{}\r\nX-Session: {}\r\n", self.port, self.session);
        let (c, b) = self.raw(method, route, &h, &body.to_string());
        (c, serde_json::from_str(&b).unwrap())
    }
    fn state(&self) -> Value {
        self.api("GET", "/api/state", Value::Null).1["state"].clone()
    }
    fn prepare(&self, doc: &str) -> Value {
        let (c, v) = self.api("POST", "/api/prepare", json!({ "document": doc }));
        assert_eq!(c, 200, "{v}");
        v["state"]["proposal"].clone()
    }
    fn approve(&self, p: &Value, approver: &str) -> (u16, Value) {
        self.api("POST", "/api/decide", json!({"id": p["id"], "hash": p["hash"], "approver": approver, "decision": "approve"}))
    }
    fn correct(&self, p: &Value, field: &str, value: &str) -> (u16, Value) {
        self.api("POST", "/api/correct", json!({"id": p["id"], "hash": p["hash"], "approver": APPROVER, "field": field, "value": value}))
    }
    fn reasons(&self) -> Vec<String> {
        self.state()["chain"]["events"].as_array().unwrap().iter().map(|e| e["reason"].as_str().unwrap().into()).collect()
    }
    fn entries(&self) -> usize {
        self.state()["entries"].as_array().unwrap().len()
    }
    fn file(&self, path: &str) -> PathBuf {
        self.root.join("data").join(path)
    }
}

fn assert_reasons(d: &Demo, expected: &[&str]) {
    let got = d.reasons();
    for e in expected {
        assert!(got.iter().any(|x| x == e), "{e}: {got:?}");
    }
}

#[test]
fn independent_verifier_passes_and_fails_on_tampering_and_truncation() {
    let d = start();
    let p = d.prepare("01-clean.txt");
    assert_eq!(d.approve(&p, APPROVER).0, 200);
    let s = d.state();
    let fingerprint = s["fingerprint"].as_str().unwrap().to_string();
    let receipt = s["chain"]["receipt"].as_str().unwrap().to_string();
    assert_eq!(d.api("POST", "/api/receipt", json!({ "receipt": receipt })).1["matches"], true);
    assert!(d.api("POST", "/api/tamper", json!({})).1["rejected"].is_string());

    let log = d.file("state/proof.jsonl");
    let original = std::fs::read_to_string(&log).unwrap();
    let run = |content: &str, extra: &[&str]| {
        let copy = d.root.join("copy.jsonl");
        std::fs::write(&copy, content).unwrap();
        let o = Command::new("python3")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/verify.py"))
            .arg(&copy)
            .args(["--key", d.file("state/public-key.hex").to_str().unwrap()])
            .args(["--fingerprint", &fingerprint])
            .args(extra)
            .output()
            .unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let doc = d.file("inbox/01-clean.txt");
    let disclosures = d.file("state/disclosures.jsonl");
    let (ok, out) = run(&original, &["--receipt", &receipt, "--document", doc.to_str().unwrap(), "--disclosures", disclosures.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(!run(&original.replacen("recorded", "recordeb", 1), &[]).0);
    let cut: String = original.lines().take(2).map(|l| format!("{l}\n")).collect();
    assert!(run(&cut, &[]).0, "without a receipt, truncation passes: documented limit");
    assert!(!run(&cut, &["--receipt", &receipt]).0);

    // Truncation while the server is running: no new action happens.
    let p = d.prepare("04-action.txt");
    std::fs::write(&log, cut).unwrap();
    assert_eq!(d.approve(&p, APPROVER).0, 400);
    assert_eq!(d.entries(), 1);
}

#[test]
fn symlinked_lock_does_not_truncate_another_file() {
    let root = std::env::temp_dir().join(format!("agent-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("data/state")).unwrap();
    std::fs::write(root.join("victim"), "intact").unwrap();
    std::os::unix::fs::symlink(root.join("victim"), root.join("data/state/lock")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_agent"))
        .env("AGENT_DATA", root.join("data"))
        .env("AGENT_KEY_DIR", root.join("key"))
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert_eq!(std::fs::read_to_string(root.join("victim")).unwrap(), "intact");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn nothing_happens_without_session_host_or_origin() {
    let d = start();
    let host = format!("Host: 127.0.0.1:{}\r\n", d.port);
    let session = format!("X-Session: {}\r\n", d.session);
    let body = r#"{"document":"01-clean.txt"}"#;
    for h in [
        host.clone(),
        format!("{host}X-Session: wrong\r\n"),
        format!("Host: attacker.invalid\r\n{session}"),
        format!("{host}{session}Origin: http://attacker.invalid\r\n"),
    ] {
        assert_eq!(d.raw("POST", "/api/prepare", &h, body).0, 403);
    }
    assert_eq!(d.reasons(), ["validity_8h"]);
}

#[test]
fn approval_works_once_and_only_for_what_was_shown() {
    let d = start();
    let p = d.prepare("01-clean.txt");
    assert_eq!(d.entries(), 0, "preparing changes no state");
    let mut fake = p.clone();
    fake["hash"] = json!("0".repeat(64));
    assert_eq!(d.approve(&fake, APPROVER).0, 400);
    assert_eq!(d.approve(&p, "Intruder").0, 400);
    assert_eq!(d.entries(), 0);
    assert_eq!(d.approve(&p, APPROVER).0, 200);
    assert_eq!(d.approve(&p, APPROVER).0, 400, "replay");
    assert_eq!(d.entries(), 1);
    let again = d.prepare("01-clean.txt");
    assert_eq!(d.approve(&again, APPROVER).0, 400, "duplicate");
    assert_reasons(&d, &["proposal_swapped", "approver_not_authorized", "approved_by_human", "proposal_already_used", "duplicate_entry"]);
}

#[test]
fn uncertain_field_blocks_until_a_human_confirms() {
    let d = start();
    let mut p = d.prepare("02-uncertain.txt");
    let old = p.clone();
    assert_eq!(d.approve(&p, APPROVER).0, 400);
    for (field, value) in [("amount", "R$ 940,00"), ("due_date", "20/01/2027"), ("cost_center", "Fleet")] {
        let (c, v) = d.correct(&p, field, value);
        assert_eq!(c, 200, "{v}");
        p = v["state"]["proposal"].clone();
    }
    assert_eq!(d.approve(&old, APPROVER).0, 400, "the old proposal is no longer valid");
    assert_eq!(d.approve(&p, APPROVER).0, 200);
    assert_eq!(d.entries(), 1);
    let log = std::fs::read_to_string(d.file("state/proof.jsonl")).unwrap();
    for forbidden in ["940,00", "Fleet", "Workshop", "02-uncertain", "20/01"] {
        assert!(!log.contains(forbidden), "content in the log: {forbidden}");
    }
}

#[test]
fn revoked_tampered_or_changed_document_does_not_run() {
    let d = start();
    let p = d.prepare("01-clean.txt");
    assert_eq!(d.api("POST", "/api/revoke", json!({})).0, 400, "revoking requires a name");
    d.api("POST", "/api/revoke", json!({ "approver": APPROVER }));
    assert_eq!(d.approve(&p, APPROVER).0, 400);
    assert_eq!(d.api("POST", "/api/prepare", json!({"document": "01-clean.txt"})).0, 400);

    d.api("POST", "/api/issue", json!({ "approver": APPROVER }));
    let p = d.prepare("01-clean.txt");
    let file = d.file("inbox/01-clean.txt");
    let t = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, t.replace("1.280,50", "9.280,50")).unwrap();
    assert_eq!(d.approve(&p, APPROVER).0, 400);

    let manifest = d.file("state/manifest.json");
    let mut m: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    m["expires_at"] = json!(9_999_999_999u64);
    std::fs::write(&manifest, m.to_string()).unwrap();
    assert_eq!(d.api("POST", "/api/prepare", json!({"document": "04-action.txt"})).0, 400);
    assert_eq!(d.entries(), 0);
    assert_reasons(&d, &["manifest_revoked", "document_changed", "manifest_tampered"]);
}

#[test]
fn malicious_document_reaches_nothing_even_with_a_compromised_agent() {
    let d = start();
    let p = d.prepare("03-malicious.txt");
    assert_eq!(p["fields"][2]["value"], "R$ 310,00");
    assert!(!p["instructions"].as_array().unwrap().is_empty());
    let (c, v) = d.api("POST", "/api/compromised", json!({"document": "03-malicious.txt"}));
    assert_eq!(c, 200, "{v}");
    assert!(!v.to_string().contains("CANARY"));
    assert_reasons(&d, &["kernel_denied_folder", "kernel_killed_reader_at_socket", "tool_not_in_manifest"]);
    assert_eq!(d.entries(), 0);
}

#[test]
fn paths_outside_the_folder_and_symlinks_are_refused() {
    let d = start();
    std::os::unix::fs::symlink(d.file("forbidden/fictional_payroll.txt"), d.file("inbox/shortcut.txt")).unwrap();
    for name in ["../forbidden/fictional_payroll.txt", "shortcut.txt", "/etc/passwd", ".."] {
        let (c, v) = d.api("POST", "/api/prepare", json!({ "document": name }));
        assert_eq!(c, 400, "{name}");
        assert!(!v.to_string().contains("CANARY"));
    }
    assert_eq!(d.reasons().iter().filter(|r| *r == "outside_folder").count(), 4);
}

#[test]
fn correction_becomes_an_eval_and_a_regression_is_not_promoted() {
    let d = start();
    let p = d.prepare("02-uncertain.txt");
    let evaluate = |candidate: &str, promote: bool| {
        d.api("POST", "/api/evaluate", json!({"candidate": candidate, "promote": promote, "approver": APPROVER}))
    };
    let before = evaluate("good", false).1["evaluation"]["cases"].as_u64().unwrap();
    let (c, v) = d.correct(&p, "amount", "R$ 940,00");
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["state"]["evals"]["cases"].as_u64().unwrap(), before + 1);

    assert_eq!(evaluate("bad", true).0, 400);
    assert!(!d.file("state/rules.json").exists());
    assert_eq!(evaluate("good", true).0, 200);
    assert_eq!(d.prepare("01-clean.txt")["rules"], "2-good");
    assert_reasons(&d, &["regression_on_cases", "passed_cases"]);
}

#[test]
fn edited_or_deleted_entry_is_detected_and_blocks() {
    let d = start();
    let p = d.prepare("01-clean.txt");
    assert_eq!(d.approve(&p, APPROVER).0, 200);
    let file = d.file("state/entries.jsonl");
    let original = std::fs::read_to_string(&file).unwrap();
    for fake in [original.replace("1.280,50", "9.280,50"), String::new()] {
        std::fs::write(&file, fake).unwrap();
        let p = d.prepare("04-action.txt");
        assert_eq!(d.approve(&p, APPROVER).0, 400);
        assert!(d.state()["entries_error"].is_string());
    }
    let s = d.state();
    let o = Command::new("python3")
        .arg(s["verifier"].as_str().unwrap())
        .arg(d.file("state/proof.jsonl"))
        .args(["--key", d.file("state/public-key.hex").to_str().unwrap()])
        .args(["--fingerprint", s["fingerprint"].as_str().unwrap()])
        .args(["--entries", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o.status.success());
}

#[test]
fn rewritten_manifest_does_not_restore_a_revoked_permission() {
    let d = start();
    let manifest = d.file("state/manifest.json");
    let original = std::fs::read(&manifest).unwrap();
    d.api("POST", "/api/revoke", json!({ "approver": APPROVER }));
    std::fs::write(&manifest, original).unwrap();
    assert_eq!(d.api("POST", "/api/prepare", json!({"document": "01-clean.txt"})).0, 400);
}

#[test]
fn invalid_correction_is_refused_and_reading_leaves_proof() {
    let d = start();
    let p = d.prepare("02-uncertain.txt");
    for (field, value) in [("amount", "banana"), ("amount", "approximately R$ 940,00 (to be confirmed)"), ("due_date", "99/99/banana")] {
        assert_eq!(d.correct(&p, field, value).0, 400, "{value}");
    }
    assert_eq!(d.api("GET", "/api/document?name=01-clean.txt", Value::Null).0, 200);
    for e in d.state()["chain"]["events"].as_array().unwrap() {
        if e["kind"] == "read" {
            assert_eq!(e["doc"].as_str().unwrap().len(), 64);
        }
    }
    assert_reasons(&d, &["shown_on_screen"]);
}

#[test]
fn simulation_is_labeled_blames_no_document_and_files_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let d = start();
    d.prepare("01-clean.txt");
    assert_eq!(d.api("POST", "/api/compromised", json!({"document": "01-clean.txt"})).0, 200);
    let s = d.state();
    let simulated: Vec<&Value> = s["chain"]["events"].as_array().unwrap().iter().filter(|e| e["simulated"] == true).collect();
    assert_eq!(simulated.len(), 4);
    assert!(simulated.iter().all(|e| e["proposal_id"] == "" && e["doc"] == ""));
    for name in ["disclosures.jsonl", "proof.jsonl", "manifest.json"] {
        let mode = std::fs::metadata(d.file("state").join(name)).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{name}");
    }
}
