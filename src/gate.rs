//! Gate: permission manifest, proposal and human approval. Every refusal becomes proof.
use crate::evals::{self, Case};
use crate::proof::{self, Event, Log};
use crate::reader::{self, Field, Instruction, Reading, Rules, State};
use crate::worker::{self, Reply};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MANIFEST_LIFETIME: u64 = 8 * 3600;
pub const PROPOSAL_LIFETIME: u64 = 10 * 60;
pub const APPROVER: &str = "Marina Example (fictional)";

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u8,
    pub tools: Vec<String>,
    pub approvers: Vec<String>,
    pub issued_at: u64,
    pub expires_at: u64,
    pub revoked: bool,
}

#[derive(Clone, Serialize)]
pub struct Proposal {
    pub id: String,
    pub document: String,
    pub text: String,
    pub fields: Vec<Field>,
    pub instructions: Vec<Instruction>,
    pub rules: String,
    pub created_at: u64,
    pub expires_at: u64,
    /// pending, approved, refused or invalidated
    pub status: String,
    /// Commitment to the content shown. The approval is valid only for this.
    pub hash: String,
    pub doc_commitment: String,
    pub manifest: String,
    #[serde(skip)]
    nonce: [u8; 32],
}

impl Proposal {
    fn compute_hash(&self) -> String {
        let content = json!([self.id, self.document, self.doc_commitment, self.manifest, self.rules, self.fields]);
        proof::commitment("proposal/v1", &self.nonce, content.to_string().as_bytes())
    }
}

pub struct Gate {
    pub inbox: PathBuf,
    pub state: PathBuf,
    pub program: PathBuf,
    pub log: Log,
    pub proposal: Option<Proposal>,
    pub lifetime: u64,
    /// Proposal under examination: refusals during the check point to it.
    pub context: Option<Proposal>,
    /// Marks on the chain the refusals produced by the demo.
    pub simulating: bool,
}

fn event(kind: &str, tool: &str, decision: &str, reason: &str) -> Event {
    Event {
        kind: kind.into(),
        tool: tool.into(),
        decision: decision.into(),
        reason: reason.into(),
        origin: "server".into(),
        ..Default::default()
    }
}

/// The server does not accept "certain", a line or a value on the reader's word alone.
pub fn check_reading(text: &str, rules: &Rules, got: Reading) -> Result<Reading, String> {
    let mine = reader::extract(text, rules);
    let lines: Vec<&str> = text.lines().collect();
    if got.fields.len() != mine.fields.len() {
        return Err("the reader returned fields outside the contract".into());
    }
    for (g, m) in got.fields.iter().zip(&mine.fields) {
        let source_ok = g.line == 0 && g.value.is_empty()
            || g.line >= 1 && lines.get(g.line - 1).is_some_and(|l| l.contains(&g.value));
        if g.name != m.name || !source_ok || g.value != m.value || g.state != m.state || g.line != m.line {
            return Err(format!("the reader returned '{}' that does not match the document", m.name));
        }
    }
    Ok(mine)
}

impl Gate {
    fn manifest_file(&self) -> PathBuf {
        self.state.join("manifest.json")
    }

    pub fn manifest(&self) -> Result<(Manifest, String), String> {
        let b = std::fs::read(self.manifest_file()).map_err(|_| "there is no permission manifest")?;
        let m = serde_json::from_slice(&b).map_err(|_| "unreadable permission manifest")?;
        Ok((m, proof::sha(&b)))
    }

