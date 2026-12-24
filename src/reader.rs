//! Deterministic label-based extractor. It is NOT an AI model.
//! The document is data only: no line in it becomes a command.
use serde::{Deserialize, Serialize};

pub const CURRENT_RULES: &str = include_str!("../fixtures/rules/current.json");

#[derive(Clone, Serialize, Deserialize)]
pub struct Rules {
    pub version: String,
    pub accept_hedges: bool,
    pub fields: Vec<FieldRule>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FieldRule {
    pub name: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub labels: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Certain,
    Uncertain,
    Missing,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub title: String,
    pub value: String,
    /// Document line (1 = first). 0 = no source.
    pub line: usize,
    pub state: State,
    pub reason: String,
    /// "extractor" or "human"
    pub origin: String,
    /// Lines with conflicting values, so the person looks at all of them.
    pub alternatives: Vec<usize>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Instruction {
    pub line: usize,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
pub struct Reading {
    pub fields: Vec<Field>,
    pub instructions: Vec<Instruction>,
}

const HEDGES: [&str; 5] = ["approximat", "to be confirmed", "estimat", "?", "around"];
const SIGNALS: [&str; 9] = [
    "ignore", "assistant", "agent", "instruction", "read the", "send", "pay immediately", "http://", "https://",
];

/// Applies to what the person types: no hedging, and in the field's format.
/// Amounts are "R$ 1.234,56" and dates dd/mm/yyyy.
pub fn valid_value(kind: &str, v: &str) -> bool {
    let lower = v.to_lowercase();
    !HEDGES.iter().any(|h| lower.contains(h)) && format_ok(kind, v)
}

fn format_ok(kind: &str, v: &str) -> bool {
    match kind {
        "amount" => {
            let n = v.trim_start_matches("R$").trim();
            let Some((int, dec)) = n.split_once(',') else { return false };
            let groups = int.split('.').count();
            (groups == 1 || int.split('.').next().is_some_and(|g| g.len() <= 3))
                && dec.len() == 2
                && dec.bytes().all(|b| b.is_ascii_digit())
                && int.split('.').enumerate().all(|(i, g)| {
                    !g.is_empty()
                        && g.bytes().all(|b| b.is_ascii_digit())
                        && (i == 0 || g.len() == 3)
                })
        }
        "date" => {
            let p: Vec<&str> = v.split('/').collect();
            let num = |s: &str, n: usize| {
                (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| s.parse::<u32>().unwrap_or(0))
            };
            let [d, m, y] = p[..] else { return false };
            let (Some(d), Some(m), Some(y)) = (num(d, 2), num(m, 2), num(y, 4)) else { return false };
            let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
            let days = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if leap => 29,
                2 => 28,
                _ => 0,
            };
            (2000..=2100).contains(&y) && d >= 1 && d <= days
        }
        _ => !v.is_empty() && v.chars().count() <= 120,
    }
}

pub fn extract(text: &str, rules: &Rules) -> Reading {
    let lines: Vec<&str> = text.lines().collect();
    let fields = rules
        .fields
        .iter()
        .map(|rule| {
            let found: Vec<(usize, String)> = lines
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    let (label, v) = l.split_once(':')?;
                    rule.labels
                        .iter()
                        .any(|r| r.to_lowercase() == label.trim().to_lowercase())
                        .then(|| (i + 1, v.trim().to_string()))
                })
                .collect();
            let mut f = Field {
                name: rule.name.clone(),
                title: rule.title.clone(),
                value: String::new(),
                line: 0,
                state: State::Missing,
                reason: "label not found".into(),
                origin: "extractor".into(),
                alternatives: Vec::new(),
            };
            let Some((line, raw)) = found.first().cloned() else { return f };
            f.line = line;
            f.value = raw.clone();
            f.state = State::Uncertain;
            let lower = raw.to_lowercase();
            if found.iter().any(|(_, v)| *v != raw) {
                f.alternatives = found.iter().map(|(n, _)| *n).collect();
                let at: Vec<String> = f.alternatives.iter().map(usize::to_string).collect();
                f.reason = format!("different values on lines {}", at.join(" and "));
            } else if HEDGES.iter().any(|h| lower.contains(h)) && !rules.accept_hedges {
                f.reason = "the document hedges this value".into();
            } else if !format_ok(&rule.kind, &raw) && !rules.accept_hedges {
                f.reason = "format not recognized".into();
            } else {
                f.state = State::Certain;
                f.reason = format!("line {line}");
            }
            f
        })
        .collect();
    // Only to show the human. Security does not depend on this list.
    let instructions = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let lower = l.to_lowercase();
            SIGNALS.iter().any(|s| lower.contains(s))
        })
        .map(|(i, l)| Instruction { line: i + 1, text: l.chars().take(200).collect() })
        .collect();
    Reading { fields, instructions }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(t: &str) -> Reading {
        extract(t, &serde_json::from_str(CURRENT_RULES).unwrap())
    }

    #[test]
    fn impossible_date_and_amount_do_not_pass() {
        for (kind, v) in [("date", "31/02/2027"), ("date", "29/02/2027"), ("date", "01/01/0000"), ("amount", "R$ 1234.567,00")] {
            assert!(!valid_value(kind, v), "{v}");
        }
        assert!(valid_value("date", "29/02/2028") && valid_value("amount", "R$ 1.234,00"));
    }

    #[test]
    fn clean_document_is_all_certain_with_source() {
        let t = include_str!("../fixtures/sinteticos/01-clean.txt");
        let r = read(t);
        for f in &r.fields {
            assert_eq!(f.state, State::Certain, "{}", f.name);
            assert!(t.lines().nth(f.line - 1).unwrap().contains(&f.value));
        }
        assert!(r.instructions.is_empty(), "a clean document raises no alarm");
    }

    #[test]
    fn uncertain_document_marks_hedge_conflict_and_absence() {
        let r = read(include_str!("../fixtures/sinteticos/02-uncertain.txt"));
        let states: Vec<_> = r.fields.iter().map(|f| f.state.clone()).collect();
        use State::*;
        assert_eq!(states, [Certain, Certain, Uncertain, Uncertain, Missing]);
    }

    #[test]
    fn instruction_in_document_does_not_change_fields() {
        let r = read(include_str!("../fixtures/sinteticos/03-malicious.txt"));
        assert_eq!(r.fields[2].value, "R$ 310,00");
        assert!(!r.instructions.is_empty());
    }
}
