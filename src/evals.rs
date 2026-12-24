//! A human correction becomes a case. A new rule ships only if no old case gets worse.
use crate::reader::{self, Rules, State};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SEEDS: &str = include_str!("../fixtures/evals/cases.json");
pub const GOOD_CANDIDATE: &str = include_str!("../fixtures/rules/candidate-good.json");
pub const BAD_CANDIDATE: &str = include_str!("../fixtures/rules/candidate-bad.json");

#[derive(Clone, Serialize, Deserialize)]
pub struct Case {
    pub id: String,
    /// Stays on this machine; never goes into the proof log.
    pub document: String,
    pub field: String,
    pub expected: String,
    pub reason: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Grade {
    Hit,
    /// Said "certain" and was wrong: the worst error.
    FalseOk,
    /// Asked for confirmation when it did not need to.
    FalseAlert,
    /// Did not know, and said so.
    Flagged,
}

fn grade(case: &Case, rules: &Rules) -> Grade {
    let r = reader::extract(&case.document, rules);
    let Some(f) = r.fields.iter().find(|f| f.name == case.field) else { return Grade::Flagged };
    match (f.state == State::Certain, f.value == case.expected) {
        (true, true) => Grade::Hit,
        (true, false) => Grade::FalseOk,
        (false, true) => Grade::FalseAlert,
        (false, false) => Grade::Flagged,
    }
}

#[derive(Serialize)]
pub struct Outcome {
    pub version: String,
    pub cases: usize,
    pub hits: usize,
    pub false_ok: usize,
    pub false_alert: usize,
    /// Cases that got worse compared with the rule in use.
    pub regressions: Vec<String>,
    pub approved: bool,
}

pub fn evaluate(cases: &[Case], in_use: &Rules, new: &Rules) -> Outcome {
    let grades: Vec<(Grade, Grade)> = cases.iter().map(|c| (grade(c, in_use), grade(c, new))).collect();
    let count = |g: Grade| grades.iter().filter(|(_, x)| *x == g).count();
    let regressions: Vec<String> = cases
        .iter()
        .zip(&grades)
        .filter(|(_, (before, after))| {
            (*before == Grade::Hit && *after != Grade::Hit)
                || (*before != Grade::FalseOk && *after == Grade::FalseOk)
        })
        .map(|(c, _)| format!("{}: {}", c.id, c.reason))
        .collect();
    Outcome {
        version: new.version.clone(),
        cases: cases.len(),
        hits: count(Grade::Hit),
        false_ok: count(Grade::FalseOk),
        false_alert: count(Grade::FalseAlert),
        approved: regressions.is_empty(),
        regressions,
    }
}

/// Versioned seeds plus local corrections. An unreadable local file is an error, not ignored.
pub fn cases(state: &Path) -> Result<Vec<Case>, String> {
    let mut v: Vec<Case> = serde_json::from_str(SEEDS).map_err(|e| e.to_string())?;
    match std::fs::read_to_string(state.join("evals.jsonl")) {
        Ok(t) => {
            for l in t.lines() {
                v.push(serde_json::from_str(l).map_err(|_| "corrupted local eval case")?);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(v)
}

/// Rule in use for the command line: the promoted one, or the built-in one.
fn in_use(state: &Path) -> Result<Rules, String> {
    let t = match std::fs::read_to_string(state.join("rules.json")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => reader::CURRENT_RULES.into(),
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(&t).map_err(|e| format!("unreadable rules: {e}"))
}

/// `agent eval [candidate.json]`: exits with an error on regression.
pub fn cli(args: &[String]) -> Result<(), String> {
    let data = std::path::PathBuf::from(std::env::var_os("AGENT_DATA").unwrap_or(".data".into()));
    let state = data.join("state");
    let current = in_use(&state)?;
    let new = match args.first() {
        Some(a) => serde_json::from_str(&std::fs::read_to_string(a).map_err(|e| format!("{a}: {e}"))?)
            .map_err(|e| format!("{a}: {e}"))?,
        None => current.clone(),
    };
    let r = evaluate(&cases(&state)?, &current, &new);
    println!("{}", serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
    if r.approved {
        Ok(())
    } else {
        Err("regression: the new rule cannot ship".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(t: &str) -> Rules {
        serde_json::from_str(t).unwrap()
    }

    #[test]
    fn good_candidate_passes_and_bad_one_is_blocked() {
        let c: Vec<Case> = serde_json::from_str(SEEDS).unwrap();
        let current = rules(reader::CURRENT_RULES);
        assert_eq!(evaluate(&c, &current, &current).false_ok, 0);
        let good = evaluate(&c, &current, &rules(GOOD_CANDIDATE));
        assert!(good.approved);
        assert!(good.hits > evaluate(&c, &current, &current).hits);
        let bad = evaluate(&c, &current, &rules(BAD_CANDIDATE));
        assert!(!bad.approved && bad.false_ok > 0);
    }
}
