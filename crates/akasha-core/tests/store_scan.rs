//! 저장소 읽기(fail-soft)·점검·스캔 통합 테스트 — 임시 폴더에 실제 git 저장소를 만들어 돌린다.

mod common;

use akasha_core::doctor::{self, Level};
use akasha_core::store::Knowledge;
use akasha_core::{scan, writer};
use common::TempDir;

#[test]
fn load_examples_and_tolerate_broken_files() {
    let tmp = TempDir::new("load");
    let k_dir = common::example_knowledge(&tmp, tmp.path(), tmp.path());
    // 깨진 JSON, 스키마 위반, 파일명≠id 하나씩
    std::fs::write(k_dir.join("rules").join("R-UI-009.json"), "{ 깨짐").unwrap();
    common::write(&k_dir.join("rules").join("R-UI-010.json"), &serde_json::json!({ "id": "R-UI-010" }));
    let mut moved = common::read(&k_dir.join("rules").join("R-UI-001.json"));
    moved["id"] = "R-UI-011".into();
    common::write(&k_dir.join("rules").join("R-UI-012.json"), &moved);

    let k = Knowledge::load(&k_dir).unwrap();
    assert!(k.rule("R-UI-001").is_some() && k.rule("r-git-001").is_some());
    assert_eq!(k.projects.len(), 1);
    assert_eq!(k.conflicts.len(), 1);
    let targets: Vec<&str> = k.warnings.iter().map(|w| w.target.as_str()).collect();
    assert!(targets.iter().any(|t| t.ends_with("R-UI-009.json")));
    assert!(targets.iter().any(|t| t.ends_with("R-UI-010.json")));
    assert!(k.warnings.iter().any(|w| w.message.contains("파일 이름")));
    assert_eq!(k.find_projects("MD-READER").len(), 1);
    assert_eq!(k.find_projects("md-").len(), 1);
    assert!(k.find_projects("없음").is_empty());
}

#[test]
fn missing_config_is_not_configured_error() {
    let tmp = TempDir::new("nocfg");
    let err = Knowledge::load(tmp.path()).unwrap_err();
    assert!(err.to_string().contains("akasha init"));
}

#[test]
fn doctor_reports_broken_refs_and_missing_paths() {
    let tmp = TempDir::new("doctor");
    let k_dir = common::example_knowledge(&tmp, tmp.path(), tmp.path());
    let k = Knowledge::load(&k_dir).unwrap();
    let f = doctor::check(&k, &[]);
    // 예시는 존재하지 않는 프로젝트(p-spendlens 등)·메모리를 가리키고, 예시 경로는 이 PC에 없다
    assert!(f.iter().any(|x| x.level == Level::Warn && x.message.contains("p-spendlens")));
    assert!(f.iter().any(|x| x.message.contains("mem:")));
    assert!(f.iter().any(|x| x.target == "p-md-reader" && x.message.contains("경로가 없음")));
    assert!(f.iter().all(|x| x.level == Level::Warn), "예시에는 스키마 위반이 없어야 함");
}

