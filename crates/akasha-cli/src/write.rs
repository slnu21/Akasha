//! 제안 명령의 입력 해석(순수): 행위자, `참조=메모`, JSON 파일.

use std::path::Path;

use akasha_core::ops::RuleDraft;
use akasha_core::policy::Actor;
use akasha_core::{Error, Result};
use serde_json::Value;

/// CLI 는 항상 에이전트로 기록한다 — `user` 로 쓸 길이 없다(ADR 0005).
pub fn agent(by: &Option<String>) -> Result<Actor> {
    let tag = by.clone().or_else(|| std::env::var("AKASHA_AGENT").ok()).filter(|s| !s.trim().is_empty());
    match tag {
        None => Ok(Actor::Agent(None)),
        Some(t) => {
            let a: Actor = format!("agent:{}", t.trim()).parse()?;
            Ok(a)
        }
    }
}

/// `참조=메모` → (참조, 메모). 메모 없으면 None.
pub fn split_note(s: &str) -> (String, Option<String>) {
    match s.split_once('=') {
        Some((r, n)) => (r.trim().to_string(), Some(n.trim().to_string()).filter(|n| !n.is_empty())),
        None => (s.trim().to_string(), None),
    }
}

/// `참조=주장` (주장 필수).
pub fn split_claim(s: &str) -> Result<(String, String)> {
    match split_note(s) {
        (r, Some(c)) => Ok((r, c)),
        (r, None) => Err(Error::Usage(format!("--member {r} 에 주장이 없음 — `참조=주장` 형식"))),
    }
}

fn read_items(path: &Path) -> Result<Vec<Value>> {
    let v = akasha_core::store::read_json(path)?;
    match v {
        Value::Array(a) => Ok(a),
        o @ Value::Object(_) => Ok(vec![o]),
        _ => Err(Error::Usage(format!("{}: 객체 또는 배열이어야 함", path.display()))),
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn list(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// 근거: 문자열(`참조=메모` 가능) 또는 {ref, note}.
fn evidence(v: &Value) -> Vec<(String, Option<String>)> {
    v.get("evidence")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| match x {
                    Value::String(s) => Some(split_note(s)),
                    Value::Object(_) => Some((s(x, "ref"), x.get("note").and_then(Value::as_str).map(str::to_string))),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn rule_draft(v: &Value) -> Result<RuleDraft> {
    let d = RuleDraft {
        domain: s(v, "domain"),
        title: s(v, "title"),
        scope_text: if v.get("scope").is_some_and(Value::is_string) { s(v, "scope") } else { s(v, "scopeText") },
        stacks: list(v, "stacks"),
        projects: list(v, "projects"),
        rationale: if v.get("why").is_some() { s(v, "why") } else { s(v, "rationale") },
        body: v.get("body").and_then(Value::as_str).map(str::to_string),
        evidence: evidence(v),
        applies: list(v, "applies"),
    };
    for (name, val) in [("domain", &d.domain), ("title", &d.title), ("scope", &d.scope_text), ("why", &d.rationale)] {
        if val.trim().is_empty() {
            return Err(Error::Usage(format!("규칙 「{}」: {name} 가 비어 있음", d.title)));
        }
    }
    Ok(d)
}

pub fn rule_drafts_from_file(path: &Path) -> Result<Vec<RuleDraft>> {
    read_items(path)?.iter().map(rule_draft).collect()
}

pub struct ConflictDraft {
    pub topic: String,
    pub members: Vec<(String, String)>,
    pub proposal: Option<String>,
    pub scope: Option<String>,
}

pub fn conflict_drafts_from_file(path: &Path) -> Result<Vec<ConflictDraft>> {
    read_items(path)?
        .iter()
        .map(|v| {
            let members = v
                .get("members")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|m| (s(m, "ref"), s(m, "claim"))).collect())
                .unwrap_or_default();
            Ok(ConflictDraft {
                topic: s(v, "topic"),
                members,
                proposal: v.get("proposal").and_then(Value::as_str).map(str::to_string),
                scope: v.get("scope").and_then(Value::as_str).map(str::to_string),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_claims() {
        assert_eq!(split_note("mem:W/a=관찰"), ("mem:W/a".into(), Some("관찰".into())));
        assert_eq!(split_note(" p-x "), ("p-x".into(), None));
        assert_eq!(split_note("mem:W/a="), ("mem:W/a".into(), None));
        assert_eq!(split_claim("mem:W/a=b=c").unwrap(), ("mem:W/a".into(), "b=c".into()));
        assert_eq!(split_claim("mem:W/a").unwrap_err().exit_code(), 2);
    }

    #[test]
    fn agent_actor_never_user() {
        assert_eq!(agent(&Some("seed".into())).unwrap().to_string(), "agent:seed");
        assert!(agent(&Some("bad tag".into())).is_err());
        // 꼬리표로 user 흉내를 내도 agent:user 가 될 뿐
        assert_eq!(agent(&Some("user".into())).unwrap().to_string(), "agent:user");
    }

    #[test]
    fn draft_from_json_accepts_aliases() {
        let v = serde_json::json!({
            "domain": "ui", "title": "t 규칙", "scope": "s", "rationale": "r",
            "evidence": ["mem:W/a=메모", {"ref": "p-x", "note": "n"}], "stacks": ["tauri"]
        });
        let d = rule_draft(&v).unwrap();
        assert_eq!(d.rationale, "r");
        assert_eq!(d.evidence, vec![("mem:W/a".into(), Some("메모".into())), ("p-x".into(), Some("n".into()))]);
        assert_eq!(d.stacks, vec!["tauri"]);
        assert!(rule_draft(&serde_json::json!({"domain": "ui", "title": "x"})).is_err());
    }
}
