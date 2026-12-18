//! 첫 실행 도우미(앱 마법사) 통합 테스트 — 빈 홈 폴더에서 후보 찾기 → 만들기 → 연결 → 해제.

mod common;

use std::path::Path;

use akasha_core::setup::{self, InstallOpts};
use common::TempDir;

fn fake_repo(p: &Path) {
    std::fs::create_dir_all(p.join(".git")).unwrap();
}

#[test]
fn suggest_roots_finds_folders_with_repos_directly_below() {
    let t = TempDir::new("suggest");
    let home = t.path();
    // Documents\Work\{a,b} · Documents\Work\deep\{c} · source\repos\{d} · 저장소 안의 저장소는 보지 않음
    fake_repo(&home.join("Documents").join("Work").join("a"));
    fake_repo(&home.join("Documents").join("Work").join("b"));
    fake_repo(&home.join("Documents").join("Work").join("deep").join("c"));
    fake_repo(&home.join("source").join("repos").join("d"));
    fake_repo(&home.join("Documents").join("Work").join("a").join("vendor").join("x"));
    // 건너뛰는 폴더
    fake_repo(&home.join("AppData").join("Local").join("e"));
    fake_repo(&home.join(".cache").join("f"));
    // 네 단계 아래는 찾지 않는다
    fake_repo(&home.join("a1").join("a2").join("a3").join("a4").join("g"));

    let got = setup::suggest_roots(home);
    let rel: Vec<(String, usize)> = got
        .iter()
        .map(|c| (Path::new(&c.path).strip_prefix(home).unwrap().to_string_lossy().replace('\\', "/"), c.repos))
        .collect();
    assert_eq!(
        rel,
        vec![("Documents/Work".to_string(), 2), ("Documents/Work/deep".to_string(), 1), ("source/repos".to_string(), 1)],
        "저장소 수 순, 같으면 경로 순"
    );
}

#[test]
fn first_run_creates_store_scans_and_connects() {
    let t = TempDir::new("firstrun");
    let home = t.path().join("home");
    let work = home.join("Work");
    common::git_init(&work.join("alpha"), false);
    common::git_init(&work.join("beta"), false);

    // 폴더를 안 고르거나 없는 폴더면 거절
    assert!(setup::first_run(&home, &[]).is_err());
    assert!(setup::first_run(&home, &[home.join("nope").to_string_lossy().to_string()]).is_err());
    assert!(!setup::default_knowledge_dir(&home).exists());

    let r = setup::first_run(&home, &[work.to_string_lossy().to_string()]).unwrap();
    assert!(r.config_created);
    assert_eq!(r.projects, 2);
    let k = setup::default_knowledge_dir(&home);
    assert!(k.join("akasha.json").exists() && k.join("projects").join("p-alpha.json").exists());
    let loc = std::fs::read_to_string(akasha_core::paths::locator_file(&home)).unwrap();
    assert_eq!(Path::new(loc.trim()), k.as_path(), "위치 파일이 기본 knowledge 를 가리킨다");

    // 연결: CLI 원본이 없으면 복사는 건너뛰고 경고, 블록·RULES.md 는 만든다
    assert!(!setup::connected(&home));
    // 실제 홈을 건드리지 않게 반드시 *_in(홈 명시)으로
    let o = InstallOpts { claude_md: None, no_pointer: false, no_copy: false, dry_run: false, cli_source: None };
    let s = setup::install_in(&home, Some(&k), &o).unwrap();
    assert!(s.warnings.iter().any(|w| w.contains("akasha.exe 를 찾지 못해")), "{s:?}");
    assert!(setup::connected(&home));
    assert!(home.join(".claude").join("akasha").join("RULES.md").exists());

    // CLI 원본이 있으면 복사
    let fake_cli = t.path().join("akasha.exe");
    std::fs::write(&fake_cli, b"cli").unwrap();
    let o = InstallOpts { cli_source: Some(fake_cli), ..o };
    setup::install_in(&home, Some(&k), &o).unwrap();
    assert_eq!(std::fs::read(akasha_core::paths::installed_cli(&home)).unwrap(), b"cli");

    // 해제: 안내만 있던 CLAUDE.md 는 지운다
    setup::uninstall_in(&home, Some(&k), None, false).unwrap();
    assert!(!setup::connected(&home) && !home.join(".claude").join("CLAUDE.md").exists());
}
