//! 쓰기 작업 통합 테스트: 제안(에이전트)·판단(사람)·권한 거부·중복·병행 쓰기.

mod common;

use std::path::{Path, PathBuf};

use akasha_core::memory::{self, Memory};
use akasha_core::ops::{self, Promotion, Proposed, Resolve, RuleDraft};
use akasha_core::policy::Actor;
use akasha_core::store::Knowledge;
use common::TempDir;

struct Fixture {
    _tmp: TempDir,
    k: PathBuf,
    mems: Vec<Memory>,
}

fn fixture(tag: &str) -> Fixture {
    let tmp = TempDir::new(tag);
    let mem_root = tmp.path().join("projects");
    for (folder, name) in [("W", "always-korean"), ("W", "heredoc-ok"), ("W-md", "edit-first")] {
        let d = mem_root.join(folder).join("memory");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{name}.md")), format!("---\nname: {name}\ndescription: d\n---\n본문")).unwrap();
    }
    let k = common::example_knowledge(&tmp, tmp.path(), &mem_root);
    let (mems, _) = memory::load_all(&mem_root, tmp.path());
    Fixture { _tmp: tmp, k, mems }
}

fn agent() -> Actor {
    Actor::Agent(Some("t".into()))
}

fn draft(title: &str) -> RuleDraft {
    RuleDraft {
        domain: "ui".into(),
        title: title.into(),
        scope_text: "설정·폼 화면".into(),
        rationale: "결정 피로".into(),
        ..Default::default()
    }
}

