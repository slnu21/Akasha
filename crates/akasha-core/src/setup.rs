//! digest · install · uninstall — 승인된 규칙을 다른 폴더의 세션에 닿게 하는 연결(M4, ADR 0003).
//! knowledge 는 건드리지 않는다. 바꾸는 것: CLI 복사본, digest 파일, 전역 CLAUDE.md 의 표식 블록(백업 후).
//! CLI(`akasha install`)와 앱(첫 실행 마법사의 「Claude Code 에 연결」)이 같은 코드를 쓴다.
//! 첫 실행 도우미: [`suggest_roots`](스캔 폴더 후보) · [`connected`](연결 여부).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::store::Knowledge;
use crate::{claude_md, digest, paths, time, writer, Error, Result};

#[derive(Debug, Serialize)]
pub struct Steps {
    pub lines: Vec<String>,
    pub warnings: Vec<String>,
}

impl Steps {
    fn new() -> Self {
        Steps { lines: vec![], warnings: vec![] }
    }
    fn say(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
    }
}

fn home() -> Result<PathBuf> {
    paths::home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))
}

fn backup(home: &Path, file: &Path) -> Result<PathBuf> {
    let stamp: String = time::now_iso().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let dest = paths::akasha_home(home).join("backup").join(format!("{name}.{stamp}.bak"));
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| Error::Io(p.to_path_buf(), e))?;
    }
    std::fs::copy(file, &dest).map_err(|e| Error::Io(dest.clone(), e))?;
    Ok(dest)
}

/// digest 를 계획대로 쓰고 결과를 Steps 에 적는다.
pub fn run_digest(k: &Knowledge, home: &Path, dry_run: bool, s: &mut Steps) -> Result<()> {
    let plan = digest::plan(k, home);
    s.warnings.extend(plan.warnings.iter().cloned());
    if dry_run {
        for p in digest::stale(&plan) {
            s.say(format!("(미리보기) 갱신 예정: {}", p.display()));
        }
        s.say(format!("(미리보기) 전역 규칙 {}개 · RULES.md {}줄", plan.global, plan.rules_lines));
        return Ok(());
    }
    let rep = digest::apply(&plan)?;
    for p in &rep.written {
        s.say(format!("썼음: {}", p.display()));
    }
    for p in &rep.removed {
        s.say(format!("지움: {} (규칙 0개)", p.display()));
    }
    if !rep.changed() {
        s.say("digest 바뀐 것 없음");
    }
    s.say(format!("전역 규칙 {}개 · RULES.md {}줄", plan.global, plan.rules_lines));
    Ok(())
}

pub fn digest_cmd(kdir: Option<&Path>, dry_run: bool) -> Result<Steps> {
    let k = Knowledge::load(&paths::resolve_knowledge(kdir)?)?;
    let mut s = Steps::new();
    run_digest(&k, &home()?, dry_run, &mut s)?;
    Ok(s)
}