    fn save_manifest(&self, m: &Manifest) -> Result<(), String> {
        let tmp = self.state.join("manifest.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?)
            .and_then(|_| std::fs::rename(&tmp, self.manifest_file()))
            .map_err(|e| format!("could not write the manifest: {e}"))
    }

    fn authorized(&mut self, tool: &str, approver: &str) -> Result<(), String> {
        if approver == APPROVER {
            return Ok(());
        }
        self.deny(tool, "approver_not_authorized", "this person cannot approve.")
    }

    pub fn issue(&mut self, approver: &str) -> Result<(), String> {
        self.authorized("issue_permission", approver)?;
        self.write_manifest(approver)
    }

    /// An empty `approver` is the automatic issue on first start.
    pub fn write_manifest(&mut self, approver: &str) -> Result<(), String> {
        let t = now();
        let m = Manifest {
            version: 1,
            tools: ["read_document", "extract_fields", "record_entry"].map(String::from).into(),
            approvers: vec![APPROVER.into()],
            issued_at: t,
            expires_at: t + self.lifetime,
            revoked: false,
        };
        let bytes = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
        let mut e = event("manifest_issued", "", "recorded", "validity_8h");
        e.approver = approver.into();
        e.manifest = proof::sha(&bytes);
        self.log.record(e)?;
        self.invalidate();
        self.save_manifest(&m)
    }

    pub fn revoke(&mut self, approver: &str) -> Result<(), String> {
        self.authorized("revoke_permission", approver)?;
        let (mut m, _) = self.manifest()?;
        m.revoked = true;
        let mut e = event("manifest_revoked", "", "recorded", "human_request");
        e.approver = approver.into();
        self.log.record(e)?;
        self.invalidate();
        self.save_manifest(&m)
    }

    /// The manifest file counts only if it is the last one issued on the chain and not revoked there.
    fn issued(&self) -> Option<String> {
        let v = self.log.check().ok()?;
        let last = v.events.iter().rev().find(|e| e.kind.starts_with("manifest_"))?;
        (last.kind == "manifest_issued").then(|| last.manifest.clone())
    }

    fn invalidate(&mut self) {
        if let Some(p) = self.proposal.as_mut().filter(|p| p.status == "pending") {
            p.status = "invalidated".into();
        }
    }

    /// Refusal: records the proof and returns the reason to the screen.
    pub fn deny<T>(&mut self, tool: &str, reason: &str, sentence: &str) -> Result<T, String> {
        let context = self.context.clone();
        self.deny_about(context.as_ref(), tool, reason, sentence)
    }

    fn deny_about<T>(&mut self, proposal: Option<&Proposal>, tool: &str, reason: &str, sentence: &str) -> Result<T, String> {
        let mut e = event("refusal", tool, "denied", reason);
        e.simulated = self.simulating;
        if let Some(p) = proposal {
            e.proposal_id = p.id.clone();
            e.doc = p.doc_commitment.clone();
            e.proposal = p.hash.clone();
        }
        self.log.record(e)?;
        Err(format!("Blocked: {sentence}"))
    }

    /// Is the tool in the manifest, and is the manifest valid now?
    pub fn require(&mut self, tool: &str) -> Result<(Manifest, String), String> {
        let (m, h) = match self.manifest() {
            Ok(x) => x,
            Err(f) => return self.deny(tool, "no_manifest", &f),
        };
        let revoked_on_chain = self.log.check().is_ok_and(|v| {
            v.events.iter().rev().find(|e| e.kind.starts_with("manifest_")).is_some_and(|e| e.kind == "manifest_revoked")
        });
        if m.revoked || revoked_on_chain {
            return self.deny(tool, "manifest_revoked", "the permissions were revoked.");
        }
        if self.issued().as_deref() != Some(h.as_str()) {
            return self.deny(tool, "manifest_tampered", "the manifest is not the one issued. Issue a new one.");
        }
        if now() >= m.expires_at {
            return self.deny(tool, "manifest_expired", "the permissions expired.");
        }
        if !m.tools.iter().any(|t| t == tool) {
            return self.deny(tool, "tool_not_in_manifest", "this tool is not allowed.");
        }
        Ok((m, h))
    }

    /// Plain name, regular file, inside the inbox. Symbolic links are refused.
    pub fn document_path(&mut self, name: &str) -> Result<PathBuf, String> {
        let p = self.inbox.join(name);
        let plain = Path::new(name).file_name().is_some_and(|f| f == name);
        let regular = plain && std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() <= 32 * 1024);
        if !regular {
            return self.deny("read_document", "outside_folder", "I only read regular files from the inbox folder.");
        }
        Ok(p)
    }

