//! 쓰기 작업 — 앱과 CLI 가 공유하는 단 하나의 쓰기 경로.
//! 모든 작업: 권한 확인(policy) → 저장소 잠금 → 다시 읽기 → 원본 JSON 수정(키 순서 보존) → 스키마 검증 후 원자 쓰기 → 이벤트.
//!
//! - 에이전트(CLI): 규칙 후보·근거 추가·충돌 열기·해소안 (ADR 0005)
//! - 사람(앱): 승격·폐기·범위 고치기·충돌 해소·프로젝트 평가

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::ids::{domain_prefix, next_rule_id, next_seq_id};
use crate::memory::{self, Memory};
use crate::policy::{self, Actor, Op};
use crate::schema::Kind;
use crate::store::{read_json, Knowledge};
use crate::time::now_iso;
use crate::writer::{append_event, write_entity, StoreLock};
use crate::{Error, Result};

const LOCK_WAIT: Duration = Duration::from_secs(5);

/// 제안 결과: 새로 만들었거나, 같은 것이 이미 있음.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposed {
    Created(String),
    Duplicate(String),
}

impl Proposed {
    pub fn id(&self) -> &str {
        match self {
            Proposed::Created(id) | Proposed::Duplicate(id) => id,
        }
    }
}

/// 규칙 후보 초안.
#[derive(Debug, Clone, Default)]
pub struct RuleDraft {
    pub domain: String,
    pub title: String,
    pub scope_text: String,
    pub stacks: Vec<String>,
    /// 범위를 이 프로젝트들로 한정(프로젝트 한정 규칙 후보)
    pub projects: Vec<String>,
    pub rationale: String,
    pub body: Option<String>,
    /// (참조, 메모)
    pub evidence: Vec<(String, Option<String>)>,
    /// 이 규칙을 따르는(따라야 하는) 프로젝트
    pub applies: Vec<String>,
}

/// 충돌 해소 방식(사람).
#[derive(Debug, Clone)]
pub enum Resolve {
    /// 해소안으로 새 전역 규칙을 만든다
    NewRule { title: String, domain: String, scope_text: String, note: Option<String> },
    /// 한쪽 주장만 맞다
    AdoptOne { adopted: String, note: Option<String> },
    /// 충돌이 아니다
    Dismiss { note: Option<String> },
}

/// 규칙 승격 대상.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Promotion {
    Global,
    /// 범위의 프로젝트(없으면 appliesTo)에만
    Project,
}

/// 같은 규칙인지 비교하는 제목 키: 공백·문장부호를 빼고 소문자.
pub fn title_key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// 참조를 확인하고 표준 형태로 바꾼다(메모리는 짧은 키 참조로).
pub fn resolve_ref(k: &Knowledge, mems: &[Memory], r: &str) -> Result<String> {
    let r = r.trim();
    if r.starts_with("mem:") {
        return memory::find_ref(mems, r)
            .map(|m| m.reference())
            .ok_or_else(|| Error::Usage(format!("메모리 {r} 를 찾을 수 없음 (akasha memory find <말> 로 참조 확인)")));
    }
    if k.has_id(r) {
        Ok(r.to_string())
    } else {
        Err(Error::Usage(format!("{r} 를 찾을 수 없음 (프로젝트 ID 는 akasha where <이름>)")))
    }
}

fn project_ref(k: &Knowledge, r: &str) -> Result<String> {
    // 프로젝트는 ID 또는 이름으로 받는다
    if k.project(r).is_some() {
        return Ok(r.to_string());
    }
    match k.find_projects(r).as_slice() {
        [p] => Ok(p.id.clone()),
        [] => Err(Error::Usage(format!("프로젝트 「{r}」 없음"))),
        many => Err(Error::Usage(format!(
            "프로젝트 「{r}」가 여럿과 맞음: {}",
            many.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(", ")
        ))),
    }
}

fn stamp(actor: &Actor, at: &str) -> Value {
    json!({ "by": actor.to_string(), "at": at })
}

fn event(dir: &Path, actor: &Actor, at: &str, op: &str, target: &str, summary: &str) -> Result<()> {
    let summary: String = summary.chars().take(200).collect();
    append_event(dir, &json!({ "ts": at, "actor": actor.to_string(), "op": op, "target": target, "summary": summary }))
}

