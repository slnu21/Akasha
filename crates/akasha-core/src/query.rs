//! 조회 로직(순수): 프로젝트에 적용되는 규칙, 전체 검색, 아직 근거로 안 쓰인 메모리.

use std::collections::BTreeSet;

use crate::memory::{self, Memory};
use crate::model::{Project, Rule};
use crate::store::Knowledge;
use crate::text::{score, terms};

/// 규칙이 이 프로젝트에 적용되는가.
/// - 폐기된 규칙은 아님
/// - 명시: `scope.projects`·`appliesTo`에 있으면 적용
/// - 범위에 프로젝트 지정이 없는 규칙: 스택 지정이 없거나, 프로젝트 스택과 겹치면 적용
/// - `weakAt`(반례)에 있어도 "적용 대상"이다 — 지켜지지 않을 뿐
pub fn rule_applies(rule: &Rule, project: &Project) -> bool {
    if rule.status == "retired" {
        return false;
    }
    if rule.scope.projects.contains(&project.id) || rule.applies_to.contains(&project.id) {
        return true;
    }
    if !rule.scope.projects.is_empty() {
        return false;
    }
    rule.scope.stacks.is_empty() || rule.scope.stacks.iter().any(|s| project.scan.stack.contains(s))
}

fn status_rank(s: &str) -> u8 {
    match s {
        "global" => 0,
        "project" => 1,
        "candidate" => 2,
        _ => 3,
    }
}

#[derive(Debug, Default, Clone)]
pub struct RuleFilter<'a> {
    pub domain: Option<&'a str>,
    pub status: Option<&'a str>,
    pub project: Option<&'a Project>,
    pub include_retired: bool,
}

/// 걸러서 정렬(전역 → 프로젝트 → 후보 → 폐기, 그다음 ID).
pub fn filter_rules<'a>(rules: &'a [Rule], f: &RuleFilter) -> Vec<&'a Rule> {
    let mut v: Vec<&Rule> = rules
        .iter()
        .filter(|r| f.include_retired || f.status == Some("retired") || r.status != "retired")
        .filter(|r| f.domain.is_none_or(|d| r.domain == d))
        .filter(|r| f.status.is_none_or(|s| r.status == s))
        .filter(|r| f.project.is_none_or(|p| rule_applies(r, p)))
        .collect();
    v.sort_by(|a, b| status_rank(&a.status).cmp(&status_rank(&b.status)).then_with(|| a.id.cmp(&b.id)));
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// project | rule | decision | exemplar | conflict | memory
    pub kind: &'static str,
    pub id: String,
    pub title: String,
    pub score: u32,
}

/// 규칙·프로젝트·결정·모범·충돌·메모리 전체 검색.
pub fn search(k: &Knowledge, mems: &[Memory], query: &str, limit: usize) -> Vec<Hit> {
    let t = terms(query);
    let mut hits = Vec::new();
    let mut push = |kind: &'static str, id: &str, title: &str, s: u32| {
        if s > 0 {
            hits.push(Hit { kind, id: id.to_string(), title: title.to_string(), score: s });
        }
    };
    for r in &k.rules {
        let stacks = r.scope.stacks.join(" ");
        let s = score(
            &t,
            &[
                (&r.id, 6),
                (&r.title, 5),
                (&r.scope.text, 3),
                (&stacks, 2),
                (&r.rationale, 2),
                (r.body.as_deref().unwrap_or(""), 1),
                (&r.domain, 2),
            ],
        );
        push("rule", &r.id, &r.title, s);
    }
    for p in &k.projects {
        let aliases = p.aliases.join(" ");
        let stack = p.scan.stack.join(" ");
        let s = score(
            &t,
            &[(&p.id, 6), (&p.name, 6), (&aliases, 5), (&stack, 2), (&p.path, 1), (p.notes.as_deref().unwrap_or(""), 1)],
        );
        push("project", &p.id, &p.name, s);
    }
    for d in &k.decisions {
        push("decision", &d.id, &d.title, score(&t, &[(&d.id, 6), (&d.title, 5), (&d.rationale, 2)]));
    }
    for x in &k.exemplars {
        push("exemplar", &x.id, &x.title, score(&t, &[(&x.id, 6), (&x.title, 5), (&x.project, 2)]));
    }
    for c in &k.conflicts {
        let claims: String = c.members.iter().map(|m| m.claim.as_str()).collect::<Vec<_>>().join(" ");
        push("conflict", &c.id, &c.topic, score(&t, &[(&c.id, 6), (&c.topic, 5), (&claims, 2)]));
    }
    // 메모리는 기존 검색 점수를 그대로(이미 가중치 반영)
    for (m, s) in memory::search(mems, query, usize::MAX) {
        push("memory", &m.reference(), m.description.as_deref().unwrap_or(&m.name), s);
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.kind.cmp(b.kind)).then_with(|| a.id.cmp(&b.id)));
    hits.truncate(limit);
    hits
}