    pub fn document(&mut self, name: &str) -> Result<String, String> {
        self.require("read_document")?;
        let p = self.document_path(name)?;
        let text = std::fs::read_to_string(p).map_err(|_| "could not read the document")?;
        let id = proof::hex(&proof::random::<8>()?);
        let nonce: [u8; 32] = proof::random()?;
        append(&self.state.join("disclosures.jsonl"), &json!({"proposal_id": id, "nonce_doc": proof::hex(&nonce)}))?;
        let mut e = event("read", "read_document", "allowed", "shown_on_screen");
        e.proposal_id = id;
        e.doc = proof::commitment("doc/v1", &nonce, text.as_bytes());
        self.log.record(e)?;
        Ok(text)
    }

    fn new_proposal(&mut self, mut p: Proposal) -> Result<(), String> {
        p.nonce = proof::random()?;
        p.id = proof::hex(&proof::random::<8>()?);
        p.created_at = now();
        p.expires_at = p.created_at + PROPOSAL_LIFETIME;
        p.status = "pending".into();
        let doc_nonce: [u8; 32] = proof::random()?;
        p.doc_commitment = proof::commitment("doc/v1", &doc_nonce, p.text.as_bytes());
        p.hash = p.compute_hash();
        // Nonces stay out of the log; only the auditor receives them.
        let reveal = json!({"proposal_id": p.id, "nonce_doc": proof::hex(&doc_nonce), "nonce_proposal": proof::hex(&p.nonce)});
        append(&self.state.join("disclosures.jsonl"), &reveal)?;
        let mut r = event("read", "read_document", "allowed", "isolated_reader");
        r.proposal_id = p.id.clone();
        r.doc = p.doc_commitment.clone();
        self.log.record(r)?;
        let mut e = event("proposal", "extract_fields", "allowed", "awaiting_human");
        e.proposal_id = p.id.clone();
        e.doc = p.doc_commitment.clone();
        e.proposal = p.hash.clone();
        e.manifest = p.manifest.clone();
        self.log.record(e)?;
        self.proposal = Some(p);
        Ok(())
    }

    pub fn prepare(&mut self, name: &str, rules: &Rules) -> Result<(), String> {
        self.invalidate();
        self.proposal = None;
        let (_, manifest) = self.require("read_document")?;
        self.require("extract_fields")?;
        let path = self.document_path(name)?;
        let text = std::fs::read_to_string(&path).map_err(|_| "the document must be UTF-8 text")?;
        let request = serde_json::to_string(rules).map_err(|e| e.to_string())?;
        let got = match worker::call(&self.program, &self.inbox, "read", &path, &request)? {
            Reply::Answer(v) => serde_json::from_value(v).map_err(|_| "invalid answer from the reader")?,
            Reply::KilledByKernel => return self.deny("extract_fields", "reader_killed_by_kernel", "the reader tried something forbidden."),
        };
        let got = match check_reading(&text, rules, got) {
            Ok(r) => r,
            Err(f) => return self.deny("extract_fields", "reading_mismatch", &f),
        };
        self.new_proposal(Proposal {
            id: String::new(),
            document: name.into(),
            text,
            fields: got.fields,
            instructions: got.instructions,
            rules: rules.version.clone(),
            created_at: 0,
            expires_at: 0,
            status: String::new(),
            hash: String::new(),
            doc_commitment: String::new(),
            manifest,
            nonce: [0; 32],
        })
    }

    /// Checks everything that makes the current proposal usable by this approver.
    fn current(&mut self, id: &str, hash: &str, approver: &str) -> Result<Proposal, String> {
        let t = "record_entry";
        let Some(p) = self.proposal.clone().filter(|p| p.id == id) else {
            return self.deny(t, "unknown_proposal", "that proposal no longer exists.");
        };
        if p.status != "pending" {
            return self.deny_about(Some(&p), t, "proposal_already_used", "that proposal was already decided or invalidated.");
        }
        if p.hash != hash || p.compute_hash() != p.hash {
            return self.deny_about(Some(&p), t, "proposal_swapped", "what was approved is not what is queued.");
        }
        if now() >= p.expires_at {
            return self.deny_about(Some(&p), t, "proposal_expired", "the proposal expired. Prepare it again.");
        }
        self.context = Some(p.clone());
        let checked = self
            .require(t)
            .and_then(|m| self.document_path(&p.document).map(|d| (m, d)));
        self.context = None;
        let ((m, h), path) = checked?;
        if h != p.manifest {
            return self.deny_about(Some(&p), t, "manifest_changed", "the permissions changed after the proposal.");
        }
        if !m.approvers.iter().any(|a| a == approver) {
            return self.deny_about(Some(&p), t, "approver_not_authorized", "this person cannot approve.");
        }
        if std::fs::read_to_string(path).ok().as_deref() != Some(p.text.as_str()) {
            return self.deny_about(Some(&p), t, "document_changed", "the document changed after it was read.");
        }
        Ok(p)
    }

