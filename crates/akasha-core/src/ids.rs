//! 사람이 읽는 ID 발급(영역별 최대값 + 1). 형식은 `schema/common.schema.json`과 같다.

use crate::text::slug;

/// 규칙 영역 → ID 접두. common 스키마 `domain` 설명과 1:1.
pub fn domain_prefix(domain: &str) -> Option<&'static str> {
    Some(match domain {
        "ui" => "UI",
        "verify" => "VER",
        "env" => "ENV",
        "git" => "GIT",
        "workflow" => "WF",
        "comm" => "COM",
        "data" => "DAT",
        "other" => "ETC",
        _ => return None,
    })
}

/// 그 영역의 다음 규칙 ID. 예: 기존 R-UI-001, R-UI-003 → R-UI-004.
pub fn next_rule_id<'a>(existing: impl IntoIterator<Item = &'a str>, domain: &str) -> Option<String> {
    let prefix = domain_prefix(domain)?;
    let head = format!("R-{prefix}-");
    let max = existing
        .into_iter()
        .filter_map(|id| id.strip_prefix(&head))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    Some(format!("{head}{:03}", max + 1))
}

/// 순번 ID(`D-`, `X-`, `C-`). 최소 2자리. 예: C-01, C-02 … C-100.
pub fn next_seq_id<'a>(existing: impl IntoIterator<Item = &'a str>, letter: char) -> String {
    let head = format!("{letter}-");
    let max = existing
        .into_iter()
        .filter_map(|id| id.strip_prefix(&head))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{head}{:02}", max + 1)
}

/// 폴더 이름 → 프로젝트 ID 바탕. 영문이 하나도 없으면 `None`.
pub fn project_id_base(folder_name: &str) -> Option<String> {
    let s = slug(folder_name);
    if s.is_empty() {
        None
    } else {
        Some(format!("p-{s}"))
    }
}

/// 이미 쓰인 ID와 겹치면 `-2`, `-3` …을 붙인다.
pub fn unique_id<'a>(base: &str, existing: impl IntoIterator<Item = &'a str> + Clone) -> String {
    let taken = |c: &str| existing.clone().into_iter().any(|e| e == c);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !taken(c))
        .expect("무한 반복자")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_ids() {
        let ids = ["R-UI-001", "R-UI-003", "R-GIT-001", "R-UI-bad"];
        assert_eq!(next_rule_id(ids, "ui").unwrap(), "R-UI-004");
        assert_eq!(next_rule_id(ids, "git").unwrap(), "R-GIT-002");
        assert_eq!(next_rule_id(ids, "verify").unwrap(), "R-VER-001");
        assert_eq!(next_rule_id(ids, "nope"), None);
    }

    #[test]
    fn seq_ids() {
        assert_eq!(next_seq_id([], 'C'), "C-01");
        assert_eq!(next_seq_id(["C-01", "C-09", "D-20"], 'C'), "C-10");
        assert_eq!(next_seq_id(["D-99"], 'D'), "D-100");
    }

    #[test]
    fn project_ids() {
        assert_eq!(project_id_base("md-reader").unwrap(), "p-md-reader");
        assert_eq!(project_id_base("work tracker").unwrap(), "p-work-tracker");
        assert_eq!(project_id_base("한결"), None);
        let existing = ["p-a", "p-a-2"];
        assert_eq!(unique_id("p-a", existing), "p-a-3");
        assert_eq!(unique_id("p-b", existing), "p-b");
    }

    #[test]
    fn issued_ids_match_schema_patterns() {
        // 발급한 ID가 스키마 패턴을 통과하는지(규칙 파일 최소형으로 확인)
        let id = next_rule_id(["R-COM-009"], "comm").unwrap();
        let rule = serde_json::json!({
            "id": id, "type": "rule", "title": "테스트 규칙", "domain": "comm",
            "status": "candidate", "scope": {"text": "전체"}, "rationale": "이유",
            "created": {"by": "agent:test", "at": "2026-11-28T00:00:00Z"}
        });
        assert!(crate::schema::validate(crate::schema::Kind::Rule, &rule).is_ok());
    }
}