pub struct InstallOpts {
    pub claude_md: Option<PathBuf>,
    pub no_pointer: bool,
    pub no_copy: bool,
    pub dry_run: bool,
    /// `~/.claude/akasha/bin` 에 복사할 CLI 실행 파일. CLI 는 자기 자신, 앱은 옆에 놓인 akasha.exe.
    /// 없으면 복사를 건너뛴다(이미 설치된 CLI 가 있으면 그걸 쓴다).
    pub cli_source: Option<PathBuf>,
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub fn install(kdir: Option<&Path>, o: &InstallOpts) -> Result<Steps> {
    install_in(&home()?, kdir, o)
}

/// [`install`] 을 주어진 홈 폴더에(테스트·앱이 홈을 명시할 때).
pub fn install_in(home: &Path, kdir: Option<&Path>, o: &InstallOpts) -> Result<Steps> {
    let home = home.to_path_buf();
    let k = Knowledge::load(&paths::resolve_knowledge(kdir)?)?;
    let mut s = Steps::new();
    let pre = if o.dry_run { "(미리보기) " } else { "" };

    // 1) CLI 복사본 — 안내 블록과 digest 가 이 절대 경로를 가리킨다.
    let target = paths::installed_cli(&home);
    if o.no_copy {
        s.say("CLI 복사 건너뜀 (--no-copy)");
    } else if let Some(me) = o.cli_source.as_deref().filter(|p| p.exists()) {
        let me = me.to_path_buf();
        if same_file(&me, &target) {
            s.say(format!("CLI 이미 설치된 것에서 실행 중: {}", target.display()));
        } else if o.dry_run {
            s.say(format!("{pre}CLI 복사: {} → {}", me.display(), target.display()));
        } else {
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| Error::Io(p.to_path_buf(), e))?;
            }
            std::fs::copy(&me, &target).map_err(|e| Error::Io(target.clone(), e))?;
            s.say(format!("CLI 복사: {}", target.display()));
        }
    } else if target.exists() {
        s.say(format!("CLI 복사 건너뜀 — 이미 설치된 것을 씀: {}", target.display()));
    } else {
        s.warnings.push(format!(
            "akasha.exe 를 찾지 못해 복사하지 않음 — 세션이 프로젝트 규칙을 조회하려면 akasha.exe 를 앱 옆에 두고 다시 연결하세요 ({})",
            target.display()
        ));
    }

    // 2) digest
    run_digest(&k, &home, o.dry_run, &mut s)?;

    // 3) 전역 CLAUDE.md 안내 블록
    if o.no_pointer {
        s.say("CLAUDE.md 안내 건너뜀 (--no-pointer)");
        return Ok(s);
    }
    let md = o.claude_md.clone().unwrap_or_else(|| paths::global_claude_md(&home));
    let before = std::fs::read_to_string(&md).unwrap_or_default();
    let (rules_file, _) = digest::locations(&k, &home);
    let after = claude_md::upsert(&before, &claude_md::block(&rules_file, &target, &home));
    if after == before {
        s.say(format!("CLAUDE.md 안내 이미 최신: {}", md.display()));
    } else if o.dry_run {
        s.say(format!(
            "{pre}CLAUDE.md 안내 {}: {}",
            if claude_md::has_block(&before) { "갱신" } else { "추가" },
            md.display()
        ));
    } else {
        if md.exists() {
            let b = backup(&home, &md)?;
            s.say(format!("백업: {}", b.display()));
        }
        writer::write_atomic(&md, &after)?;
        s.say(format!("CLAUDE.md 안내 {}: {}", if claude_md::has_block(&before) { "갱신" } else { "추가" }, md.display()));
    }
    Ok(s)
}

pub fn uninstall(kdir: Option<&Path>, claude_md_path: Option<PathBuf>, dry_run: bool) -> Result<Steps> {
    uninstall_in(&home()?, kdir, claude_md_path, dry_run)
}

/// [`uninstall`] 을 주어진 홈 폴더에.
pub fn uninstall_in(home: &Path, kdir: Option<&Path>, claude_md_path: Option<PathBuf>, dry_run: bool) -> Result<Steps> {
    let home = home.to_path_buf();
    let mut s = Steps::new();
    let pre = if dry_run { "(미리보기) " } else { "" };

    let md = claude_md_path.unwrap_or_else(|| paths::global_claude_md(&home));
    let text = std::fs::read_to_string(&md).unwrap_or_default();
    match claude_md::remove(&text) {
        // 안내만 있던 파일(대개 install 이 새로 만든 것)은 비워 두지 않고 지운다 — 백업은 남는다.
        Some(after) if !dry_run => {
            let b = backup(&home, &md)?;
            s.say(format!("백업: {}", b.display()));
            if after.trim().is_empty() {
                std::fs::remove_file(&md).map_err(|e| Error::Io(md.clone(), e))?;
                s.say(format!("CLAUDE.md 안내 뺌 — 남은 내용이 없어 파일 지움: {}", md.display()));
            } else {
                writer::write_atomic(&md, &after)?;
                s.say(format!("CLAUDE.md 안내 뺌: {}", md.display()));
            }
        }
        Some(after) if after.trim().is_empty() => s.say(format!("{pre}CLAUDE.md 안내 뺌 — 남은 내용이 없어 파일 지움: {}", md.display())),
        Some(_) => s.say(format!("{pre}CLAUDE.md 안내 뺌: {}", md.display())),
        None => s.say(format!("CLAUDE.md 에 안내 없음: {}", md.display())),
    }

    // digest 생성물(표식 있는 것만). knowledge 를 못 읽어도 기본 위치는 치운다.
    let (rules_file, skill_dir) = match paths::resolve_knowledge(kdir).and_then(|d| Knowledge::load(&d)) {
        Ok(k) => digest::locations(&k, &home),
        Err(_) => (paths::akasha_home(&home).join("RULES.md"), home.join(".claude").join("skills")),
    };
    let mut files = vec![rules_file];
    files.extend(digest::SKILL_DOMAINS.iter().map(|d| digest::skill_file(&skill_dir, d)));
    files.push(digest::skill_file(&skill_dir, digest::HARVEST));
    for f in files {
        if !f.exists() {
            continue;
        }
        if !digest::is_generated(&f) {
            s.warnings.push(format!("{} 는 표식이 없어 남겨 둠", f.display()));
            continue;
        }
        if !dry_run {
            std::fs::remove_file(&f).map_err(|e| Error::Io(f.clone(), e))?;
            if let Some(dir) = f.parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("akasha-"))) {
                let _ = std::fs::remove_dir(dir);
            }
        }
        s.say(format!("{pre}지움: {}", f.display()));
    }
    s.say(format!(
        "남겨 둔 것: knowledge(데이터) · CLI {} — 필요 없으면 직접 지우세요",
        paths::installed_cli(&home).display()
    ));
    Ok(s)
}

