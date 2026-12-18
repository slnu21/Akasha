//! 프로젝트 스캐너: scanRoots 바로 아래 git 저장소 → `projects/*.json`의 `scan` 블록.
//! scan 블록 밖(평가·메모·별칭)은 절대 건드리지 않는다. 바뀐 게 없으면 파일을 다시 쓰지 않는다.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::ids::{project_id_base, unique_id};
use crate::model::{GitInfo, ProjectScan};
use crate::paths::{folder_key, home_dir, normalize_for_compare, short_folder_key};
use crate::policy::{self, Actor, Op};
use crate::schema::Kind;
use crate::store::{read_json, Knowledge, Warning};
use crate::time::now_iso;
use crate::writer::{append_event, write_entity, StoreLock};
use crate::{Error, Result};

/// 스택 표식 순서(결과 순서를 고정해 같은 폴더 → 같은 결과).
const STACK_ORDER: [&str; 13] = [
    "tauri", "electron", "react", "vue", "svelte", "expo", "node", "dotnet", "wpf", "godot", "python", "rust", "jekyll",
];

/// 하위 탐색에서 건너뛸 폴더.
const SKIP_DIRS: [&str; 9] = ["node_modules", ".git", "target", "bin", "obj", "dist", ".venv", "build", ".godot"];

fn listed(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn has_ext(p: &Path, exts: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// 폴더 내용으로 스택 표식을 고른다(루트 + 한 단계 아래).
pub fn detect_stack(dir: &Path) -> Vec<String> {
    let mut found: Vec<&str> = Vec::new();
    let mut add = |s: &'static str| {
        if !found.contains(&s) {
            found.push(s);
        }
    };
    // 루트 + 두 단계 아래까지(.NET 은 보통 src/<이름>/<이름>.csproj)
    let subdirs = |d: &Path| -> Vec<PathBuf> {
        listed(d)
            .into_iter()
            .filter(|p| p.is_dir() && !SKIP_DIRS.contains(&name_of(p).as_str()) && !name_of(p).starts_with('.'))
            .collect()
    };
    let mut candidates = vec![dir.to_path_buf()];
    for child in subdirs(dir) {
        candidates.extend(subdirs(&child));
        candidates.push(child);
    }
    for d in &candidates {
        let is_root = d == dir;
        if d.join("src-tauri").join("tauri.conf.json").exists() || (!is_root && d.join("tauri.conf.json").exists()) {
            add("tauri");
        }
        if d.join("project.godot").exists() {
            add("godot");
        }
        let pkg = d.join("package.json");
        if pkg.exists() {
            add("node");
            if let Ok(v) = read_json(&pkg) {
                let deps = |k: &str| v.get(k).and_then(|o| o.as_object()).cloned().unwrap_or_default();
                let mut all = deps("dependencies");
                all.extend(deps("devDependencies"));
                for (dep, tag) in [
                    ("react", "react"),
                    ("expo", "expo"),
                    ("vue", "vue"),
                    ("svelte", "svelte"),
                    ("electron", "electron"),
                    ("@tauri-apps/api", "tauri"),
                ] {
                    if all.contains_key(dep) {
                        add(tag);
                    }
                }
            }
        }
        for f in listed(d).into_iter().filter(|p| p.is_file()) {
            if has_ext(&f, &["csproj"]) {
                add("dotnet");
                if std::fs::read_to_string(&f).is_ok_and(|t| t.contains("<UseWPF>true</UseWPF>")) {
                    add("wpf");
                }
            } else if has_ext(&f, &["sln", "slnx"]) {
                add("dotnet");
            }
        }
        if is_root {
            if ["pyproject.toml", "setup.py", "requirements.txt"].iter().any(|f| d.join(f).exists()) {
                add("python");
            }
            if d.join("Cargo.toml").exists() {
                add("rust");
            }
            if d.join("_config.yml").exists() && (d.join("Gemfile").exists() || d.join("_posts").is_dir()) {
                add("jekyll");
            }
        }
    }
    let mut out: Vec<String> = STACK_ORDER.iter().filter(|s| found.contains(s)).map(|s| s.to_string()).collect();
    // tauri 앱의 Rust 셸은 별도 스택으로 세지 않는다
    if out.iter().any(|s| s == "tauri") {
        out.retain(|s| s != "rust");
    }
    out
}

pub fn is_git_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// 원격 주소에서 사용자 정보(토큰·아이디)를 지운다. 예: `https://tok@github.com/a/b` → `https://github.com/a/b`
pub fn sanitize_remote(url: &str) -> String {
    let url = url.trim();
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some((_, host_path)) = rest.split_once('@').filter(|(user, _)| !user.contains('/')) {
            return format!("{scheme}://{host_path}");
        }
    }
    url.to_string()
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW — 앱에서 불러도 콘솔 창이 뜨지 않게
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// `git worktree list --porcelain` 출력 → 본 폴더를 뺀 worktree 경로.
pub fn parse_worktrees(porcelain: &str, main: &Path) -> Vec<String> {
    let main_n = normalize_for_compare(&main.to_string_lossy());
    porcelain
        .lines()
        .filter_map(|l| l.strip_prefix("worktree "))
        .map(|p| p.replace('/', "\\"))
        .filter(|p| normalize_for_compare(p) != main_n)
        .collect()
}

/// git 정보(실패한 항목은 비움 — fail-soft).
pub fn git_info(dir: &Path) -> GitInfo {
    let first = git(dir, &["log", "--max-parents=0", "--format=%cs", "HEAD"])
        .and_then(|s| s.lines().map(str::to_string).min());
    GitInfo {
        remote: git(dir, &["remote", "get-url", "origin"]).map(|u| sanitize_remote(&u)),
        branch: git(dir, &["branch", "--show-current"]),
        first_commit: first,
        last_commit: git(dir, &["log", "-1", "--format=%cs", "HEAD"]),
        commits: git(dir, &["rev-list", "--count", "HEAD"]).and_then(|s| s.parse().ok()),
        worktrees: git(dir, &["worktree", "list", "--porcelain"])
            .map(|s| parse_worktrees(&s, dir))
            .unwrap_or_default(),
    }
}

/// 이 프로젝트에 대응하는 메모리 폴더(짧은 키). 본 폴더 키와 같거나, 중앙 worktree(`.worktrees/<이름>/…`)에서 연 세션.
pub fn memory_dirs_for(project_path: &str, folder_name: &str, memory_folders: &[String], home: &Path) -> Vec<String> {
    let own = folder_key(project_path);
    let wt = format!("--worktrees-{}-", folder_key(folder_name));
    memory_folders
        .iter()
        .filter(|f| f.eq_ignore_ascii_case(&own) || f.contains(&wt))
        .map(|f| short_folder_key(f, home))
        .collect()
}

/// scanRoots 바로 아래 git 저장소(제외 목록 반영).
pub fn discover(roots: &[String], exclude: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        for p in listed(Path::new(root)) {
            let n = name_of(&p);
            if p.is_dir() && !exclude.iter().any(|x| x.eq_ignore_ascii_case(&n)) && is_git_repo(&p) {
                out.push(p);
            }
        }
    }
    out
}

