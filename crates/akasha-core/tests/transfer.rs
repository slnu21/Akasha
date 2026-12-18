//! 규칙 옮기기 통합 테스트: 내보내기(전역만·경로 정리) → 다른 저장소에 가져오기(사람만·중복 건너뜀·ID 충돌).

mod common;

use std::path::{Path, PathBuf};

use akasha_core::policy::Actor;
use akasha_core::store::Knowledge;
use akasha_core::transfer::{self, Action, PortableRule, RulesFile};
use common::TempDir;

fn store(tmp: &TempDir, name: &str) -> PathBuf {
    let root = tmp.path().join(name);
    std::fs::create_dir_all(&root).unwrap();
    common::example_knowledge(tmp, &root, &root.join("projects"))
}

fn portable(id: &str, domain: &str, title: &str) -> PortableRule {
    PortableRule {
        id: id.into(),
        domain: domain.into(),
        title: title.into(),
        body: None,
        scope: "모든 세션".into(),
        stacks: vec![],
        rationale: "옛 PC에서 겪음".into(),
    }
}

fn file(rules: Vec<PortableRule>) -> RulesFile {
    RulesFile { format: transfer::FORMAT.into(), version: transfer::VERSION, exported: "2026-12-18T00:00:00Z".into(), rules }
}

fn set_text(k: &Path, id: &str, key: &str, text: &str) {
    let p = k.join("rules").join(format!("{id}.json"));
    let mut v = common::read(&p);
    v[key] = serde_json::Value::String(text.into());
    common::write(&p, &v);
}

#[test]
fn export_takes_only_global_rules_without_pc_bound_parts() {
    let tmp = TempDir::new("xfer-export");
    let k = store(&tmp, "a");
    let home = tmp.path().join("home");
    set_text(&k, "R-GIT-001", "rationale", &format!("{}\\.claude\\x 에서 겪음 · D:\\dev\\y", home.display()));
    let kn = Knowledge::load(&k).unwrap();
    let ex = transfer::export(&kn, &home);
    // 예시 저장소: R-GIT-001 전역, R-UI-001 후보 → 전역 하나만
    assert_eq!(ex.file.rules.len(), 1);
    let r = &ex.file.rules[0];
    assert_eq!(r.id, "R-GIT-001");
    assert_eq!(r.rationale, "~\\.claude\\x 에서 겪음 · D:\\dev\\y");
    assert_eq!(ex.home_replaced, vec!["R-GIT-001"]);
    assert_eq!(ex.warnings.len(), 1, "{:?}", ex.warnings);
    assert!(ex.warnings[0].contains("D:\\dev\\y"));
    // 근거·프로젝트·승인 기록 칸 자체가 없다
    let json = serde_json::to_value(&ex.file).unwrap();
    let keys: Vec<&str> = json["rules"][0].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["id", "domain", "title", "scope", "rationale"]);

    let out = tmp.path().join("out").join("rules.json");
    transfer::write_file(&out, &ex.file).unwrap();
    let back = transfer::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(back, ex.file);
}

#[test]
fn import_adds_global_rules_skips_same_titles_and_renames_taken_ids() {
    let tmp = TempDir::new("xfer-import");
    let k = store(&tmp, "b");
    let f = file(vec![
        // 같은 제목(공백·문장부호 무시) → 건너뜀
        portable("R-GIT-001", "git", "커밋 성공을 확인한 뒤에만 머지 · worktree 삭제"),
        // ID 가 이미 쓰임(R-UI-001 후보) → R-UI-002
        portable("R-UI-001", "ui", "모달은 Esc 로 닫힌다"),
        // 비어 있는 ID → 그대로
        portable("R-ENV-004", "env", "PowerShell 도구를 우선한다"),
        // 파일 안 중복 → 건너뜀
        portable("R-ENV-005", "env", "PowerShell 도구를 우선한다."),
        // 모르는 영역 → 건너뜀
        portable("R-ZZ-001", "zz", "알 수 없는 영역의 규칙"),
    ]);
    let kn = Knowledge::load(&k).unwrap();
    let preview = transfer::plan(&kn, &f);
    let done = transfer::import(&k, &Actor::User, &f).unwrap();
    assert_eq!(preview, done, "미리보기와 실제가 같다");
    let acts: Vec<_> = done.iter().map(|p| p.action.clone()).collect();
    assert!(matches!(&acts[0], Action::Skip { existing: Some(e), .. } if e == "R-GIT-001"));
    assert_eq!(acts[1], Action::Add { id: "R-UI-002".into(), renamed: true });
    assert_eq!(acts[2], Action::Add { id: "R-ENV-004".into(), renamed: false });
    assert!(matches!(&acts[3], Action::Skip { reason, .. } if reason.contains("반복")));
    assert!(matches!(&acts[4], Action::Skip { reason, .. } if reason.contains("영역")));

    let kn = Knowledge::load(&k).unwrap();
    assert!(kn.warnings.is_empty(), "{:?}", kn.warnings);
    let r = kn.rule("R-UI-002").unwrap();
    assert_eq!(r.status, "global");
    assert_eq!(r.approved.as_ref().unwrap().by, "user");
    assert!(r.evidence.is_empty());
    let events = std::fs::read_to_string(k.join("events.jsonl")).unwrap();
    let last: serde_json::Value = serde_json::from_str(events.lines().last().unwrap()).unwrap();
    assert_eq!(last["op"], "create");
    assert_eq!(last["data"]["via"], "import");
    assert_eq!(last["data"]["from"], "R-ENV-004");

    // 두 번 가져와도 늘지 않는다
    let again = transfer::import(&k, &Actor::User, &f).unwrap();
    assert!(again.iter().all(|p| matches!(p.action, Action::Skip { .. })));
}

#[test]
fn retired_rule_is_not_revived_and_agent_cannot_import() {
    let tmp = TempDir::new("xfer-retired");
    let k = store(&tmp, "c");
    akasha_core::ops::retire_rule(&k, &Actor::User, "R-UI-001", None).unwrap();
    let title = Knowledge::load(&k).unwrap().rule("R-UI-001").unwrap().title.clone();
    let f = file(vec![portable("R-UI-001", "ui", &title)]);
    let err = transfer::import(&k, &Actor::Agent(Some("t".into())), &f).unwrap_err();
    assert_eq!(err.exit_code(), 4);
    let done = transfer::import(&k, &Actor::User, &f).unwrap();
    assert!(matches!(&done[0].action, Action::Skip { reason, .. } if reason.contains("폐기")));
}
