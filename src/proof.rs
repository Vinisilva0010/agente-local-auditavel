//! Proof log: lines signed with Ed25519 and chained with SHA-256.
//! Each line: {"payload":"<exact JSON>","sig":"<hex>"}. The signature covers DOMAIN + payload bytes.
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DOMAIN: &[u8] = b"auditable-local-agent/log/v1\n";

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}
pub fn sha(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}
pub fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|e| format!("no /dev/urandom: {e}"))?;
    Ok(b)
}
/// Commitment: without the nonce the content cannot be guessed by brute force.
pub fn commitment(domain: &str, nonce: &[u8], content: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(domain.as_bytes());
    h.update([0]);
    h.update(nonce);
    h.update(content);
    hex(&h.finalize())
}

/// Public key fingerprint, to be checked outside the log.
pub fn fingerprint(v: &VerifyingKey) -> String {
    sha(v.as_bytes())
}

/// Loads the local key or creates a new one (0600) outside the repository.
pub fn load_key(folder: &Path) -> Result<SigningKey, String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let file = folder.join("key-ed25519");
    let fail = |e: std::io::Error| format!("local key at {}: {e}", file.display());
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(fail)?;
    if !file.exists() {
        let seed: [u8; 32] = random()?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
            .and_then(|mut f| f.write_all(&seed))
            .map_err(fail)?;
    }
    let bytes = std::fs::read(&file).map_err(fail)?;
    let seed: [u8; 32] = bytes
        .try_into()
        .map_err(|_| format!("invalid key at {}; move the file and run again", file.display()))?;
    Ok(SigningKey::from_bytes(&seed))
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Event {
    pub v: u8,
    pub seq: u64,
    pub time: u64,
    pub kind: String,
    pub tool: String,
    /// "allowed", "denied" or "recorded"
    pub decision: String,
    pub reason: String,
    /// "server" (observed) or "reader" (reported by the isolated process)
    pub origin: String,
    pub approver: String,
    pub proposal_id: String,
    pub doc: String,
    pub proposal: String,
    pub manifest: String,
    pub result: String,
    /// SHA-256 of the exact line written to entries.jsonl (it carries a nonce).
    #[serde(default)]
    pub entry: String,
    /// Produced by the demo button, not by a real attack.
    #[serde(default)]
    pub simulated: bool,
    pub previous: String,
}

#[derive(Serialize, Deserialize)]
struct Line {
    payload: String,
    sig: String,
}

pub struct Verified {
    pub events: Vec<Event>,
    pub hashes: Vec<String>,
}

pub fn verify(text: &str, key: &VerifyingKey) -> Result<Verified, String> {
    let mut v = Verified { events: Vec::new(), hashes: Vec::new() };
    let mut previous = "0".repeat(64);
    if !text.is_empty() && !text.ends_with('\n') {
        return Err("last line is incomplete".into());
    }
    for (i, l) in text.lines().enumerate() {
        let n = i + 1;
        let line: Line = serde_json::from_str(l).map_err(|_| format!("line {n}: invalid format"))?;
        let signed = [DOMAIN, line.payload.as_bytes()].concat();
        let sig = from_hex(&line.sig)
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or(format!("line {n}: unreadable signature"))?;
        key.verify(&signed, &sig)
            .map_err(|_| format!("line {n}: signature does not match"))?;
        let e: Event = serde_json::from_str(&line.payload).map_err(|_| format!("line {n}: invalid event"))?;
        if e.seq != n as u64 || e.previous != previous {
            return Err(format!("line {n}: broken chain"));
        }
        previous = sha(&signed);
        v.hashes.push(previous.clone());
        v.events.push(e);
    }
    Ok(v)
}

pub struct Log {
    pub file: PathBuf,
    key: SigningKey,
    pub public: VerifyingKey,
    /// Head known to this process: truncating the log while it runs is detected.
    total: u64,
    last: String,
    failed: bool,
}