pub fn scan_dir(dir: &Path, memory_folders: &[String], home: &Path, at: &str) -> ProjectScan {
    let path = dir.to_string_lossy().to_string();
    ProjectScan {
        at: at.to_string(),
        stack: detect_stack(dir),
        git: Some(git_info(dir)),
        has_tasks: Some(dir.join("docs").join("TASKS.md").exists()),
        memory_dirs: memory_dirs_for(&path, &name_of(dir), memory_folders, home),
        missing: None,
    }
}

#[derive(Debug, Default)]
pub struct ScanReport {
    pub created: Vec<String>,
    pub updated: Vec<String>,
    pub unchanged: usize,
    pub missing: Vec<String>,
    pub warnings: Vec<Warning>,
}

fn memory_folders(root: &Path) -> Vec<String> {
    listed(root).into_iter().filter(|p| p.is_dir()).map(|p| name_of(&p)).collect()
}

/// 스캔 실행. `dry_run`이면 아무것도 쓰지 않고 보고만.
pub fn run(dir: &Path, dry_run: bool) -> Result<ScanReport> {
    let actor = Actor::Scan;
    policy::check(&actor, Op::WriteScan)?;
    let _lock = if dry_run { None } else { Some(StoreLock::acquire(dir, Duration::from_secs(5))?) };
    let k = Knowledge::load(dir)?;
    let cfg = k.config();
    let home = home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
    let mem_root = crate::paths::expand_home(&cfg.memory_root, &home);
    let mem_folders = memory_folders(&mem_root);
    let at = now_iso();
    let mut report = ScanReport { warnings: k.warnings.clone(), ..Default::default() };
    let mut taken: Vec<String> = k.projects.iter().map(|p| p.id.clone()).collect();

    for repo in discover(&cfg.scan_roots, &cfg.scan_exclude) {
        let path_s = repo.to_string_lossy().to_string();
        let scan = scan_dir(&repo, &mem_folders, &home, &at);
        match k.project_by_path(&path_s) {
            Some(p) => {
                if p.scan.same_content(&scan) {
                    report.unchanged += 1;
                    continue;
                }
                if !dry_run {
                    let file = &k.files[&p.id];
                    let mut raw = read_json(file)?;
                    raw["scan"] = serde_json::to_value(&scan).expect("scan 직렬화");
                    write_entity(file, Kind::Project, &raw)?;
                    event(dir, &p.id, "스캔 갱신", &at)?;
                }
                report.updated.push(p.id.clone());
            }
            None => {
                let folder = name_of(&repo);
                let Some(base) = project_id_base(&folder) else {
                    report.warnings.push(Warning {
                        target: path_s.clone(),
                        message: "폴더 이름에 영문·숫자가 없어 ID를 만들 수 없음 — 건너뜀".into(),
                    });
                    continue;
                };
                let id = unique_id(&base, taken.iter().map(String::as_str));
                taken.push(id.clone());
                if !dry_run {
                    let raw = json!({
                        "id": id, "type": "project", "name": folder, "path": path_s,
                        "scan": serde_json::to_value(&scan).expect("scan 직렬화"),
                    });
                    let file = dir.join("projects").join(format!("{id}.json"));
                    write_entity(&file, Kind::Project, &raw)?;
                    event(dir, &id, "새 프로젝트 발견", &at)?;
                }
                report.created.push(id);
            }
        }
    }

    // 사라진 경로: 지우지 않고 표시만
    for p in &k.projects {
        if p.is_missing() || Path::new(&p.path).exists() {
            continue;
        }
        if !dry_run {
            let file = &k.files[&p.id];
            let mut raw = read_json(file)?;
            raw["scan"]["missing"] = Value::Bool(true);
            raw["scan"]["at"] = Value::String(at.clone());
            write_entity(file, Kind::Project, &raw)?;
            event(dir, &p.id, "경로 사라짐", &at)?;
        }
        report.missing.push(p.id.clone());
    }
    Ok(report)
}