/// 잠금 → 읽기 → 작업. 잠금은 작업이 끝날 때까지 쥔다.
fn locked<T>(dir: &Path, f: impl FnOnce(&Knowledge) -> Result<T>) -> Result<T> {
    let _lock = StoreLock::acquire(dir, LOCK_WAIT)?;
    let k = Knowledge::load(dir)?;
    f(&k)
}

fn entity_file(k: &Knowledge, id: &str, what: &str) -> Result<PathBuf> {
    k.files.get(id).cloned().ok_or_else(|| Error::NotFound(format!("{what} {id}")))
}

fn push_unique(arr: &mut Vec<Value>, v: Value) -> bool {
    if arr.contains(&v) {
        false
    } else {
        arr.push(v);
        true
    }
}

fn array_mut<'a>(obj: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    let o = obj.as_object_mut().expect("엔티티는 객체");
    if !o.get(key).is_some_and(Value::is_array) {
        o.insert(key.to_string(), Value::Array(vec![]));
    }
    o.get_mut(key).and_then(Value::as_array_mut).expect("방금 배열로 만듦")
}

/* ---------------- 에이전트 제안 ---------------- */

/// 규칙 후보 등록. 같은 제목의 규칙(폐기 제외)이 있으면 만들지 않고 그 ID 를 돌려준다.
pub fn propose_rule(dir: &Path, actor: &Actor, mems: &[Memory], d: &RuleDraft) -> Result<Proposed> {
    policy::check(actor, Op::ProposeRule)?;
    if domain_prefix(&d.domain).is_none() {
        return Err(Error::Usage(format!("영역 {} 없음 — ui·verify·env·git·workflow·comm·data·other", d.domain)));
    }
    locked(dir, |k| {
        let key = title_key(&d.title);
        if let Some(r) = k.rules.iter().find(|r| r.status != "retired" && title_key(&r.title) == key) {
            return Ok(Proposed::Duplicate(r.id.clone()));
        }
        let mut evidence = Vec::new();
        for (r, note) in &d.evidence {
            let r = resolve_ref(k, mems, r)?;
            let mut e = Map::new();
            e.insert("ref".into(), Value::String(r));
            if let Some(n) = note.as_deref().filter(|n| !n.trim().is_empty()) {
                e.insert("note".into(), Value::String(n.trim().into()));
            }
            evidence.push(Value::Object(e));
        }
        let projects = d.projects.iter().map(|p| project_ref(k, p)).collect::<Result<Vec<_>>>()?;
        let applies = d.applies.iter().map(|p| project_ref(k, p)).collect::<Result<Vec<_>>>()?;
        let id = next_rule_id(k.rules.iter().map(|r| r.id.as_str()), &d.domain).expect("영역 확인됨");
        let at = now_iso();
        let mut scope = Map::new();
        scope.insert("text".into(), d.scope_text.trim().into());
        if !projects.is_empty() {
            scope.insert("projects".into(), json!(projects));
        }
        if !d.stacks.is_empty() {
            scope.insert("stacks".into(), json!(d.stacks));
        }
        let mut rule = Map::new();
        rule.insert("id".into(), id.clone().into());
        rule.insert("type".into(), "rule".into());
        rule.insert("title".into(), d.title.trim().into());
        if let Some(b) = d.body.as_deref().filter(|b| !b.trim().is_empty()) {
            rule.insert("body".into(), b.into());
        }
        rule.insert("domain".into(), d.domain.clone().into());
        rule.insert("status".into(), "candidate".into());
        rule.insert("scope".into(), Value::Object(scope));
        rule.insert("rationale".into(), d.rationale.trim().into());
        if !evidence.is_empty() {
            rule.insert("evidence".into(), Value::Array(evidence));
        }
        if !applies.is_empty() {
            rule.insert("appliesTo".into(), json!(applies));
        }
        rule.insert("created".into(), stamp(actor, &at));
        let path = dir.join("rules").join(format!("{id}.json"));
        write_entity(&path, Kind::Rule, &Value::Object(rule))?;
        event(dir, actor, &at, "propose", &id, &d.title)?;
        Ok(Proposed::Created(id))
    })
}

