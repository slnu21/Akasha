//! 스키마 회귀: 예시는 통과하고, 권한·형식을 어긴 사례는 거부돼야 한다
//! (schema/tests/validate_schema.py 를 Rust 로 옮긴 것 — 이제 이 테스트가 기준).

mod common;

use akasha_core::schema::{validate, Kind};
use serde_json::Value;

fn ex(rel: &str) -> Value {
    common::read(&common::examples().join(rel))
}

#[test]
fn all_examples_are_valid() {
    let ex_dir = common::examples();
    let mut count = 0;
    for kind in Kind::ENTITIES {
        let dir = ex_dir.join(kind.dir().unwrap());
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let v = common::read(&e.path());
            assert_eq!(validate(kind, &v), Ok(()), "{}", e.path().display());
            count += 1;
        }
    }
    assert_eq!(validate(Kind::Config, &ex("akasha.json")), Ok(()));
    let events = std::fs::read_to_string(ex_dir.join("events.jsonl")).unwrap();
    for line in events.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(validate(Kind::Event, &v), Ok(()), "{line}");
    }
    assert!(count >= 6, "예시 엔티티가 줄었음: {count}");
}

fn rejected(kind: Kind, v: &Value) -> bool {
    validate(kind, v).is_err()
}

#[test]
fn rule_violations_are_rejected() {
    let r = ex("rules/R-GIT-001.json");
    let mut bad = r.clone();
    bad["approved"]["by"] = "agent:x".into();
    assert!(rejected(Kind::Rule, &bad), "에이전트가 승격한 전역 규칙");
    let mut bad = r.clone();
    bad.as_object_mut().unwrap().remove("approved");
    assert!(rejected(Kind::Rule, &bad), "승인 없는 전역 규칙");
    let mut bad = r.clone();
    bad["status"] = "project".into();
    assert!(rejected(Kind::Rule, &bad), "scope.projects 없는 프로젝트 규칙");
    let mut bad = r.clone();
    bad["id"] = "R-ui-1".into();
    assert!(rejected(Kind::Rule, &bad), "형식이 틀린 규칙 ID");
    let mut bad = r.clone();
    bad["evidence"] = serde_json::json!([{ "ref": "mem:no-slash" }]);
    assert!(rejected(Kind::Rule, &bad), "형식이 틀린 메모리 참조");
    let mut bad = r.clone();
    bad["scope"] = serde_json::json!({});
    assert!(rejected(Kind::Rule, &bad), "범위 문장 없는 규칙");
    let mut bad = r;
    bad["created"]["at"] = "어제".into();
    assert!(rejected(Kind::Rule, &bad), "date-time 형식 위반");
}

#[test]
fn conflict_violations_are_rejected() {
    let c = ex("conflicts/C-01.json");
    let mut bad = c.clone();
    bad.as_object_mut().unwrap().remove("resolution");
    assert!(rejected(Kind::Conflict, &bad), "해소 기록 없는 resolved");
    let mut bad = c.clone();
    let first = bad["members"][0].clone();
    bad["members"] = serde_json::json!([first]);
    assert!(rejected(Kind::Conflict, &bad), "구성원 하나뿐인 충돌");
    let mut bad = c;
    bad["resolution"]["by"] = "agent".into();
    assert!(rejected(Kind::Conflict, &bad), "에이전트가 해소한 충돌");
}

#[test]
fn project_violations_are_rejected() {
    let p = ex("projects/p-md-reader.json");
    let mut bad = p.clone();
    bad["rating"]["by"] = "scan".into();
    assert!(rejected(Kind::Project, &bad), "스캐너가 쓴 평가");
    let mut bad = p;
    bad["scan"]["extra"] = 1.into();
    assert!(rejected(Kind::Project, &bad), "모르는 scan 필드");
}