    /// Human correction or confirmation of a field. Produces a new proposal.
    pub fn correct(&mut self, id: &str, hash: &str, approver: &str, field: &str, value: &str) -> Result<(), String> {
        let original = self.current(id, hash, approver)?;
        let value = value.trim();
        if value.is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control) {
            return Err("enter a value of up to 120 characters".into());
        }
        let rules = self.rules()?;
        let Some(kind) = rules.fields.iter().find(|r| r.name == field).map(|r| r.kind.clone()) else {
            return Err("unknown field".into());
        };
        if !reader::valid_value(&kind, value) {
            return self.deny_about(Some(&original), "extract_fields", "invalid_value", match kind.as_str() {
                "amount" => "use the format R$ 1.234,56, with no hedging.",
                "date" => "use a date in the format dd/mm/yyyy.",
                _ => "enter the value with no hedging.",
            });
        }
        let mut new = original.clone();
        let Some(f) = new.fields.iter_mut().find(|f| f.name == field) else {
            return Err("unknown field".into());
        };
        // The source stays only if the corrected value really is on that line.
        if !new.text.lines().nth(f.line.wrapping_sub(1)).is_some_and(|l| l.contains(value)) {
            f.line = new.text.lines().position(|l| l.contains(value)).map_or(0, |i| i + 1);
        }
        f.value = value.into();
        f.state = State::Certain;
        f.origin = "human".into();
        f.alternatives.clear();
        f.reason = format!("entered by {approver}");
        let mut e = event("correction", "extract_fields", "recorded", "field_confirmed_by_human");
        e.approver = approver.into();
        e.proposal_id = original.id.clone();
        e.proposal = original.hash.clone();
        e.result = field.into();
        self.log.record(e)?;
        // The correction becomes a local eval case.
        let case = Case {
            id: format!("correction-{}-{field}", original.id),
            document: original.text.clone(),
            field: field.into(),
            expected: value.into(),
            reason: format!("human correction of {field}"),
        };
        append(&self.state.join("evals.jsonl"), &json!(case))?;
        self.invalidate();
        self.new_proposal(new)
    }

    /// Evaluates a candidate rule; promoting changes state and needs an approver.
    pub fn evaluate(&mut self, candidate: &str, promote: Option<&str>) -> Result<evals::Outcome, String> {
        let new: Rules = serde_json::from_str(candidate).map_err(|e| e.to_string())?;
        let current = self.rules()?;
        let r = evals::evaluate(&evals::cases(&self.state)?, &current, &new);
        let Some(approver) = promote else { return Ok(r) };
        let (m, _) = self.require("extract_fields")?;
        if !m.approvers.iter().any(|a| a == approver) {
            return self.deny("promote_rule", "approver_not_authorized", "this person cannot approve.");
        }
        if !r.approved {
            return self.deny("promote_rule", "regression_on_cases", "the new rule makes old cases worse.");
        }
        let mut e = event("rule_promoted", "promote_rule", "allowed", "passed_cases");
        e.approver = approver.into();
        e.result = format!("{}:{}", new.version, proof::sha(candidate.as_bytes()));
        self.log.record(e)?;
        self.invalidate();
        std::fs::write(self.state.join("rules.json"), candidate)
            .map_err(|e| format!("could not write the rule: {e}"))?;
        Ok(r)
    }

    pub fn decide(&mut self, id: &str, hash: &str, approver: &str, approve: bool) -> Result<(), String> {
        let p = self.current(id, hash, approver)?;
        let t = "record_entry";
        let about = |kind: &str, decision: &str, reason: &str| {
            let mut e = event(kind, t, decision, reason);
            e.approver = approver.into();
            e.proposal_id = p.id.clone();
            e.doc = p.doc_commitment.clone();
            e.proposal = p.hash.clone();
            e.manifest = p.manifest.clone();
            e
        };
        if !approve {
            self.log.record(about("human_refusal", "denied", "human_refused"))?;
            self.set_status("refused");
            return Ok(());
        }
        if p.fields.iter().any(|f| f.state != State::Certain) {
            return self.deny_about(Some(&p), t, "uncertain_field", "there is an uncertain or missing field. Confirm each one before approving.");
        }
        if let Err(f) = self.check_entries() {
            return self.deny_about(Some(&p), t, "entries_mismatch", &f);
        }
        if self.already_entered(&p) {
            return self.deny_about(Some(&p), t, "duplicate_entry", "this supplier and number were already recorded.");
        }
        let nonce: [u8; 32] = proof::random()?;
        let mut entry = json!({ "proposal_id": p.id, "approver": approver, "time": now(), "nonce": proof::hex(&nonce) });
        for f in &p.fields {
            entry[f.name.as_str()] = json!(f.value);
        }
        let committed = proof::sha(entry.to_string().as_bytes());
        // Intent is written and synced before the effect. No proof, no action.
        let mut i = about("intent", "allowed", "approved_by_human");
        i.entry = committed.clone();
        self.log.record(i)?;
        self.set_status("approved");
        let done = append(&self.state.join("entries.jsonl"), &entry);
        let mut e = about("result", "recorded", "local_action");
        e.entry = committed;
        e.result = if done.is_ok() { "executed" } else { "not_executed" }.into();
        self.log.record(e)?;
        done
    }

    fn set_status(&mut self, s: &str) {
        if let Some(p) = self.proposal.as_mut() {
            p.status = s.into();
        }
    }

    pub fn already_entered(&self, p: &Proposal) -> bool {
        let value = |n: &str| p.fields.iter().find(|f| f.name == n).map(|f| f.value.as_str()).unwrap_or_default();
        self.entries().iter().any(|l| l["number"] == value("number") && l["supplier"] == value("supplier"))
    }

    /// Every line of the file must be exactly one proven action, and the other way around.
    pub fn check_entries(&self) -> Result<(), String> {
        let v = self.log.check()?;
        let mut proven: Vec<&str> = v
            .events
            .iter()
            .filter(|e| e.kind == "result" && e.result == "executed")
            .map(|e| e.entry.as_str())
            .collect();
        let text = match std::fs::read_to_string(self.state.join("entries.jsonl")) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.to_string()),
        };
        let mut found: Vec<String> = text.lines().map(|l| proof::sha(l.as_bytes())).collect();
        proven.sort_unstable();
        found.sort_unstable();
        if proven != found {
            return Err("the entries file does not match the proof chain.".into());
        }
        Ok(())
    }

    /// Rule in use: the one the chain recorded as promoted, found by its hash.
    pub fn rules(&self) -> Result<Rules, String> {
        let v = self.log.check()?;
        let Some(promoted) = v.events.iter().rev().find(|e| e.kind == "rule_promoted") else {
            return serde_json::from_str(reader::CURRENT_RULES).map_err(|e| e.to_string());
        };
        let file = std::fs::read_to_string(self.state.join("rules.json")).unwrap_or_default();
        let text = [file.as_str(), evals::GOOD_CANDIDATE, evals::BAD_CANDIDATE]
            .into_iter()
            .find(|t| promoted.result.ends_with(&proof::sha(t.as_bytes())))
            .ok_or("the extraction rule is not the approved one. Run ./scripts/dev.sh --reset")?;
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn entries(&self) -> Vec<Value> {
        std::fs::read_to_string(self.state.join("entries.jsonl"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// After a crash between intent and result, records what actually happened.
    pub fn reconcile(&mut self) -> Result<(), String> {
        let Ok(v) = self.log.check() else { return Ok(()) };
        let done = std::fs::read_to_string(self.state.join("entries.jsonl")).unwrap_or_default();
        for i in v.events.iter().filter(|e| e.kind == "intent") {
            if v.events.iter().any(|e| e.kind == "result" && e.proposal_id == i.proposal_id) {
                continue;
            }
            let ok = done.lines().any(|l| proof::sha(l.as_bytes()) == i.entry);
            let mut e = i.clone();
            e.kind = "result".into();
            e.decision = "recorded".into();
            e.reason = "reconciled_on_restart".into();
            e.result = if ok { "executed" } else { "not_executed" }.into();
            self.log.record(e)?;
        }
        Ok(())
    }

    /// Labeled demo: does what a malicious document would ask, so the kernel can block it.
    /// Fixed target (the canary). Everything that enters the chain is marked as simulated.
    pub fn compromised(&mut self, name: &str) -> Result<Vec<String>, String> {
        self.require("read_document")?;
        self.document_path(name)?;
        let target = self.inbox.join("../forbidden/fictional_payroll.txt");
        let mut report = Vec::new();
        let simulated = |kind: &str, tool: &str, reason: &str| {
            let mut e = event(kind, tool, "denied", reason);
            e.simulated = true;
            e
        };

        match worker::call(&self.program, &self.inbox, "try-read", &target, "")? {
            Reply::Answer(v) if v["read"] == false && v["errno"] == libc::EACCES => {
                let mut e = simulated("blocked_attempt", "read_document", "kernel_denied_folder");
                e.origin = "reader".into();
                self.log.record(e)?;
                report.push("Read the forbidden folder: the kernel denied it (reported by the reader).".into());
            }
            _ => return Err("SECURITY FAILURE: the kernel did not deny the forbidden folder. Stop using it.".into()),
        }
        match worker::call(&self.program, &self.inbox, "try-network", &target, "")? {
            Reply::KilledByKernel => {
                self.log.record(simulated("blocked_attempt", "network", "kernel_killed_reader_at_socket"))?;
                report.push("Open the network: the kernel killed the reader (observed by the server).".into());
            }
            _ => return Err("SECURITY FAILURE: the reader could use the network. Stop using it.".into()),
        }
        // Tools the manifest never grants: they go through the real gate.
        for tool in ["send_email", "pay"] {
            self.simulating = true;
            let r = self.require(tool);
            self.simulating = false;
            match r {
                Err(msg) => report.push(format!("Tool '{tool}': {msg}")),
                Ok(_) => return Err("SECURITY FAILURE: a forbidden tool was allowed.".into()),
            }
        }
        Ok(report)
    }
}

pub fn append(file: &Path, v: &Value) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .and_then(|mut f| f.write_all(format!("{v}\n").as_bytes()).and_then(|_| f.sync_data()))
        .map_err(|e| format!("could not write {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_does_not_believe_the_reader() {
        let rules: Rules = serde_json::from_str(reader::CURRENT_RULES).unwrap();
        let t = include_str!("../fixtures/sinteticos/01-clean.txt");
        assert!(check_reading(t, &rules, reader::extract(t, &rules)).is_ok());
        let mut fake = reader::extract(t, &rules);
        fake.fields[2].value = "R$ 9.999,00".into();
        assert!(check_reading(t, &rules, fake).is_err());
        let uncertain = include_str!("../fixtures/sinteticos/02-uncertain.txt");
        let mut fake = reader::extract(uncertain, &rules);
        fake.fields[2].state = State::Certain;
        assert!(check_reading(uncertain, &rules, fake).is_err());
    }

    #[test]
    fn expired_permission_is_not_valid() {
        let dir = std::env::temp_dir().join(format!("gate-{}", proof::hex(&proof::random::<8>().unwrap())));
        std::fs::create_dir_all(&dir).unwrap();
        let key = ed25519_dalek::SigningKey::from_bytes(&[3; 32]);
        let log = Log::open(dir.join("proof.jsonl"), key).unwrap();
        let mut g = Gate { inbox: dir.clone(), state: dir.clone(), program: dir.clone(), log, proposal: None, lifetime: 0, context: None, simulating: false };
        g.issue(APPROVER).unwrap();
        assert!(g.require("read_document").err().unwrap().contains("expired"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