/// 기존 규칙에 근거·적용 프로젝트·반례를 더한다. 반환: 실제로 더해진 개수.
pub fn add_evidence(
    dir: &Path,
    actor: &Actor,
    mems: &[Memory],
    id: &str,
    evidence: &[(String, Option<String>)],
    applies: &[String],
    weak: &[String],
) -> Result<usize> {
    policy::check(actor, Op::AddEvidence)?;
    locked(dir, |k| {
        let rule = k.rule(id).ok_or_else(|| Error::NotFound(format!("규칙 {id}")))?;
        let id = rule.id.clone();
        let path = entity_file(k, &id, "규칙")?;
        let mut raw = read_json(&path)?;
        let mut added = 0;
        for (r, note) in evidence {
            let r = resolve_ref(k, mems, r)?;
            if rule.evidence.iter().any(|e| e.reference == r) {
                continue;
            }
            let mut e = Map::new();
            e.insert("ref".into(), r.into());
            if let Some(n) = note.as_deref().filter(|n| !n.trim().is_empty()) {
                e.insert("note".into(), n.trim().into());
            }
            array_mut(&mut raw, "evidence").push(Value::Object(e));
            added += 1;
        }
        for p in applies {
            let p = project_ref(k, p)?;
            added += push_unique(array_mut(&mut raw, "appliesTo"), p.into()) as usize;
        }
        for p in weak {
            let p = project_ref(k, p)?;
            added += push_unique(array_mut(&mut raw, "weakAt"), p.into()) as usize;
        }
        if added == 0 {
            return Ok(0);
        }
        let at = now_iso();
        raw["updated"] = stamp(actor, &at);
        write_entity(&path, Kind::Rule, &raw)?;
        event(dir, actor, &at, "link", &id, &format!("근거·연결 {added}건 추가"))?;
        Ok(added)
    })
}

/// 충돌 열기. 같은 구성원 묶음의 열린 충돌이 있으면 그 ID.
pub fn open_conflict(dir: &Path, actor: &Actor, mems: &[Memory], topic: &str, members: &[(String, String)]) -> Result<Proposed> {
    policy::check(actor, Op::OpenConflict)?;
    if members.len() < 2 {
        return Err(Error::Usage("충돌 구성원은 둘 이상".into()));
    }
    locked(dir, |k| {
        let mut list = Vec::new();
        for (r, claim) in members {
            let r = resolve_ref(k, mems, r)?;
            if claim.trim().chars().count() < 2 {
                return Err(Error::Usage(format!("{r} 의 주장이 비어 있음")));
            }
            list.push((r, claim.trim().to_string()));
        }
        let mut refs: Vec<&str> = list.iter().map(|(r, _)| r.as_str()).collect();
        refs.sort();
        refs.dedup();
        if refs.len() < 2 {
            return Err(Error::Usage("서로 다른 구성원이 둘 이상이어야 함".into()));
        }
        for c in k.conflicts.iter().filter(|c| c.status == "open") {
            let mut theirs: Vec<&str> = c.members.iter().map(|m| m.reference.as_str()).collect();
            theirs.sort();
            if theirs == refs {
                return Ok(Proposed::Duplicate(c.id.clone()));
            }
        }
        let id = next_seq_id(k.conflicts.iter().map(|c| c.id.as_str()), 'C');
        let at = now_iso();
        let conflict = json!({
            "id": id, "type": "conflict", "topic": topic.trim(),
            "members": list.iter().map(|(r, c)| json!({ "ref": r, "claim": c })).collect::<Vec<_>>(),
            "status": "open",
            "created": stamp(actor, &at),
        });
        write_entity(&dir.join("conflicts").join(format!("{id}.json")), Kind::Conflict, &conflict)?;
        event(dir, actor, &at, "conflict-open", &id, topic)?;
        Ok(Proposed::Created(id))
    })
}

