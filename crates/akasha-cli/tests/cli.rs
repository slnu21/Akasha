//! akasha.exe 를 실제로 실행하는 통합 테스트(임시 knowledge).

use std::path::{Path, PathBuf};
use std::process::Command;

struct Env {
    root: PathBuf,
    k: PathBuf,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, d) = (e.path(), to.join(e.file_name()));
        if p.is_dir() { copy_dir(&p, &d) } else { std::fs::copy(&p, &d).unwrap(); }
    }
}

fn env(tag: &str) -> Env {
    let root = std::env::temp_dir().join(format!("akasha-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let k = root.join("knowledge");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/examples"), &k);
    let mem = root.join("projects");
    for (f, n) in [("W", "always-korean"), ("W", "heredoc-ok"), ("W-md", "edit-first")] {
        let d = mem.join(f).join("memory");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{n}.md")), format!("---\nname: {n}\ndescription: 설명 {n}\n---\n본문")).unwrap();
    }
    let cfg = serde_json::json!({ "schemaVersion": 1, "scanRoots": [root.to_string_lossy()], "memoryRoot": mem.to_string_lossy() });
    std::fs::write(k.join("akasha.json"), cfg.to_string()).unwrap();
    Env { root, k }
}

fn run(e: &Env, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_akasha"))
        .arg("--knowledge")
        .arg(&e.k)
        .args(args)
        .env_remove("AKASHA_AGENT")
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn propose_duplicate_and_detail() {
    let e = env("propose");
    let (code, out, err) = run(&e, &[
        "rule", "propose", "--domain", "ui", "--title", "한 시야에 입력을 너무 많이 넣지 않는다", "--scope", "설정·폼 화면",
        "--why", "결정 피로", "--evidence", "mem:W/always-korean=관찰", "--applies", "md-reader", "--by", "s1",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("R-UI-002 [후보] 등록"), "{out}");
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(e.k.join("rules/R-UI-002.json")).unwrap()).unwrap();
    assert_eq!(raw["created"]["by"], "agent:s1");

    let (code, out, _) = run(&e, &["rule", "propose", "--domain", "ui", "--title", "한 시야에 입력을 너무 많이 넣지 않는다!", "--scope", "x", "--why", "y"]);
    assert_eq!(code, 0);
    assert!(out.contains("이미 있음: R-UI-002"), "{out}");

    let (code, out, _) = run(&e, &["rule", "R-UI-002"]);
    assert_eq!(code, 0);
    assert!(out.contains("[후보]") && out.contains("mem:W/always-korean"), "{out}");
}

#[test]
fn propose_from_file_and_bad_refs() {
    let e = env("file");
    let f = e.root.join("rules.json");
    std::fs::write(&f, serde_json::json!([
        { "domain": "git", "title": "여러 줄 커밋 메시지는 파일로", "scope": "PowerShell 세션", "why": "here-string 실패", "evidence": ["mem:W/heredoc-ok"] },
        { "domain": "env", "title": "PowerShell 도구를 우선", "scope": "이 PC", "why": "창 깜빡임" }
    ]).to_string()).unwrap();
    let (code, out, err) = run(&e, &["--json", "rule", "propose", "--file", f.to_str().unwrap(), "--by", "seed"]);
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["results"][0]["created"], "R-GIT-002");
    assert_eq!(v["results"][1]["created"], "R-ENV-001");

    let (code, _, err) = run(&e, &["rule", "propose", "--domain", "ui", "--title", "근거가 없는 메모리", "--scope", "x", "--why", "y", "--evidence", "mem:W/없음"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("찾을 수 없음"));
}

#[test]
fn evidence_and_conflicts() {
    let e = env("conflict");
    let (code, out, _) = run(&e, &["rule", "evidence", "R-GIT-001", "--evidence", "mem:W/heredoc-ok", "--weak", "md-reader"]);
    assert_eq!(code, 0);
    assert!(out.contains("2건 추가"), "{out}");

    let (code, out, err) = run(&e, &[
        "conflict", "open", "--topic", "heredoc 을 써도 되는가",
        "--member", "mem:W/heredoc-ok=대량 치환은 스크립트로", "--member", "mem:W-md/edit-first=Edit 도구가 먼저",
        "--proposal", "Edit 도구가 기본",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("C-02 [후보] 등록"), "{out}");
    let (_, out, _) = run(&e, &["conflict", "list"]);
    assert!(out.contains("C-02") && out.contains("해소안 있음"), "{out}");
    let (code, _, _) = run(&e, &["conflict", "propose", "C-02", "--text", "고친 해소안"]);
    assert_eq!(code, 0);
    let (code, _, err) = run(&e, &["conflict", "open", "--topic", "주장 빠짐", "--member", "mem:W/heredoc-ok", "--member", "mem:W/always-korean=b"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn no_decision_commands_for_agents() {
    let e = env("nopromote");
    for args in [&["rule", "promote", "R-UI-001"][..], &["conflict", "resolve", "C-01"], &["rate", "p-md-reader"]] {
        let (code, _, _) = run(&e, args);
        assert_eq!(code, 2, "{args:?} 가 존재하면 안 됨");
    }
    let (_, help, _) = run(&e, &["--help"]);
    assert!(help.contains("rule propose") && !help.contains("promote"));
}

#[test]
fn memory_list_shows_refs() {
    let e = env("memlist");
    let (code, out, _) = run(&e, &["memory", "list", "--folder", "w-md"]);
    assert_eq!(code, 0);
    assert!(out.contains("mem:W-md/edit-first") && !out.contains("always-korean"), "{out}");
}

#[test]
fn memory_list_unused_drops_cited() {
    let e = env("memunused");
    let refs = |e: &Env| -> Vec<String> {
        let (code, out, err) = run(e, &["--json", "memory", "list", "--unused"]);
        assert_eq!(code, 0, "{err}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        v["memories"].as_array().unwrap().iter().map(|m| m["ref"].as_str().unwrap().to_string()).collect()
    };
    assert!(refs(&e).contains(&"mem:W/heredoc-ok".to_string()));
    let (code, _, _) = run(&e, &["rule", "evidence", "R-GIT-001", "--evidence", "mem:W/heredoc-ok"]);
    assert_eq!(code, 0);
    let after = refs(&e);
    assert!(!after.contains(&"mem:W/heredoc-ok".to_string()), "근거가 되면 빠진다: {after:?}");
    assert!(after.contains(&"mem:W-md/edit-first".to_string()));
    // 종류 지정: 테스트 메모리는 종류가 없으므로 다 빠진다
    let (_, out, _) = run(&e, &["memory", "list", "--unused", "--kind", "feedback"]);
    assert!(out.contains("(0개)"), "{out}");
}

fn run_home(e: &Env, home: &Path, cwd: Option<&Path>, args: &[&str]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_akasha"));
    c.arg("--knowledge").arg(&e.k).args(args).env("USERPROFILE", home).env("HOME", home).env_remove("AKASHA_AGENT");
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let out = c.output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn install_digest_uninstall_round_trip() {
    let e = env("install");
    let home = e.root.join("home");
    let claude = home.join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    let original = "# 계정 규약\r\n\r\n- 한국어 우선\r\n";
    std::fs::write(claude.join("CLAUDE.md"), original).unwrap();

    // 미리보기는 아무것도 쓰지 않는다
    let (code, out, err) = run_home(&e, &home, None, &["install", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("(미리보기)"), "{out}");
    assert!(!claude.join("akasha").exists());
    assert_eq!(std::fs::read_to_string(claude.join("CLAUDE.md")).unwrap(), original);

    let (code, out, err) = run_home(&e, &home, None, &["install"]);
    assert_eq!(code, 0, "{err}");
    let cli = claude.join("akasha").join("bin").join(if cfg!(windows) { "akasha.exe" } else { "akasha" });
    assert!(cli.exists(), "CLI 복사: {out}");
    let rules = std::fs::read_to_string(claude.join("akasha").join("RULES.md")).unwrap();
    assert!(rules.contains("`R-GIT-001`"), "전역 규칙만: {rules}");
    assert!(!rules.contains("R-UI-001"), "후보는 펼치지 않음");
    assert!(!claude.join("skills").join("akasha-ui").exists(), "UI 전역 규칙 0개 → 스킬 없음");
    let harvest = claude.join("skills").join("akasha-harvest").join("SKILL.md");
    assert!(std::fs::read_to_string(&harvest).unwrap().contains("memory list --unused"), "교훈 모으기 스킬");
    let md = std::fs::read_to_string(claude.join("CLAUDE.md")).unwrap();
    assert!(md.starts_with(original) && md.contains("<!-- akasha:begin -->"), "{md}");
    assert!(!md.replace("\r\n", "").contains('\n'), "CRLF 유지");
    assert!(md.contains("\r\n@~/.claude/akasha/RULES.md\r\n"), "RULES.md 는 @ 임포트로: {md}");
    let backups = std::fs::read_dir(claude.join("akasha").join("backup")).unwrap().count();
    assert_eq!(backups, 1);

    // 다시 실행해도 같은 결과, 백업도 늘지 않는다
    let (code, out, _) = run_home(&e, &home, None, &["install"]);
    assert_eq!(code, 0);
    assert!(out.contains("이미 최신") && out.contains("바뀐 것 없음"), "{out}");
    assert_eq!(std::fs::read_dir(claude.join("akasha").join("backup")).unwrap().count(), 1);
    let (code, out, _) = run_home(&e, &home, None, &["doctor"]);
    assert!(!out.contains("digest 가 승인 상태와 다름"), "{code} {out}");

    // 앱 밖에서 규칙이 바뀌면 doctor 가 알려 주고 digest 가 고친다
    let p = e.k.join("rules").join("R-UI-001.json");
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    v["status"] = "global".into();
    v["approved"] = serde_json::json!({ "by": "user", "at": "2026-11-28T00:00:00Z" });
    std::fs::write(&p, v.to_string()).unwrap();
    let (_, out, _) = run_home(&e, &home, None, &["doctor"]);
    assert!(out.contains("digest 가 승인 상태와 다름"), "{out}");
    let (code, out, err) = run_home(&e, &home, None, &["digest"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("akasha-ui"), "UI 스킬 생성: {out}");
    let rules = std::fs::read_to_string(claude.join("akasha").join("RULES.md")).unwrap();
    assert!(rules.contains("`akasha-ui` 스킬을 읽는다"), "{rules}");

    // 해제: CLAUDE.md 원래대로, 생성물 삭제, CLI·knowledge 는 남김
    let (code, out, err) = run_home(&e, &home, None, &["uninstall"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read_to_string(claude.join("CLAUDE.md")).unwrap(), original, "{out}");
    assert!(!claude.join("akasha").join("RULES.md").exists());
    assert!(!claude.join("skills").join("akasha-ui").exists());
    assert!(!claude.join("skills").join("akasha-harvest").exists(), "교훈 모으기 스킬도 지움");
    assert!(cli.exists() && e.k.join("rules").join("R-GIT-001.json").exists());
}

#[test]
fn uninstall_removes_claude_md_that_install_created() {
    // Claude Code 설정이 없던 새 PC: install 이 CLAUDE.md 를 만들고, uninstall 은 빈 파일을 남기지 않는다.
    let e = env("fresh");
    let home = e.root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let md = home.join(".claude").join("CLAUDE.md");
    let (code, _, err) = run_home(&e, &home, None, &["install"]);
    assert_eq!(code, 0, "{err}");
    assert!(std::fs::read_to_string(&md).unwrap().contains("<!-- akasha:begin -->"));

    let (code, out, err) = run_home(&e, &home, None, &["uninstall", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("파일 지움") && md.exists(), "미리보기는 지우지 않는다: {out}");

    let (code, out, err) = run_home(&e, &home, None, &["uninstall"]);
    assert_eq!(code, 0, "{err}");
    assert!(!md.exists(), "안내만 있던 CLAUDE.md 는 지운다: {out}");
    let backups = std::fs::read_dir(home.join(".claude").join("akasha").join("backup")).unwrap().count();
    assert_eq!(backups, 1, "지우기 전 백업은 남는다");
}

#[test]
fn digest_never_overwrites_unmarked_files() {
    let e = env("unmarked");
    let home = e.root.join("home");
    let dir = home.join(".claude").join("akasha");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("RULES.md"), "사람이 쓴 파일").unwrap();
    let (code, _, err) = run_home(&e, &home, None, &["digest"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("덮어쓰지 않습니다"), "{err}");
    assert_eq!(std::fs::read_to_string(dir.join("RULES.md")).unwrap(), "사람이 쓴 파일");
}

#[test]
fn rules_project_dot_uses_current_folder() {
    let e = env("dot");
    let home = e.root.join("home");
    let repo = e.root.join("repo");
    std::fs::create_dir_all(repo.join("src").join("deep")).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    // 예시 프로젝트 경로를 이 임시 저장소로 바꾸고, 그 프로젝트 한정 규칙을 하나 만든다
    let pp = e.k.join("projects").join("p-md-reader.json");
    let mut p: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&pp).unwrap()).unwrap();
    p["path"] = repo.to_string_lossy().to_string().into();
    std::fs::write(&pp, p.to_string()).unwrap();
    let rp = e.k.join("rules").join("R-UI-001.json");
    let mut r: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&rp).unwrap()).unwrap();
    r["status"] = "project".into();
    r["scope"]["projects"] = serde_json::json!(["p-md-reader"]);
    r["approved"] = serde_json::json!({ "by": "user", "at": "2026-11-28T00:00:00Z" });
    std::fs::write(&rp, r.to_string()).unwrap();

    let (code, out, err) = run_home(&e, &home, Some(&repo.join("src").join("deep")), &["rules", "--project", ".", "--status", "project"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("R-UI-001") && !out.contains("R-GIT-001"), "{out}");

    let (code, out, _) = run_home(&e, &home, Some(&home), &["rules", "--project", "."]);
    assert_eq!(code, 0);
    assert!(out.contains("등록된 프로젝트가 아닙니다"), "{out}");
}

#[test]
fn export_writes_global_rules_only() {
    let e = env("export");
    let out_file = e.root.join("out").join("rules.json");
    let (code, out, err) = run(&e, &["export", out_file.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("전역 규칙 1개를 내보냄"), "{out}");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out_file).unwrap()).unwrap();
    assert_eq!(v["format"], "akasha-rules");
    assert_eq!(v["rules"].as_array().unwrap().len(), 1);
    assert_eq!(v["rules"][0]["id"], "R-GIT-001");
    assert!(v["rules"][0].get("evidence").is_none());

    let (code, out, _) = run(&e, &["export", "-"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"akasha-rules\""), "{out}");
}