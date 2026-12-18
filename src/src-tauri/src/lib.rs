//! Akasha 앱 셸. 파일 I/O 는 전부 여기(Rust)서 akasha-core 로 — 프론트는 invoke 로 스냅샷만 받는다.
//! 쓰기 커맨드(승격·폐기·고치기·충돌 해소·평가)는 행위자 user 로만 기록한다(ADR 0005).

mod watch;

use std::path::PathBuf;
use std::sync::Mutex;

use akasha_core::memory::{self, Memory};
use akasha_core::ops;
use akasha_core::policy::Actor;
use akasha_core::paths::{self, home_dir};
use akasha_core::setup;
use akasha_core::store::Knowledge;
use akasha_core::transfer;
use akasha_core::view::{self, Snapshot};
use serde::Serialize;
use tauri::{Manager, State};

/// 마지막으로 읽은 메모리 색인(본문 조회용).
#[derive(Default)]
struct AppState {
    memories: Mutex<Vec<Memory>>,
}

/// 프론트에 주는 결과: 설정이 없으면 안내만.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum LoadResult {
    Ok { snapshot: Box<Snapshot> },
    NotConfigured { message: String },
    Error { message: String },
}

struct Loaded {
    snapshot: Snapshot,
    memories: Vec<Memory>,
    knowledge_dir: PathBuf,
    memory_root: PathBuf,
}