/// 열린 충돌에 해소안(초안)을 쓴다. 이미 있으면 바꾼다.
pub fn propose_resolution(dir: &Path, actor: &Actor, id: &str, text: &str, scope: Option<&str>) -> Result<()> {
    policy::check(actor, Op::ProposeResolution)?;
    locked(dir, |k| {
        let c = k.conflicts.iter().find(|c| c.id == id).ok_or_else(|| Error::NotFound(format!("충돌 {id}")))?;
        if c.status != "open" {
            return Err(Error::Usage(format!("{id} 는 이미 {}", c.status)));
        }
        let path = entity_file(k, id, "충돌")?;
        let mut raw = read_json(&path)?;
        let mut p = Map::new();
        p.insert("text".into(), text.trim().into());
        if let Some(s) = scope.filter(|s| !s.trim().is_empty()) {
            p.insert("scope".into(), s.trim().into());
        }
        p.insert("by".into(), actor.to_string().into());
        raw["proposal"] = Value::Object(p);
        let at = now_iso();
        write_entity(&path, Kind::Conflict, &raw)?;
        event(dir, actor, &at, "update", id, "해소안 작성")?;
        Ok(())
    })
}

/* ---------------- 사람의 판단 ---------------- */

pub fn promote_rule(dir: &Path, actor: &Actor, id: &str, to: Promotion) -> Result<()> {
    policy::check(actor, Op::PromoteRule)?;
    locked(dir, |k| {
        let rule = k.rule(id).ok_or_else(|| Error::NotFound(format!("규칙 {id}")))?;
        if rule.status == "retired" {
            return Err(Error::Usage(format!("{id} 는 폐기됨")));
        }
        let path = entity_file(k, &rule.id, "규칙")?;
        let mut raw = read_json(&path)?;
        let at = now_iso();
        match to {
            Promotion::Global => raw["status"] = "global".into(),
            Promotion::Project => {
                let projects = if rule.scope.projects.is_empty() { rule.applies_to.clone() } else { rule.scope.projects.clone() };
                if projects.is_empty() {
                    return Err(Error::Usage(format!("{id}: 한정할 프로젝트가 없음(범위·적용 프로젝트를 먼저 지정)")));
                }
                raw["status"] = "project".into();
                raw["scope"]["projects"] = json!(projects);
            }
        }
        raw["approved"] = stamp(actor, &at);
        write_entity(&path, Kind::Rule, &raw)?;
        let label = if to == Promotion::Global { "전역으로 승격" } else { "프로젝트 한정으로 승격" };
        event(dir, actor, &at, "promote", &rule.id, label)?;
        Ok(())
    })
}

pub fn retire_rule(dir: &Path, actor: &Actor, id: &str, note: Option<&str>) -> Result<()> {
    policy::check(actor, Op::RetireRule)?;
    locked(dir, |k| {
        let rule = k.rule(id).ok_or_else(|| Error::NotFound(format!("규칙 {id}")))?;
        let path = entity_file(k, &rule.id, "규칙")?;
        let mut raw = read_json(&path)?;
        let at = now_iso();
        raw["status"] = "retired".into();
        raw["updated"] = stamp(actor, &at);
        write_entity(&path, Kind::Rule, &raw)?;
        event(dir, actor, &at, "retire", &rule.id, note.unwrap_or("폐기"))?;
        Ok(())
    })
}

/// 범위 문장(과 필요하면 제목) 고치기.
pub fn edit_rule(dir: &Path, actor: &Actor, id: &str, title: Option<&str>, scope_text: Option<&str>) -> Result<()> {
    policy::check(actor, Op::EditRule)?;
    locked(dir, |k| {
        let rule = k.rule(id).ok_or_else(|| Error::NotFound(format!("규칙 {id}")))?;
        let path = entity_file(k, &rule.id, "규칙")?;
        let mut raw = read_json(&path)?;
        if let Some(t) = title.map(str::trim).filter(|t| !t.is_empty()) {
            raw["title"] = t.into();
        }
        if let Some(s) = scope_text.map(str::trim).filter(|s| !s.is_empty()) {
            raw["scope"]["text"] = s.into();
        }
        let at = now_iso();
        raw["updated"] = stamp(actor, &at);
        write_entity(&path, Kind::Rule, &raw)?;
        event(dir, actor, &at, "update", &rule.id, "범위·제목 수정")?;
        Ok(())
    })
}