#[test]
fn scan_creates_updates_and_marks_missing() {
    let tmp = TempDir::new("scan");
    let root = tmp.path().join("ws");
    let mem_root = tmp.path().join("projects");
    std::fs::create_dir_all(&mem_root).unwrap();

    // 저장소 셋: Tauri+React 앱, 커밋 없는 파이썬, 제외 폴더 / git 아님 하나
    let app = root.join("deck");
    common::git_init(&app, true);
    std::fs::create_dir_all(app.join("src-tauri")).unwrap();
    std::fs::write(app.join("src-tauri").join("tauri.conf.json"), "{}").unwrap();
    std::fs::write(app.join("package.json"), r#"{"dependencies":{"react":"18"}}"#).unwrap();
    std::fs::create_dir_all(app.join("docs")).unwrap();
    std::fs::write(app.join("docs").join("TASKS.md"), "# t").unwrap();
    let py = root.join("graft");
    common::git_init(&py, false);
    std::fs::write(py.join("pyproject.toml"), "").unwrap();
    common::git_init(&root.join(".worktrees"), false);
    // WPF: csproj 가 두 단계 아래
    let wpf = root.join("dock");
    common::git_init(&wpf, false);
    std::fs::create_dir_all(wpf.join("src").join("Dock")).unwrap();
    std::fs::write(
        wpf.join("src").join("Dock").join("Dock.csproj"),
        "<Project><PropertyGroup><UseWPF>true</UseWPF></PropertyGroup></Project>",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("plain")).unwrap();

    // 메모리 폴더: deck 의 키
    let key = akasha_core::paths::folder_key(&app.to_string_lossy());
    std::fs::create_dir_all(mem_root.join(&key).join("memory")).unwrap();

    let k_dir = common::example_knowledge(&tmp, &root, &mem_root);

    // dry-run 은 아무것도 쓰지 않는다
    let dry = scan::run(&k_dir, true).unwrap();
    assert_eq!(dry.created, vec!["p-deck", "p-dock", "p-graft"]);
    assert!(!k_dir.join("projects").join("p-deck.json").exists());

    let r1 = scan::run(&k_dir, false).unwrap();
    assert_eq!(r1.created, vec!["p-deck", "p-dock", "p-graft"]);
    let dock = common::read(&k_dir.join("projects").join("p-dock.json"));
    assert_eq!(dock["scan"]["stack"], serde_json::json!(["dotnet", "wpf"]));
    assert_eq!(r1.missing, vec!["p-md-reader"]);

    let deck = common::read(&k_dir.join("projects").join("p-deck.json"));
    assert_eq!(deck["scan"]["stack"], serde_json::json!(["tauri", "react", "node"]));
    assert_eq!(deck["scan"]["hasTasks"], true);
    assert_eq!(deck["scan"]["git"]["commits"], 1);
    assert_eq!(deck["scan"]["git"]["branch"], "main");
    assert_eq!(deck["scan"]["memoryDirs"].as_array().unwrap().len(), 1);
    let graft = common::read(&k_dir.join("projects").join("p-graft.json"));
    assert_eq!(graft["scan"]["stack"], serde_json::json!(["python"]));
    assert!(graft["scan"]["git"].get("commits").is_none(), "커밋 없으면 비움");

    // 사람이 쓴 필드(평가)는 스캔이 보존해야 한다
    let md = common::read(&k_dir.join("projects").join("p-md-reader.json"));
    assert_eq!(md["scan"]["missing"], true);
    assert_eq!(md["rating"]["by"], "user");

    // 두 번째 스캔: 바뀐 게 없으면 다시 쓰지 않는다
    let r2 = scan::run(&k_dir, false).unwrap();
    assert!(r2.created.is_empty() && r2.updated.is_empty() && r2.missing.is_empty());
    assert_eq!(r2.unchanged, 3);

    // 바뀌면 갱신
    std::fs::write(py.join("package.json"), "{}").unwrap();
    let r3 = scan::run(&k_dir, false).unwrap();
    assert_eq!(r3.updated, vec!["p-graft"]);

    // 이벤트: 새 3 + 사라짐 1 + 갱신 1, 모두 scan 행위자
    let events = std::fs::read_to_string(k_dir.join("events.jsonl")).unwrap();
    let scan_lines: Vec<&str> = events.lines().filter(|l| l.contains(r#""actor":"scan""#)).collect();
    assert_eq!(scan_lines.len(), 5);
}

#[test]
fn init_creates_store_keeps_existing_config_and_writes_locator() {
    let tmp = TempDir::new("init");
    let home = tmp.path().join("home");
    let k_dir = tmp.path().join("knowledge");
    let r = akasha_core::store::init(&k_dir, &["C:\\ws".into()], &[], &home).unwrap();
    assert!(r.config_created && r.previous_locator.is_none());
    let k = Knowledge::load(&k_dir).unwrap();
    assert_eq!(k.config().scan_exclude, vec![".worktrees", ".venvs"]);
    assert!(k_dir.join("rules").is_dir() && k_dir.join("conflicts").is_dir());
    let loc = std::fs::read_to_string(akasha_core::paths::locator_file(&home)).unwrap();
    assert!(loc.trim().ends_with("knowledge"));

    // 다시 실행: 설정은 그대로, 다른 위치로 init 하면 이전 위치를 알려 준다
    let r2 = akasha_core::store::init(&k_dir, &["D:\\other".into()], &[], &home).unwrap();
    assert!(!r2.config_created);
    assert_eq!(Knowledge::load(&k_dir).unwrap().config().scan_roots, vec!["C:\\ws"]);
    let r3 = akasha_core::store::init(&tmp.path().join("k2"), &["C:\\ws".into()], &[], &home).unwrap();
    assert!(r3.previous_locator.is_some());
}

#[test]
fn lock_times_out_while_held() {
    let tmp = TempDir::new("lock");
    let held = writer::StoreLock::acquire(tmp.path(), std::time::Duration::from_millis(100)).unwrap();
    let err = writer::StoreLock::acquire(tmp.path(), std::time::Duration::from_millis(120));
    assert_eq!(err.err().map(|e| e.exit_code()), Some(5));
    drop(held);
    assert!(writer::StoreLock::acquire(tmp.path(), std::time::Duration::from_millis(100)).is_ok());
}

#[test]
fn write_entity_refuses_schema_violation() {
    let tmp = TempDir::new("write");
    let path = tmp.path().join("rules").join("R-UI-001.json");
    let bad = serde_json::json!({ "id": "R-UI-001", "type": "rule" });
    let err = writer::write_entity(&path, akasha_core::schema::Kind::Rule, &bad).unwrap_err();
    assert_eq!(err.exit_code(), 3);
    assert!(!path.exists());
}