fn load() -> Result<Loaded, akasha_core::Error> {
    let dir = paths::resolve_knowledge(None)?;
    let k = Knowledge::load(&dir)?;
    let home = home_dir().ok_or_else(|| akasha_core::Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
    let memory_root = paths::expand_home(&k.config().memory_root, &home);
    let (mems, warns) = memory::load_all(&memory_root, &home);
    Ok(Loaded { snapshot: view::snapshot(&k, &mems, &warns), memories: mems, knowledge_dir: dir, memory_root })
}

#[tauri::command]
fn load_graph(state: State<AppState>) -> LoadResult {
    match load() {
        Ok(l) => {
            *state.memories.lock().expect("메모리 색인 잠금") = l.memories;
            LoadResult::Ok { snapshot: Box::new(l.snapshot) }
        }
        Err(e @ akasha_core::Error::NotConfigured(_)) => LoadResult::NotConfigured { message: e.to_string() },
        Err(e) => LoadResult::Error { message: e.to_string() },
    }
}

/// 메모리 본문(프론트매터 제외). 없으면 None.
#[tauri::command]
fn memory_body(reference: String, state: State<AppState>) -> Option<String> {
    let mems = state.memories.lock().expect("메모리 색인 잠금");
    memory::find_ref(&mems, &reference).map(|m| m.body.clone())
}

/* ---------- 사람의 판단(쓰기) — 행위자는 항상 user ---------- */

fn knowledge_dir() -> Result<PathBuf, String> {
    paths::resolve_knowledge(None).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActResult {
    /// 충돌 해소로 새로 생긴 규칙
    new_rule: Option<String>,
    /// digest(RULES.md) 갱신 실패 — 판단 자체는 저장됨(fail-soft). 설치 전이면 시도하지 않는다.
    digest_error: Option<String>,
}

/// 판단이 저장된 뒤: 설치돼 있으면 RULES.md·영역 스킬을 다시 만든다.
fn done(dir: &std::path::Path, new_rule: Option<String>) -> ActResult {
    let digest_error = paths::home_dir()
        .and_then(|home| akasha_core::digest::refresh_if_installed(dir, &home).err())
        .map(|e| e.to_string());
    ActResult { new_rule, digest_error }
}

#[tauri::command]
fn promote_rule(id: String, to: String) -> Result<ActResult, String> {
    let to = match to.as_str() {
        "global" => ops::Promotion::Global,
        "project" => ops::Promotion::Project,
        _ => return Err(format!("승격 대상 {to} 없음")),
    };
    let dir = knowledge_dir()?;
    ops::promote_rule(&dir, &Actor::User, &id, to).map_err(|e| e.to_string())?;
    Ok(done(&dir, None))
}

#[tauri::command]
fn retire_rule(id: String) -> Result<ActResult, String> {
    let dir = knowledge_dir()?;
    ops::retire_rule(&dir, &Actor::User, &id, None).map_err(|e| e.to_string())?;
    Ok(done(&dir, None))
}

#[tauri::command]
fn edit_rule(id: String, title: Option<String>, scope_text: Option<String>) -> Result<ActResult, String> {
    let dir = knowledge_dir()?;
    ops::edit_rule(&dir, &Actor::User, &id, title.as_deref(), scope_text.as_deref()).map_err(|e| e.to_string())?;
    Ok(done(&dir, None))
}

/// kind: rule | adopt-one | dismiss
#[tauri::command]
fn resolve_conflict(
    id: String,
    kind: String,
    title: Option<String>,
    domain: Option<String>,
    scope_text: Option<String>,
    adopted: Option<String>,
    note: Option<String>,
) -> Result<ActResult, String> {
    let how = match kind.as_str() {
        "rule" => ops::Resolve::NewRule {
            title: title.unwrap_or_default(),
            domain: domain.unwrap_or_else(|| "other".into()),
            scope_text: scope_text.unwrap_or_default(),
            note,
        },
        "adopt-one" => ops::Resolve::AdoptOne { adopted: adopted.ok_or("채택할 기록이 없음")?, note },
        "dismiss" => ops::Resolve::Dismiss { note },
        _ => return Err(format!("해소 방식 {kind} 없음")),
    };
    let dir = knowledge_dir()?;
    let new_rule = ops::resolve_conflict(&dir, &Actor::User, &id, &how).map_err(|e| e.to_string())?;
    Ok(done(&dir, new_rule))
}

/* ---------- 첫 실행 마법사 · Claude Code 연결 ---------- */

fn home() -> Result<PathBuf, String> {
    home_dir().ok_or_else(|| "홈 폴더를 알 수 없음".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetupInfo {
    home: String,
    /// 프로젝트를 찾을 폴더 후보(바로 아래에 git 저장소가 있는 폴더)
    candidates: Vec<setup::RootCandidate>,
    /// 만들 knowledge 위치
    knowledge: String,
    /// `~/.claude` 가 있나 — Claude Code 를 이 PC에서 쓴 적이 있나
    claude_code: bool,
    /// 앱 옆에 akasha.exe 가 있나(연결 때 복사할 CLI)
    cli_bundled: bool,
}

/// 앱 옆에 함께 배포된 CLI(zip 안의 akasha.exe).
fn bundled_cli() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    let p = me.parent()?.join(if cfg!(windows) { "akasha.exe" } else { "akasha" });
    p.exists().then_some(p)
}

#[tauri::command]
fn setup_suggest() -> Result<SetupInfo, String> {
    let home = home()?;
    Ok(SetupInfo {
        candidates: setup::suggest_roots(&home),
        knowledge: setup::default_knowledge_dir(&home).to_string_lossy().to_string(),
        claude_code: home.join(".claude").is_dir(),
        cli_bundled: bundled_cli().is_some(),
        home: home.to_string_lossy().to_string(),
    })
}

/// 「만들기」: 기본 위치에 knowledge 를 만들고 스캔한 뒤 파일 감시를 시작한다.
#[tauri::command]
fn setup_create(app: tauri::AppHandle, roots: Vec<String>) -> Result<setup::FirstRun, String> {
    let home = home()?;
    let r = setup::first_run(&home, &roots).map_err(|e| e.to_string())?;
    if let Ok(l) = load() {
        watch::start(app, vec![l.knowledge_dir, l.memory_root]);
    }
    Ok(r)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    connected: bool,
    claude_code: bool,
    cli_bundled: bool,
}

#[tauri::command]
fn connection_status() -> Result<Connection, String> {
    let home = home()?;
    Ok(Connection {
        connected: setup::connected(&home),
        claude_code: home.join(".claude").is_dir(),
        cli_bundled: bundled_cli().is_some(),
    })
}

/// 「Claude Code 에 연결」 = `akasha install`(CLI 복사 · RULES.md · 전역 CLAUDE.md 안내 블록, 백업 후).
#[tauri::command]
fn setup_connect() -> Result<setup::Steps, String> {
    let home = home()?;
    let o = setup::InstallOpts { claude_md: None, no_pointer: false, no_copy: false, dry_run: false, cli_source: bundled_cli() };
    setup::install_in(&home, None, &o).map_err(|e| e.to_string())
}

/* ---------- 규칙 옮기기(다른 PC) ---------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportResult {
    path: String,
    rules: usize,
    home_replaced: Vec<String>,
    warnings: Vec<String>,
    skipped_project: usize,
}

/// 「내보내기」: 승인한 전역 규칙을 `~/Downloads/akasha-rules-YYYYMMDD.json` 으로(덮어쓰지 않음).
#[tauri::command]
fn rules_export() -> Result<ExportResult, String> {
    let home = home()?;
    let k = Knowledge::load(&knowledge_dir()?).map_err(|e| e.to_string())?;
    let ex = transfer::export(&k, &home);
    let path = transfer::default_export_path(&home, &akasha_core::time::now_iso());
    transfer::write_file(&path, &ex.file).map_err(|e| e.to_string())?;
    Ok(ExportResult {
        path: path.to_string_lossy().to_string(),
        rules: ex.file.rules.len(),
        home_replaced: ex.home_replaced,
        warnings: ex.warnings,
        skipped_project: ex.skipped_project,
    })
}

/// 가져오기 미리보기(쓰지 않음). content = 사용자가 고른 파일의 내용(파일 선택은 웹 input 으로).
#[tauri::command]
fn rules_import_preview(content: String) -> Result<Vec<transfer::Planned>, String> {
    let f = transfer::parse(&content).map_err(|e| e.to_string())?;
    let k = Knowledge::load(&knowledge_dir()?).map_err(|e| e.to_string())?;
    Ok(transfer::plan(&k, &f))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    items: Vec<transfer::Planned>,
    digest_error: Option<String>,
}

/// 「가져오기」: 사람의 판단 — 추가한 규칙은 곧바로 전역 규칙(연결돼 있으면 RULES.md 도 갱신).
#[tauri::command]
fn rules_import(content: String) -> Result<ImportResult, String> {
    let f = transfer::parse(&content).map_err(|e| e.to_string())?;
    let dir = knowledge_dir()?;
    let items = transfer::import(&dir, &Actor::User, &f).map_err(|e| e.to_string())?;
    Ok(ImportResult { items, digest_error: done(&dir, None).digest_error })
}

#[tauri::command]
fn rate_project(id: String, ui: String, reason: Option<String>) -> Result<ActResult, String> {
    let dir = knowledge_dir()?;
    ops::rate_project(&dir, &Actor::User, &id, &ui, reason.as_deref()).map_err(|e| e.to_string())?;
    Ok(done(&dir, None))
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            // knowledge·메모리 폴더 감시 → 바뀌면 프론트에 알림(설정이 없으면 감시 안 함)
            if let Ok(l) = load() {
                watch::start(app.handle().clone(), vec![l.knowledge_dir, l.memory_root]);
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title("Akasha");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_graph,
            memory_body,
            promote_rule,
            retire_rule,
            edit_rule,
            resolve_conflict,
            rate_project,
            setup_suggest,
            setup_create,
            connection_status,
            setup_connect,
            rules_export,
            rules_import_preview,
            rules_import
        ])
        .run(tauri::generate_context!())
        .expect("Akasha 실행 실패");
}

/// `akasha --selftest`: 창 없이 읽기 경로를 확인하고 요약을 출력. 0 = 정상, 1 = 실패.
pub fn selftest() -> i32 {
    match load() {
        Ok(l) => {
            let s = &l.snapshot;
            println!(
                "selftest ok: 프로젝트 {} · 규칙 {} · 결정 {} · 모범 {} · 충돌 {} · 메모리 {} · 경고 {}",
                s.projects.len(),
                s.rules.len(),
                s.decisions.len(),
                s.exemplars.len(),
                s.conflicts.len(),
                s.memories.len(),
                s.warnings.len()
            );
            match serde_json::to_string(s) {
                Ok(j) => {
                    println!("snapshot {} bytes", j.len());
                    0
                }
                Err(e) => {
                    eprintln!("selftest: 직렬화 실패 {e}");
                    1
                }
            }
        }
        Err(e) => {
            eprintln!("selftest: {e}");
            1
        }
    }
}