fn events(k: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(k.join("events.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn agent_proposes_rule_with_resolved_refs() {
    let f = fixture("propose");
    let mut d = draft("한 시야에 사용자 입력을 너무 많이 넣지 않는다");
    d.evidence = vec![("mem:W/always-korean".into(), Some("관찰".into()))];
    d.applies = vec!["md-reader".into()]; // 이름으로도 받는다
    let out = ops::propose_rule(&f.k, &agent(), &f.mems, &d).unwrap();
    assert_eq!(out, Proposed::Created("R-UI-002".into()));
    let raw = common::read(&f.k.join("rules").join("R-UI-002.json"));
    assert_eq!(raw["status"], "candidate");
    assert_eq!(raw["created"]["by"], "agent:t");
    assert_eq!(raw["appliesTo"], serde_json::json!(["p-md-reader"]));
    assert_eq!(raw["evidence"][0]["ref"], "mem:W/always-korean");
    let ev = events(&f.k);
    assert_eq!(ev.last().unwrap()["op"], "propose");
    assert!(Knowledge::load(&f.k).unwrap().warnings.is_empty());
}

#[test]
fn duplicate_title_returns_existing_id() {
    let f = fixture("dup");
    // 예시 R-UI-001 「설명은 나열하지 말고 ?에 숨긴다」 — 띄어쓰기·문장부호만 다르게
    let out = ops::propose_rule(&f.k, &agent(), &f.mems, &draft("설명은 나열하지 말고 ? 에 숨긴다.")).unwrap();
    assert_eq!(out, Proposed::Duplicate("R-UI-001".into()));
    assert!(!f.k.join("rules").join("R-UI-002.json").exists());
}

#[test]
fn unknown_refs_are_rejected_without_writing() {
    let f = fixture("badref");
    let mut d = draft("새 규칙 하나");
    d.evidence = vec![("mem:W/없는메모리".into(), None)];
    assert_eq!(ops::propose_rule(&f.k, &agent(), &f.mems, &d).unwrap_err().exit_code(), 2);
    let mut d = draft("새 규칙 둘");
    d.applies = vec!["없는-프로젝트".into()];
    assert_eq!(ops::propose_rule(&f.k, &agent(), &f.mems, &d).unwrap_err().exit_code(), 2);
    let mut d = draft("새 규칙 셋");
    d.domain = "nope".into();
    assert_eq!(ops::propose_rule(&f.k, &agent(), &f.mems, &d).unwrap_err().exit_code(), 2);
    assert!(events(&f.k).iter().all(|e| e["op"] != "propose"));
}

#[test]
fn agent_cannot_decide() {
    let f = fixture("policy");
    let before = std::fs::read_to_string(f.k.join("rules").join("R-UI-001.json")).unwrap();
    let a = agent();
    let codes = [
        ops::promote_rule(&f.k, &a, "R-UI-001", Promotion::Global).unwrap_err().exit_code(),
        ops::retire_rule(&f.k, &a, "R-UI-001", None).unwrap_err().exit_code(),
        ops::edit_rule(&f.k, &a, "R-UI-001", None, Some("x")).unwrap_err().exit_code(),
        ops::rate_project(&f.k, &a, "p-md-reader", "ok", None).unwrap_err().exit_code(),
        ops::resolve_conflict(&f.k, &a, "C-01", &Resolve::Dismiss { note: None }).unwrap_err().exit_code(),
        ops::rate_project(&f.k, &Actor::Scan, "p-md-reader", "ok", None).unwrap_err().exit_code(),
    ];
    assert_eq!(codes, [4; 6]);
    // 사람도 스캔 결과를 흉내 낼 수 없고, 에이전트 제안은 사람도 할 수 있다
    assert_eq!(std::fs::read_to_string(f.k.join("rules").join("R-UI-001.json")).unwrap(), before);
}

#[test]
fn user_promotes_retires_and_edits() {
    let f = fixture("promote");
    let u = Actor::User;
    ops::promote_rule(&f.k, &u, "r-ui-001", Promotion::Project).unwrap(); // 대소문자 무시
    let raw = common::read(&f.k.join("rules").join("R-UI-001.json"));
    assert_eq!(raw["status"], "project");
    assert_eq!(raw["scope"]["projects"], serde_json::json!(["p-md-reader", "p-spendlens", "p-archyscape"]));
    assert_eq!(raw["approved"]["by"], "user");
    ops::promote_rule(&f.k, &u, "R-UI-001", Promotion::Global).unwrap();
    assert_eq!(common::read(&f.k.join("rules").join("R-UI-001.json"))["status"], "global");
    ops::edit_rule(&f.k, &u, "R-UI-001", None, Some("데스크톱 도구 UI 전체")).unwrap();
    assert_eq!(common::read(&f.k.join("rules").join("R-UI-001.json"))["scope"]["text"], "데스크톱 도구 UI 전체");
    ops::retire_rule(&f.k, &u, "R-UI-001", Some("더 이상 안 씀")).unwrap();
    assert_eq!(common::read(&f.k.join("rules").join("R-UI-001.json"))["status"], "retired");
    assert_eq!(ops::promote_rule(&f.k, &u, "R-UI-001", Promotion::Global).unwrap_err().exit_code(), 2);
    let ops_seen: Vec<String> = events(&f.k).iter().map(|e| e["op"].as_str().unwrap().to_string()).collect();
    assert!(ops_seen.ends_with(&["promote".into(), "promote".into(), "update".into(), "retire".into()]));
    // 폐기 후 같은 제목은 다시 후보로 올릴 수 있다
    assert!(matches!(
        ops::propose_rule(&f.k, &agent(), &f.mems, &draft("설명은 나열하지 말고 ?에 숨긴다")).unwrap(),
        Proposed::Created(_)
    ));
}

#[test]
fn evidence_is_added_once() {
    let f = fixture("evidence");
    let ev = vec![("mem:W/heredoc-ok".to_string(), None)];
    assert_eq!(ops::add_evidence(&f.k, &agent(), &f.mems, "R-GIT-001", &ev, &["md-reader".into()], &[]).unwrap(), 2);
    assert_eq!(ops::add_evidence(&f.k, &agent(), &f.mems, "R-GIT-001", &ev, &["p-md-reader".into()], &[]).unwrap(), 0);
    let raw = common::read(&f.k.join("rules").join("R-GIT-001.json"));
    assert_eq!(raw["evidence"].as_array().unwrap().len(), 2);
    assert_eq!(raw["status"], "global", "근거 추가는 상태를 바꾸지 않는다");
    assert_eq!(raw["approved"]["by"], "user");
}

#[test]
fn conflict_lifecycle_open_propose_resolve() {
    let f = fixture("conflict");
    let a = agent();
    let members = vec![
        ("mem:W/heredoc-ok".to_string(), "대량 치환은 스크립트로".to_string()),
        ("mem:W-md/edit-first".to_string(), "Edit 도구가 먼저".to_string()),
    ];
    let c = ops::open_conflict(&f.k, &a, &f.mems, "heredoc 써도 되나", &members).unwrap();
    assert_eq!(c, Proposed::Created("C-02".into()));
    let rev: Vec<_> = members.iter().rev().cloned().collect();
    assert_eq!(ops::open_conflict(&f.k, &a, &f.mems, "다른 말", &rev).unwrap(), Proposed::Duplicate("C-02".into()));
    assert_eq!(ops::open_conflict(&f.k, &a, &f.mems, "하나뿐", &members[..1]).unwrap_err().exit_code(), 2);

    ops::propose_resolution(&f.k, &a, "C-02", "소스 편집은 Edit 도구가 기본", Some("모든 세션")).unwrap();
    assert_eq!(common::read(&f.k.join("conflicts").join("C-02.json"))["proposal"]["by"], "agent:t");

    let how = Resolve::NewRule { title: "소스 편집은 Edit 도구가 기본".into(), domain: "env".into(), scope_text: "모든 세션".into(), note: None };
    let rid = ops::resolve_conflict(&f.k, &Actor::User, "C-02", &how).unwrap().unwrap();
    assert_eq!(rid, "R-ENV-001");
    let rule = common::read(&f.k.join("rules").join("R-ENV-001.json"));
    assert_eq!((rule["status"].as_str(), rule["approved"]["by"].as_str()), (Some("global"), Some("user")));
    assert_eq!(rule["evidence"].as_array().unwrap().len(), 2);
    let conf = common::read(&f.k.join("conflicts").join("C-02.json"));
    assert_eq!(conf["status"], "resolved");
    assert_eq!(conf["resolution"]["rules"], serde_json::json!(["R-ENV-001"]));
    // 이미 해소됨 → 다시 못 함, 해소안도 못 씀
    assert_eq!(ops::resolve_conflict(&f.k, &Actor::User, "C-02", &Resolve::Dismiss { note: None }).unwrap_err().exit_code(), 2);
    assert_eq!(ops::propose_resolution(&f.k, &a, "C-02", "다시", None).unwrap_err().exit_code(), 2);
}

#[test]
fn adopt_one_and_dismiss() {
    let f = fixture("adopt");
    let members = vec![("mem:W/heredoc-ok".to_string(), "가".to_string() + "나"), ("mem:W/always-korean".to_string(), "다라".to_string())];
    ops::open_conflict(&f.k, &agent(), &f.mems, "주제 하나", &members).unwrap();
    let bad = Resolve::AdoptOne { adopted: "mem:W-md/edit-first".into(), note: None };
    assert_eq!(ops::resolve_conflict(&f.k, &Actor::User, "C-02", &bad).unwrap_err().exit_code(), 2);
    let ok = Resolve::AdoptOne { adopted: "mem:W/heredoc-ok".into(), note: Some("이쪽이 맞음".into()) };
    assert_eq!(ops::resolve_conflict(&f.k, &Actor::User, "C-02", &ok).unwrap(), None);
    let conf = common::read(&f.k.join("conflicts").join("C-02.json"));
    assert_eq!(conf["resolution"]["adopted"], "mem:W/heredoc-ok");

    let members2 = vec![("mem:W-md/edit-first".to_string(), "마바".to_string()), ("mem:W/always-korean".to_string(), "사아".to_string())];
    ops::open_conflict(&f.k, &agent(), &f.mems, "주제 둘", &members2).unwrap();
    ops::resolve_conflict(&f.k, &Actor::User, "C-03", &Resolve::Dismiss { note: Some("범위가 다를 뿐".into()) }).unwrap();
    assert_eq!(common::read(&f.k.join("conflicts").join("C-03.json"))["status"], "dismissed");
    assert!(Knowledge::load(&f.k).unwrap().warnings.is_empty());
}

#[test]
fn user_rates_project_and_scan_keeps_it() {
    let f = fixture("rate");
    ops::rate_project(&f.k, &Actor::User, "p-md-reader", "problem", Some("밀도 과다")).unwrap();
    let raw = common::read(&f.k.join("projects").join("p-md-reader.json"));
    assert_eq!(raw["rating"]["ui"], "problem");
    assert_eq!(raw["rating"]["by"], "user");
    assert_eq!(ops::rate_project(&f.k, &Actor::User, "p-md-reader", "great", None).unwrap_err().exit_code(), 2);
    // 스캔이 평가를 덮지 않는다(경로가 없어 사라짐 표시만 바뀜)
    akasha_core::scan::run(&f.k, false).unwrap();
    assert_eq!(common::read(&f.k.join("projects").join("p-md-reader.json"))["rating"]["ui"], "problem");
}

#[test]
fn parallel_proposals_get_unique_ids() {
    let f = fixture("parallel");
    let k = f.k.clone();
    let mems = f.mems.clone();
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let k = k.clone();
            let mems = mems.clone();
            std::thread::spawn(move || {
                let a = Actor::Agent(Some(format!("s{i}")));
                ops::propose_rule(&k, &a, &mems, &draft(&format!("병행 규칙 {i}번"))).unwrap()
            })
        })
        .collect();
    let mut ids: Vec<String> = handles.into_iter().map(|h| h.join().unwrap().id().to_string()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 8, "{ids:?}");
    let k_loaded = Knowledge::load(&k).unwrap();
    assert!(k_loaded.warnings.is_empty());
    assert_eq!(k_loaded.rules.len(), 2 + 8);
    assert_eq!(events(&k).iter().filter(|e| e["op"] == "propose").count(), 8);
}
