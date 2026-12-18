//! 앱(뷰어)에 넘기는 스냅샷: knowledge + 메모리 색인을 한 번에 직렬화한다.
//! 배치·문양은 프론트(TS)가 계산하고, 여기서는 "무엇이 있고 무엇이 무엇에 붙는가"만 정한다.

use serde::Serialize;

use crate::memory::Memory;
use crate::model::{Conflict, Decision, Exemplar, Rule};
use crate::store::Knowledge;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: String,
    pub name: String,
    pub path: String,
    pub stack: Vec<String>,
    pub first_commit: Option<String>,
    pub last_commit: Option<String>,
    pub commits: Option<u64>,
    pub branch: Option<String>,
    pub has_tasks: bool,
    pub missing: bool,
    /// exemplary | ok | problem
    pub rating: Option<String>,
    pub rating_reason: Option<String>,
    /// 스캔 시각(커밋이 없을 때 날짜 대용)
    pub scanned: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryView {
    #[serde(rename = "ref")]
    pub reference: String,
    pub short: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: Option<String>,
    pub modified: Option<String>,
    pub path: String,
    /// 이 메모리가 속한 프로젝트(메모리 폴더로 판정). 없으면 전역 구역.
    pub project: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WarningView {
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub knowledge_dir: String,
    pub projects: Vec<ProjectView>,
    pub rules: Vec<Rule>,
    pub decisions: Vec<Decision>,
    pub exemplars: Vec<Exemplar>,
    pub conflicts: Vec<Conflict>,
    pub memories: Vec<MemoryView>,
    pub warnings: Vec<WarningView>,
}

pub fn snapshot(k: &Knowledge, mems: &[Memory], extra_warnings: &[crate::store::Warning]) -> Snapshot {
    let projects: Vec<ProjectView> = k
        .projects
        .iter()
        .map(|p| {
            let g = p.scan.git.clone().unwrap_or_default();
            ProjectView {
                id: p.id.clone(),
                name: p.name.clone(),
                path: p.path.clone(),
                stack: p.scan.stack.clone(),
                first_commit: g.first_commit,
                last_commit: g.last_commit,
                commits: g.commits,
                branch: g.branch,
                has_tasks: p.scan.has_tasks == Some(true),
                missing: p.is_missing(),
                rating: p.rating.as_ref().map(|r| r.ui.clone()),
                rating_reason: p.rating.as_ref().and_then(|r| r.reason.clone()),
                scanned: p.scan.at.clone(),
            }
        })
        .collect();
    let owner = |short: &str| -> Option<String> {
        k.projects
            .iter()
            .find(|p| p.scan.memory_dirs.iter().any(|d| d == short))
            .map(|p| p.id.clone())
    };
    let memories = mems
        .iter()
        .map(|m| MemoryView {
            reference: m.reference(),
            short: m.short.clone(),
            name: m.name.clone(),
            description: m.description.clone(),
            kind: m.kind.clone(),
            modified: m.modified.clone(),
            path: m.path.to_string_lossy().to_string(),
            project: owner(&m.short),
        })
        .collect();
    let warnings = k
        .warnings
        .iter()
        .chain(extra_warnings)
        .map(|w| WarningView { target: w.target.clone(), message: w.message.clone() })
        .collect();
    Snapshot {
        knowledge_dir: k.dir.to_string_lossy().to_string(),
        projects,
        rules: k.rules.iter().filter(|r| r.status != "retired").cloned().collect(),
        decisions: k.decisions.clone(),
        exemplars: k.exemplars.clone(),
        conflicts: k.conflicts.clone(),
        memories,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::parse_memory;
    use crate::model::{Project, ProjectScan, Scope, Stamp};
    use std::path::PathBuf;

    #[test]
    fn memories_attach_to_owning_project_and_retired_rules_are_hidden() {
        let mut k = Knowledge::default();
        k.projects.push(Project {
            id: "p-deck".into(),
            name: "deck".into(),
            path: r"C:\W\deck".into(),
            aliases: vec![],
            scan: ProjectScan { at: "2026-11-28T00:00:00Z".into(), memory_dirs: vec!["W-deck".into()], ..Default::default() },
            rating: None,
            atlas_id: None,
            notes: None,
        });
        let rule = |id: &str, status: &str| Rule {
            id: id.into(),
            title: "t".into(),
            body: None,
            domain: "git".into(),
            status: status.into(),
            scope: Scope { text: "s".into(), ..Default::default() },
            rationale: "r".into(),
            evidence: vec![],
            applies_to: vec![],
            weak_at: vec![],
            exemplars: vec![],
            supersedes: vec![],
            created: Stamp { by: "user".into(), at: "2026-11-28T00:00:00Z".into() },
            approved: None,
            updated: None,
        };
        k.rules.push(rule("R-GIT-001", "candidate"));
        k.rules.push(rule("R-GIT-002", "retired"));
        let mems = vec![
            parse_memory("F1", "W-deck", "a", PathBuf::new(), "본문"),
            parse_memory("F2", "W", "b", PathBuf::new(), "본문"),
        ];
        let s = snapshot(&k, &mems, &[]);
        assert_eq!(s.memories[0].project.as_deref(), Some("p-deck"));
        assert_eq!(s.memories[1].project, None);
        assert_eq!(s.rules.len(), 1);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["memories"][0]["ref"], "mem:W-deck/a");
        assert!(json["projects"][0].get("firstCommit").is_some());
    }
}