/* ---------- 첫 실행 도우미(앱 마법사) ---------- */

/// 전역 CLAUDE.md 에 Akasha 안내 블록이 있나 — 승인한 규칙이 세션에 닿는 상태인가.
pub fn connected(home: &Path) -> bool {
    std::fs::read_to_string(paths::global_claude_md(home)).is_ok_and(|t| claude_md::has_block(&t))
}

/// 앱이 처음 만들 때 쓰는 knowledge 위치: `~/.claude/akasha/knowledge`.
pub fn default_knowledge_dir(home: &Path) -> PathBuf {
    paths::akasha_home(home).join("knowledge")
}

/// 스캔 폴더 후보 하나: 바로 아래에 git 저장소가 `repos` 개 있는 폴더.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RootCandidate {
    pub path: String,
    pub repos: usize,
}

/// 후보를 찾을 때 들어가지 않는 폴더(소문자 비교). 점·`$` 로 시작하는 폴더도 건너뛴다.
const SKIP_SUGGEST: [&str; 8] = ["appdata", "node_modules", "target", "dist", "build", "bin", "obj", "application data"];

fn is_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            !n.starts_with('.') && !n.starts_with('$') && !SKIP_SUGGEST.contains(&n.as_str())
        })
        .collect();
    v.sort();
    v
}

/// 스캐너는 스캔 폴더 **바로 아래**의 git 저장소만 프로젝트로 잡는다 → 그런 저장소를 가진 폴더를 홈 아래
/// 세 단계까지 찾는다(저장소 안으로는 들어가지 않음). 저장소가 많은 순, 같으면 경로 순.
pub fn suggest_roots(home: &Path) -> Vec<RootCandidate> {
    let mut out = Vec::new();
    let mut frontier = vec![home.to_path_buf()];
    for _depth in 0..3 {
        let mut next = Vec::new();
        for dir in &frontier {
            for child in child_dirs(dir) {
                if is_repo(&child) {
                    continue;
                }
                let repos = child_dirs(&child).iter().filter(|g| is_repo(g)).count();
                if repos > 0 {
                    out.push(RootCandidate { path: child.to_string_lossy().to_string(), repos });
                }
                next.push(child);
            }
        }
        frontier = next;
    }
    out.sort_by(|a, b| b.repos.cmp(&a.repos).then_with(|| a.path.cmp(&b.path)));
    out
}

/// 첫 실행 결과.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstRun {
    pub knowledge: String,
    /// 설정을 새로 만들었나(이미 있던 설정은 그대로 둔다)
    pub config_created: bool,
    pub projects: usize,
    pub warnings: Vec<String>,
}

/// 앱 마법사의 「만들기」: 기본 위치에 knowledge 를 만들고(`init`) 한 번 스캔한다.
pub fn first_run(home: &Path, roots: &[String]) -> Result<FirstRun> {
    let roots: Vec<String> = roots.iter().map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect();
    if roots.is_empty() {
        return Err(Error::Usage("프로젝트를 찾을 폴더를 하나 이상 고르세요".into()));
    }
    for r in &roots {
        if !Path::new(r).is_dir() {
            return Err(Error::Usage(format!("폴더가 없습니다: {r}")));
        }
    }
    let dir = default_knowledge_dir(home);
    let made = crate::store::init(&dir, &roots, &[], home)?;
    let report = crate::scan::run(&dir, false)?;
    Ok(FirstRun {
        knowledge: dir.to_string_lossy().to_string(),
        config_created: made.config_created,
        projects: report.created.len() + report.updated.len() + report.unchanged,
        warnings: report.warnings.iter().map(|w| format!("{}: {}", w.target, w.message)).collect(),
    })
}