impl Log {
    pub fn open(file: PathBuf, key: SigningKey) -> Result<Self, String> {
        let public = key.verifying_key();
        let mut log = Log { file, key, public, total: 0, last: "0".repeat(64), failed: false };
        match log.read() {
            Ok(v) => {
                log.total = v.events.len() as u64;
                log.last = v.hashes.last().cloned().unwrap_or(log.last);
            }
            Err(_) => log.failed = true,
        }
        Ok(log)
    }


    fn read(&self) -> Result<Verified, String> {
        match std::fs::read_to_string(&self.file) {
            Ok(t) => verify(&t, &self.public),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => verify("", &self.public),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Verifies the whole file and compares it with the known head.
    pub fn check(&self) -> Result<Verified, String> {
        let v = self.read()?;
        let last = v.hashes.last().cloned().unwrap_or("0".repeat(64));
        if self.failed || v.events.len() as u64 != self.total || last != self.last {
            return Err("the log was truncated or changed".into());
        }
        Ok(v)
    }

    /// Writes and syncs. If it cannot be proven, the caller must not act.
    pub fn record(&mut self, mut e: Event) -> Result<(), String> {
        self.check().map_err(|m| format!("invalid proof log ({m}); nothing will be done. Keep the .data folder as evidence; ./scripts/dev.sh --reset archives it and starts over"))?;
        e.v = 1;
        e.seq = self.total + 1;
        e.time = crate::gate::now();
        e.previous = self.last.clone();
        let payload = serde_json::to_string(&e).map_err(|x| x.to_string())?;
        let signed = [DOMAIN, payload.as_bytes()].concat();
        let sig = hex(&self.key.sign(&signed).to_bytes());
        let mut line = serde_json::to_string(&Line { payload, sig }).map_err(|x| x.to_string())?;
        line.push('\n');
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
            .and_then(|mut f| f.write_all(line.as_bytes()).and_then(|_| f.sync_data()));
        if let Err(x) = written {
            self.failed = true;
            return Err(format!("could not write the proof: {x}"));
        }
        self.total = e.seq;
        self.last = sha(&signed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (String, VerifyingKey) {
        let dir = std::env::temp_dir().join(format!("proof-{}", hex(&random::<8>().unwrap())));
        std::fs::create_dir_all(&dir).unwrap();
        let mut log = Log::open(dir.join("log.jsonl"), SigningKey::from_bytes(&[7; 32])).unwrap();
        for k in ["a", "b", "c"] {
            log.record(Event { kind: k.into(), ..Default::default() }).unwrap();
        }
        let r = (std::fs::read_to_string(&log.file).unwrap(), log.public);
        // Truncating the end while running is detected.
        let cut: String = r.0.lines().take(2).map(|l| format!("{l}\n")).collect();
        std::fs::write(&log.file, cut).unwrap();
        assert!(log.check().is_err());
        assert!(log.record(Event::default()).is_err());
        std::fs::remove_dir_all(dir).unwrap();
        r
    }

    #[test]
    fn reads_a_record_without_the_later_fields() {
        let old = r#"{"v":1,"seq":1,"time":0,"kind":"a","tool":"","decision":"","reason":"","origin":"","approver":"","proposal_id":"","doc":"","proposal":"","manifest":"","result":"","previous":""}"#;
        assert!(serde_json::from_str::<Event>(old).is_ok());
    }

    #[test]
    fn detects_edit_reorder_removal_and_swapped_key() {
        let (t, k) = sample();
        assert_eq!(verify(&t, &k).unwrap().events.len(), 3);
        let l: Vec<&str> = t.lines().collect();
        let join = |v: &[&str]| v.iter().map(|x| format!("{x}\n")).collect::<String>();
        assert!(verify(&t.replacen(r#"\"kind\":\"b\""#, r#"\"kind\":\"x\""#, 1), &k).is_err());
        assert!(verify(&join(&[l[0], l[2], l[1]]), &k).is_err());
        assert!(verify(&join(&[l[0], l[2]]), &k).is_err());
        let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
        assert!(verify(&t, &other).is_err());
    }
}