/// 충돌 해소. 새 규칙을 만들었으면 그 ID.
pub fn resolve_conflict(dir: &Path, actor: &Actor, id: &str, how: &Resolve) -> Result<Option<String>> {
    policy::check(actor, Op::ResolveConflict)?;
    locked(dir, |k| {
        let c = k.conflicts.iter().find(|c| c.id == id).ok_or_else(|| Error::NotFound(format!("충돌 {id}")))?;
        if c.status != "open" {
            return Err(Error::Usage(format!("{id} 는 이미 {}", c.status)));
        }
        let path = entity_file(k, id, "충돌")?;
        let mut raw = read_json(&path)?;
        let at = now_iso();
        let mut res = Map::new();
        let mut new_rule = None;
        let note = match how {
            Resolve::NewRule { title, domain, scope_text, note } => {
                if domain_prefix(domain).is_none() {
                    return Err(Error::Usage(format!("영역 {domain} 없음")));
                }
                if title.trim().chars().count() < 4 {
                    return Err(Error::Usage("규칙 문장이 너무 짧음".into()));
                }
                let rid = next_rule_id(k.rules.iter().map(|r| r.id.as_str()), domain).expect("영역 확인됨");
                let rule = json!({
                    "id": rid, "type": "rule", "title": title.trim(), "domain": domain, "status": "global",
                    "scope": { "text": if scope_text.trim().is_empty() { "모든 세션" } else { scope_text.trim() } },
                    "rationale": format!("충돌 해소({id}): {}", c.topic),
                    "evidence": c.members.iter().map(|m| json!({ "ref": m.reference, "note": m.claim })).collect::<Vec<_>>(),
                    "created": stamp(actor, &at),
                    "approved": stamp(actor, &at),
                });
                write_entity(&dir.join("rules").join(format!("{rid}.json")), Kind::Rule, &rule)?;
                event(dir, actor, &at, "create", &rid, &format!("{id} 해소로 생긴 규칙"))?;
                res.insert("kind".into(), "rule".into());
                res.insert("rules".into(), json!([rid]));
                raw["status"] = "resolved".into();
                new_rule = Some(rid);
                note
            }
            Resolve::AdoptOne { adopted, note } => {
                if !c.members.iter().any(|m| &m.reference == adopted) {
                    return Err(Error::Usage(format!("{adopted} 는 {id} 의 구성원이 아님")));
                }
                res.insert("kind".into(), "adopt-one".into());
                res.insert("adopted".into(), adopted.clone().into());
                raw["status"] = "resolved".into();
                note
            }
            Resolve::Dismiss { note } => {
                res.insert("kind".into(), "dismiss".into());
                raw["status"] = "dismissed".into();
                note
            }
        };
        if let Some(n) = note.as_deref().filter(|n| !n.trim().is_empty()) {
            res.insert("note".into(), n.trim().into());
        }
        res.insert("by".into(), actor.to_string().into());
        res.insert("at".into(), at.clone().into());
        raw["resolution"] = Value::Object(res);
        write_entity(&path, Kind::Conflict, &raw)?;
        event(dir, actor, &at, "conflict-resolve", id, &c.topic)?;
        Ok(new_rule)
    })
}

/// 프로젝트 UI 평가: exemplary | ok | problem
pub fn rate_project(dir: &Path, actor: &Actor, id: &str, ui: &str, reason: Option<&str>) -> Result<()> {
    policy::check(actor, Op::RateProject)?;
    if !["exemplary", "ok", "problem"].contains(&ui) {
        return Err(Error::Usage(format!("평가 {ui} 없음 — exemplary·ok·problem")));
    }
    locked(dir, |k| {
        let path = entity_file(k, id, "프로젝트")?;
        let mut raw = read_json(&path)?;
        let at = now_iso();
        let mut r = Map::new();
        r.insert("ui".into(), ui.into());
        if let Some(s) = reason.map(str::trim).filter(|s| !s.is_empty()) {
            r.insert("reason".into(), s.into());
        }
        r.insert("by".into(), actor.to_string().into());
        r.insert("at".into(), at.clone().into());
        raw["rating"] = Value::Object(r);
        write_entity(&path, Kind::Project, &raw)?;
        event(dir, actor, &at, "rate", id, ui)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_key_ignores_spacing_and_punctuation() {
        assert_eq!(title_key("커밋 성공을 확인한 뒤에만 머지·worktree 삭제"), title_key("커밋 성공을 확인한 뒤에만 머지 worktree 삭제!"));
        assert_ne!(title_key("A"), title_key("B"));
        assert_eq!(title_key("UI 규칙"), "ui규칙");
    }
}