/// 어디선가 근거로 쓰인 참조 — 규칙(폐기 포함: 사람이 이미 판단한 것)·모범 사례·충돌 구성원.
pub fn cited_refs(k: &Knowledge) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for r in &k.rules {
        s.extend(r.evidence.iter().map(|e| e.reference.clone()));
    }
    for x in &k.exemplars {
        s.extend(x.evidence.iter().cloned());
    }
    for c in &k.conflicts {
        s.extend(c.members.iter().map(|m| m.reference.clone()));
    }
    s
}

/// 아직 아무 데서도 근거로 쓰이지 않은 메모리(교훈 모으기 대상). 참조는 짧은 키·폴더 이름 둘 다 인정.
/// `kinds` 가 비어 있으면 종류를 가리지 않는다. 폴더 → 이름 순.
pub fn unused_memories<'a>(mems: &'a [Memory], cited: &BTreeSet<String>, kinds: &[String]) -> Vec<&'a Memory> {
    let mut v: Vec<&Memory> = mems
        .iter()
        .filter(|m| !cited.contains(&m.reference()) && !cited.contains(&format!("mem:{}/{}", m.folder, m.name)))
        .filter(|m| kinds.is_empty() || m.kind.as_ref().is_some_and(|k| kinds.iter().any(|w| w == k)))
        .collect();
    v.sort_by(|a, b| a.short.cmp(&b.short).then_with(|| a.name.cmp(&b.name)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ProjectScan, Scope, Stamp};

    fn mem(folder: &str, short: &str, name: &str, kind: Option<&str>) -> Memory {
        Memory {
            folder: folder.into(),
            short: short.into(),
            name: name.into(),
            description: None,
            kind: kind.map(Into::into),
            path: std::path::PathBuf::from(format!("{folder}/{name}.md")),
            body: String::new(),
            modified: None,
        }
    }

    #[test]
    fn unused_memories_skips_cited_by_either_key_and_filters_kind() {
        let mems = vec![
            mem("C--Users-me-Documents-Workspace-b", "Workspace-b", "z-lesson", Some("feedback")),
            mem("C--Users-me-Documents-Workspace-a", "Workspace-a", "used", Some("feedback")),
            mem("C--Users-me-Documents-Workspace-a", "Workspace-a", "by-folder", Some("feedback")),
            mem("C--Users-me-Documents-Workspace-a", "Workspace-a", "fact", Some("project")),
            mem("C--Users-me-Documents-Workspace-a", "Workspace-a", "untyped", None),
        ];
        let cited: BTreeSet<String> =
            ["mem:Workspace-a/used", "mem:C--Users-me-Documents-Workspace-a/by-folder"].iter().map(|s| s.to_string()).collect();
        let all: Vec<String> = unused_memories(&mems, &cited, &[]).iter().map(|m| m.reference()).collect();
        assert_eq!(all, ["mem:Workspace-a/fact", "mem:Workspace-a/untyped", "mem:Workspace-b/z-lesson"]);
        let fb: Vec<String> = unused_memories(&mems, &cited, &["feedback".into()]).iter().map(|m| m.reference()).collect();
        assert_eq!(fb, ["mem:Workspace-b/z-lesson"], "종류 없는 메모리는 종류를 지정하면 빠진다");
    }

    fn rule(id: &str, status: &str, scope: Scope, applies: &[&str]) -> Rule {
        Rule {
            id: id.into(),
            title: format!("규칙 {id}"),
            body: None,
            domain: if id.contains("UI") { "ui".into() } else { "git".into() },
            status: status.into(),
            scope,
            rationale: "이유".into(),
            evidence: vec![],
            applies_to: applies.iter().map(|s| s.to_string()).collect(),
            weak_at: vec![],
            exemplars: vec![],
            supersedes: vec![],
            created: Stamp { by: "user".into(), at: "2026-11-28T00:00:00Z".into() },
            approved: None,
            updated: None,
        }
    }

    fn project(id: &str, stack: &[&str]) -> Project {
        Project {
            id: id.into(),
            name: id.trim_start_matches("p-").into(),
            path: format!(r"C:\W\{id}"),
            aliases: vec![],
            scan: ProjectScan { at: "x".into(), stack: stack.iter().map(|s| s.to_string()).collect(), ..Default::default() },
            rating: None,
            atlas_id: None,
            notes: None,
        }
    }

    fn scope(projects: &[&str], stacks: &[&str]) -> Scope {
        Scope {
            text: "범위".into(),
            projects: projects.iter().map(|s| s.to_string()).collect(),
            stacks: stacks.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn applies_by_stack_project_and_status() {
        let tauri = project("p-deck", &["tauri", "react"]);
        let godot = project("p-tile", &["godot"]);
        let any = rule("R-GIT-001", "global", scope(&[], &[]), &[]);
        let ui = rule("R-UI-001", "candidate", scope(&[], &["tauri", "wpf"]), &[]);
        let only = rule("R-UI-002", "project", scope(&["p-tile"], &[]), &[]);
        let listed = rule("R-UI-003", "candidate", scope(&[], &["wpf"]), &["p-deck"]);
        let old = rule("R-GIT-002", "retired", scope(&[], &[]), &[]);
        assert!(rule_applies(&any, &tauri) && rule_applies(&any, &godot));
        assert!(rule_applies(&ui, &tauri) && !rule_applies(&ui, &godot));
        assert!(rule_applies(&only, &godot) && !rule_applies(&only, &tauri));
        assert!(rule_applies(&listed, &tauri), "appliesTo는 스택이 달라도 적용");
        assert!(!rule_applies(&old, &tauri));
    }

    #[test]
    fn filter_sorts_and_hides_retired() {
        let rules = vec![
            rule("R-UI-001", "candidate", scope(&[], &[]), &[]),
            rule("R-GIT-002", "retired", scope(&[], &[]), &[]),
            rule("R-GIT-001", "global", scope(&[], &[]), &[]),
        ];
        let ids = |f: &RuleFilter| filter_rules(&rules, f).iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&RuleFilter::default()), vec!["R-GIT-001", "R-UI-001"]);
        assert_eq!(ids(&RuleFilter { include_retired: true, ..Default::default() }), vec!["R-GIT-001", "R-UI-001", "R-GIT-002"]);
        assert_eq!(ids(&RuleFilter { status: Some("retired"), ..Default::default() }), vec!["R-GIT-002"]);
        assert_eq!(ids(&RuleFilter { domain: Some("ui"), ..Default::default() }), vec!["R-UI-001"]);
    }

    #[test]
    fn search_spans_kinds() {
        let mut k = Knowledge::default();
        k.rules.push(rule("R-UI-001", "candidate", scope(&[], &["tauri"]), &[]));
        k.projects.push(project("p-deck", &["tauri"]));
        let hits = search(&k, &[], "tauri", 10);
        let kinds: Vec<&str> = hits.iter().map(|h| h.kind).collect();
        assert!(kinds.contains(&"rule") && kinds.contains(&"project"));
        assert!(search(&k, &[], "R-UI-001", 10)[0].id == "R-UI-001");
    }
}
