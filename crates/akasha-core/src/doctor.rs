//! 점검: 스키마 위반 파일, 깨진 참조, 사라진 경로.

use std::path::Path;

use crate::memory::{self, Memory};
use crate::store::Knowledge;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub level: Level,
    pub target: String,
    pub message: String,
}

fn ref_ok(k: &Knowledge, mems: &[Memory], r: &str) -> bool {
    if r.starts_with("mem:") {
        memory::find_ref(mems, r).is_some()
    } else {
        k.has_id(r)
    }
}

pub fn check(k: &Knowledge, mems: &[Memory]) -> Vec<Finding> {
    let mut out: Vec<Finding> = k
        .warnings
        .iter()
        .map(|w| Finding { level: Level::Error, target: w.target.clone(), message: w.message.clone() })
        .collect();

    let mut refs = |owner: &str, field: &str, list: Vec<&str>| {
        for r in list {
            if !ref_ok(k, mems, r) {
                out.push(Finding {
                    level: Level::Warn,
                    target: owner.to_string(),
                    message: format!("{field}의 참조 {r} 를 찾을 수 없음"),
                });
            }
        }
    };
    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }

    for r in &k.rules {
        refs(&r.id, "evidence", r.evidence.iter().map(|e| e.reference.as_str()).collect());
        refs(&r.id, "scope.projects", strs(&r.scope.projects));
        refs(&r.id, "appliesTo", strs(&r.applies_to));
        refs(&r.id, "weakAt", strs(&r.weak_at));
        refs(&r.id, "exemplars", strs(&r.exemplars));
        refs(&r.id, "supersedes", strs(&r.supersedes));
    }
    for x in &k.exemplars {
        refs(&x.id, "project", vec![x.project.as_str()]);
        refs(&x.id, "demonstrates", strs(&x.demonstrates));
        refs(&x.id, "evidence", strs(&x.evidence));
    }
    for d in &k.decisions {
        refs(&d.id, "affects", strs(&d.affects));
        refs(&d.id, "justifies", strs(&d.justifies));
        refs(&d.id, "supersededBy", d.superseded_by.iter().map(String::as_str).collect());
    }
    for c in &k.conflicts {
        refs(&c.id, "members", c.members.iter().map(|m| m.reference.as_str()).collect());
        if let Some(res) = &c.resolution {
            refs(&c.id, "resolution.rules", strs(&res.rules));
            refs(&c.id, "resolution.adopted", res.adopted.iter().map(String::as_str).collect());
        }
    }
    for p in &k.projects {
        let exists = Path::new(&p.path).exists();
        if !exists && !p.is_missing() {
            out.push(Finding {
                level: Level::Warn,
                target: p.id.clone(),
                message: format!("경로가 없음: {} (akasha scan 으로 사라짐 표시)", p.path),
            });
        } else if exists && p.is_missing() {
            out.push(Finding {
                level: Level::Warn,
                target: p.id.clone(),
                message: "사라짐으로 표시됐지만 경로가 다시 있음 (akasha scan)".into(),
            });
        }
    }
    out.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.target.cmp(&b.target)));
    out
}