fn event(dir: &Path, target: &str, summary: &str, at: &str) -> Result<()> {
    append_event(dir, &json!({ "ts": at, "actor": "scan", "op": "scan", "target": target, "summary": summary }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_userinfo_is_removed() {
        assert_eq!(sanitize_remote("https://tok123@github.com/a/b.git"), "https://github.com/a/b.git");
        assert_eq!(sanitize_remote("https://user:pw@host/x"), "https://host/x");
        assert_eq!(sanitize_remote("https://github.com/a/b.git\n"), "https://github.com/a/b.git");
        assert_eq!(sanitize_remote("git@github.com:a/b.git"), "git@github.com:a/b.git");
    }

    #[test]
    fn worktrees_exclude_main() {
        let out = "worktree C:/W/claude/Tilebound\nHEAD abc\nbranch refs/heads/main\n\nworktree C:/W/.worktrees/Tilebound/develop-x\nHEAD def\n";
        assert_eq!(
            parse_worktrees(out, Path::new(r"C:\W\claude\Tilebound")),
            vec![r"C:\W\.worktrees\Tilebound\develop-x".to_string()]
        );
    }

    #[test]
    fn memory_dirs_match_own_and_central_worktrees() {
        let home = Path::new(r"C:\Users\me");
        let folders: Vec<String> = [
            "C--Users-me-Documents-Workspace-claude-Tilebound",
            "C--Users-me-Documents-Workspace--worktrees-Tilebound-develop-ui",
            "C--Users-me-Documents-Workspace-claude-Tilebound-old",
            "C--Users-me-Documents-Workspace-claude",
        ]
        .map(String::from)
        .to_vec();
        let got = memory_dirs_for(r"C:\Users\me\Documents\Workspace\claude\Tilebound", "Tilebound", &folders, home);
        assert_eq!(got, vec!["Workspace-claude-Tilebound", "Workspace--worktrees-Tilebound-develop-ui"]);
    }

    #[test]
    fn same_content_ignores_scan_time() {
        let a = ProjectScan { at: "1".into(), stack: vec!["tauri".into()], ..Default::default() };
        let mut b = a.clone();
        b.at = "2".into();
        assert!(a.same_content(&b));
        b.stack.push("react".into());
        assert!(!a.same_content(&b));
    }
}
