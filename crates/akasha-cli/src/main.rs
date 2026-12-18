//! akasha — 에이전트용 CLI. 얕은 `--help` 트리 + 검색, 기본은 짧은 사람용 텍스트, `--json`은 기계용.
//! 승격·해소·평가 명령은 없다(ADR 0005) — 그 판단은 앱에서.

mod render;
mod write;

use akasha_core::setup;

use std::path::PathBuf;
use std::process::ExitCode;

use akasha_core::memory::{self, Memory};
use akasha_core::paths::{self, home_dir};
use akasha_core::query::{self, RuleFilter};
use akasha_core::store::{Knowledge, Warning};
use akasha_core::{doctor, scan, Error, Result};
use clap::{Parser, Subcommand};

const ABOUT: &str = "akasha — 이 PC의 프로젝트 지도·공통 규칙·결정·충돌 기록 (읽기 + 후보 제안)";

const AFTER_HELP: &str = "\
조회
  where <이름>           프로젝트 위치·스택·최근 커밋·적용 규칙 수
  rules                  적용되는 규칙 목록 (--domain ui --project deck --status global)
  rule <ID>              규칙 상세 (범위·근거·모범 사례)
  memory find <말>       모든 폴더의 자동 메모리 검색 (폴더별 분산 무관)
  memory show <mem:…>    메모리 본문 · memory list 참조 목록
  memory list --unused   아직 어떤 규칙의 근거도 아닌 메모리 (교훈 모으기 — akasha-harvest 스킬)
  search <말>            전체 검색 (규칙·프로젝트·결정·모범·충돌·메모리)
  conflict list          열린 충돌

제안 (사람이 앱에서 승인·해소)
  rule propose …         규칙 후보 등록 (같은 제목이면 기존 ID 안내)
  rule evidence <ID> …   기존 규칙에 근거·적용 프로젝트·반례 추가
  conflict open …        엇갈린 기록 묶음 등록
  conflict propose <ID>  해소안 작성
  (제안 명령 공통 --by <꼬리표> → 기록에 agent:<꼬리표>, 기본은 환경 변수 AKASHA_AGENT)

관리
  scan [--dry-run]       프로젝트 다시 스캔 (scan 블록만 갱신)
  doctor                 스키마 위반·깨진 참조·사라진 경로 점검
  init <폴더>            knowledge 저장소 만들기
  digest [--dry-run]     승인된 규칙 → RULES.md·영역 스킬 다시 만들기
  export <파일>          승인한 전역 규칙을 파일로 (새 PC 앱에서 가져오기)
  install / uninstall   다른 폴더 세션에 연결(CLI 복사·digest·전역 CLAUDE.md 안내) / 해제

knowledge 위치: --knowledge > 환경 변수 AKASHA_KNOWLEDGE > ~/.claude/akasha/knowledge-path
종료 코드: 0 성공 · 1 일반 오류 · 2 사용법 · 3 스키마 위반 · 4 권한 없음 · 5 잠금 시간 초과
자세히: akasha <명령> --help";

#[derive(Parser)]
#[command(name = "akasha", version, about = ABOUT, after_help = AFTER_HELP)]
struct Cli {
    /// knowledge 폴더 (기본: AKASHA_KNOWLEDGE 또는 위치 파일)
    #[arg(long, global = true, value_name = "폴더")]
    knowledge: Option<PathBuf>,
    /// 기계용 JSON 출력
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 프로젝트 위치·스택·git·적용 규칙 수
    Where {
        /// 프로젝트 이름·ID·별칭·폴더 이름(부분 일치 가능)
        name: String,
    },
    /// 적용되는 규칙 목록 (기본: 폐기 제외)
    Rules {
        /// 영역: ui · verify · env · git · workflow · comm · data · other
        #[arg(long)]
        domain: Option<String>,
        /// 이 프로젝트에 적용되는 것만 (이름·ID)
        #[arg(long)]
        project: Option<String>,
        /// 상태: global · project · candidate · retired
        #[arg(long)]
        status: Option<String>,
        /// 폐기된 규칙도 포함
        #[arg(long)]
        all: bool,
    },
    /// 규칙 상세 (akasha rule <ID>) · 후보 제안 · 근거 추가
    Rule(RuleArgs),
    /// 충돌: 목록 · 열기 · 해소안 작성 (해소는 사람이 앱에서)
    #[command(subcommand)]
    Conflict(ConflictCmd),
    /// 자동 메모리 (읽기 전용)
    #[command(subcommand)]
    Memory(MemCmd),
    /// 전체 검색
    Search {
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        #[arg(long, default_value_t = 15)]
        limit: usize,
    },
    /// 프로젝트 다시 스캔 — scan 블록만 갱신, 평가·메모는 건드리지 않음
    Scan {
        /// 쓰지 않고 무엇이 바뀔지만 보기
        #[arg(long)]
        dry_run: bool,
    },
    /// 스키마 위반·깨진 참조·사라진 경로 점검 (문제 있으면 종료 코드 3)
    Doctor,
    /// knowledge 저장소 만들기 (akasha.json + 폴더) 와 위치 파일 기록
    Init {
        /// 만들 knowledge 폴더
        dir: PathBuf,
        /// 프로젝트를 찾을 폴더(여러 번 지정 가능)
        #[arg(long = "scan-root", required = true, value_name = "폴더")]
        scan_roots: Vec<String>,
        /// 제외할 폴더 이름 (기본: .worktrees .venvs)
        #[arg(long = "exclude", value_name = "이름")]
        exclude: Vec<String>,
    },
    /// 승인한 전역 규칙을 파일 하나로 내보내기 — 새 PC의 앱에서 가져온다
    #[command(after_help = "담는 것: 영역·제목·세부 지침·범위 문구·스택·이유 (근거 메모리·프로젝트 연결·후보·충돌은 빼고, 글 속 이 PC 홈 경로는 ~ 로)\n가져오기: 새 PC 앱의 「규칙 목록 → 가져오기」 또는 첫 실행 마법사 (가져오기는 사람만 — ADR 0005)")]
    Export {
        /// 쓸 파일 (- 이면 표준 출력)
        file: PathBuf,
    },
    /// 승인된 규칙으로 RULES.md·영역 스킬 다시 만들기 (앱에서 판단하면 자동)
    Digest {
        /// 쓰지 않고 바뀔 파일만 보기
        #[arg(long)]
        dry_run: bool,
    },
    /// 다른 폴더의 세션에 규칙이 닿게 연결: CLI 복사 + digest + 전역 CLAUDE.md 안내 블록(백업 후)
    #[command(after_help = "바뀌는 것: ~/.claude/akasha/bin/akasha.exe · ~/.claude/akasha/RULES.md · ~/.claude/skills/akasha-ui/ · akasha-harvest/\n         · ~/.claude/CLAUDE.md 의 <!-- akasha:begin/end --> 블록(그 밖은 그대로, 원본은 ~/.claude/akasha/backup/)\n되돌리기: akasha uninstall")]
    Install {
        /// 안내 블록을 넣을 CLAUDE.md (기본: ~/.claude/CLAUDE.md)
        #[arg(long, value_name = "파일")]
        claude_md: Option<PathBuf>,
        /// CLAUDE.md 는 건드리지 않기
        #[arg(long)]
        no_pointer: bool,
        /// CLI 를 복사하지 않기
        #[arg(long)]
        no_copy: bool,
        /// 쓰지 않고 할 일만 보기
        #[arg(long)]
        dry_run: bool,
    },
    /// 연결 해제: CLAUDE.md 안내 블록과 digest 생성물 지우기 (knowledge 는 그대로)
    Uninstall {
        #[arg(long, value_name = "파일")]
        claude_md: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true)]
struct RuleArgs {
    /// 규칙 ID (예: R-UI-001)
    id: Option<String>,
    #[command(subcommand)]
    cmd: Option<RuleCmd>,
}

/// 제안 명령 공통: 누가 제안했는지(에이전트 꼬리표). 기본은 환경 변수 AKASHA_AGENT, 없으면 agent.
#[derive(clap::Args, Clone)]
struct By {
    /// 에이전트 꼬리표 (예: 세션·프로젝트 이름) → 기록에 agent:<꼬리표>
    #[arg(long, value_name = "꼬리표")]
    by: Option<String>,
}

#[derive(Subcommand)]
enum RuleCmd {
    /// 규칙 후보 등록 (같은 제목이 있으면 등록 대신 기존 ID 안내)
    #[command(after_help = "예: akasha rule propose --domain ui --title \"한 시야에 입력을 너무 많이 넣지 않는다\" \\\n      --scope \"설정·폼 화면\" --why \"결정 피로\" --evidence mem:Workspace-claude/xxx --applies spendlens\n여러 개: akasha rule propose --file rules.json  (객체 또는 배열: domain·title·scope·why·stacks·projects·applies·evidence·body)")]
    Propose {
        /// 영역: ui · verify · env · git · workflow · comm · data · other
        #[arg(long, required_unless_present = "file")]
        domain: Option<String>,
        /// 한 줄 규칙 문장(명령형)
        #[arg(long, required_unless_present = "file")]
        title: Option<String>,
        /// 사람이 읽는 범위 (예: 데스크톱 도구 UI)
        #[arg(long, required_unless_present = "file")]
        scope: Option<String>,
        /// 왜 — 근거가 된 사건·판단
        #[arg(long, required_unless_present = "file")]
        why: Option<String>,
        /// 범위를 이 스택으로 (여러 번)
        #[arg(long = "stack")]
        stacks: Vec<String>,
        /// 범위를 이 프로젝트로 한정 (여러 번)
        #[arg(long = "project")]
        projects: Vec<String>,
        /// 이 규칙을 따르는 프로젝트 (여러 번)
        #[arg(long)]
        applies: Vec<String>,
        /// 근거: mem:<폴더>/<이름> 또는 ID, `참조=메모` 형식 가능 (여러 번)
        #[arg(long)]
        evidence: Vec<String>,
        /// 세부 지침(마크다운)
        #[arg(long)]
        body: Option<String>,
        /// JSON 파일로 한꺼번에
        #[arg(long, value_name = "파일", conflicts_with_all = ["domain", "title", "scope", "why"])]
        file: Option<PathBuf>,
        #[command(flatten)]
        by: By,
    },
    /// 기존 규칙에 근거·적용 프로젝트·반례 추가
    Evidence {
        /// 규칙 ID
        id: String,
        /// 근거 참조(`참조=메모` 가능, 여러 번)
        #[arg(long)]
        evidence: Vec<String>,
        /// 이 규칙을 따르는 프로젝트 (여러 번)
        #[arg(long)]
        applies: Vec<String>,
        /// 반례 — 이 규칙이 지켜지지 않는 프로젝트 (여러 번)
        #[arg(long)]
        weak: Vec<String>,
        #[command(flatten)]
        by: By,
    },
}

#[derive(Subcommand)]
enum ConflictCmd {
    /// 열린 충돌 목록
    List,
    /// 충돌 열기: 같은 상황에 엇갈린 권고를 하는 기록 묶음
    #[command(after_help = "예: akasha conflict open --topic \"소스 편집에 heredoc 을 써도 되는가\" \\\n      --member \"mem:Workspace-claude-md-reader/x=대량 치환은 스크립트로\" --member \"mem:Workspace-claude-todo-md/y=Edit 도구가 먼저\"")]
    Open {
        /// 무엇에 대한 충돌인가(질문 형태 권장)
        #[arg(long, required_unless_present = "file")]
        topic: Option<String>,
        /// `참조=주장` (둘 이상)
        #[arg(long = "member")]
        members: Vec<String>,
        /// 해소안 초안(선택)
        #[arg(long)]
        proposal: Option<String>,
        /// JSON 파일(객체 또는 배열: topic·members[{ref,claim}]·proposal·scope)
        #[arg(long, value_name = "파일", conflicts_with_all = ["topic", "members"])]
        file: Option<PathBuf>,
        #[command(flatten)]
        by: By,
    },
    /// 열린 충돌에 해소안 쓰기 (사람이 앱에서 고쳐 쓰고 고른다)
    Propose {
        /// 충돌 ID (예: C-01)
        id: String,
        #[arg(long)]
        text: String,
        /// 해소안이 적용될 범위
        #[arg(long)]
        scope: Option<String>,
        #[command(flatten)]
        by: By,
    },
}

#[derive(Subcommand)]
enum MemCmd {
    /// 메모리 목록(폴더별) — 참조 형식 확인용 · --unused 면 교훈 모으기 대상
    #[command(after_help = "교훈 모으기: akasha memory list --unused --kind feedback --json\n  → 아직 어떤 규칙(폐기 포함)·모범 사례·충돌의 근거도 아닌 메모리만")]
    List {
        /// 이 폴더 키만 (부분 일치)
        #[arg(long)]
        folder: Option<String>,
        /// 아직 어디에도 근거로 쓰이지 않은 메모리만
        #[arg(long)]
        unused: bool,
        /// 이 종류만: user · feedback · project · reference (여러 번)
        #[arg(long = "kind", value_name = "종류")]
        kinds: Vec<String>,
    },
    /// 모든 폴더의 메모리 검색 (이름·설명·본문)
    Find {
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// 메모리 본문 보기
    Show {
        /// mem:<폴더 키>/<이름>
        reference: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("akasha: {e}");
            ExitCode::from(e.exit_code() as u8)
        }
    }
}

struct Ctx {
    knowledge: Knowledge,
    memories: Vec<Memory>,
    mem_warnings: Vec<Warning>,
}

fn open(explicit: Option<&std::path::Path>, with_memory: bool) -> Result<Ctx> {
    let dir = paths::resolve_knowledge(explicit)?;
    let knowledge = Knowledge::load(&dir)?;
    let (memories, mem_warnings) = if with_memory {
        let home = home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
        let root = paths::expand_home(&knowledge.config().memory_root, &home);
        memory::load_all(&root, &home)
    } else {
        (vec![], vec![])
    };
    Ok(Ctx { knowledge, memories, mem_warnings })
}

fn run(cli: Cli) -> Result<u8> {
    let kdir = cli.knowledge.as_deref();
    let json = cli.json;
    match cli.cmd {
        Cmd::Where { name } => {
            let c = open(kdir, true)?;
            let found = c.knowledge.find_projects(&name);
            match found.len() {
                0 => Err(Error::NotFound(format!("프로젝트 「{name}」 (akasha search {name} 로 넓게 찾기)"))),
                1 => {
                    render::project(&c.knowledge, &c.memories, found[0], json);
                    Ok(0)
                }
                _ => {
                    render::project_list(&found, json);
                    Ok(0)
                }
            }
        }
        Cmd::Rules { domain, project, status, all } => {
            let c = open(kdir, false)?;
            let proj = match &project {
                Some(q) if q == "." => {
                    let cwd = std::env::current_dir().map_err(|e| Error::Io(PathBuf::from("."), e))?;
                    match c.knowledge.project_containing(&cwd.to_string_lossy()) {
                        Some(p) => Some(p),
                        None => {
                            // 등록 안 된 폴더 — 범위 없는 전역 규칙만 해당하므로 프로젝트 한정 규칙은 없다.
                            render::message(
                                &format!("{} 는 등록된 프로젝트가 아닙니다 — 이 폴더에만 적용되는 규칙 없음 (akasha scan 으로 등록)", cwd.display()),
                                json,
                                serde_json::json!({ "project": null, "rules": [] }),
                            );
                            return Ok(0);
                        }
                    }
                }
                Some(q) => {
                    let found = c.knowledge.find_projects(q);
                    if found.len() != 1 {
                        return Err(Error::Usage(format!(
                            "--project 「{q}」에 맞는 프로젝트가 {}개 — 정확한 이름·ID를 쓰세요",
                            found.len()
                        )));
                    }
                    Some(found[0])
                }
                None => None,
            };
            let f = RuleFilter {
                domain: domain.as_deref(),
                status: status.as_deref(),
                project: proj,
                include_retired: all,
            };
            render::rules(&query::filter_rules(&c.knowledge.rules, &f), json);
            Ok(0)
        }
        Cmd::Rule(RuleArgs { id: Some(id), cmd: None }) => {
            let c = open(kdir, true)?;
            let r = c
                .knowledge
                .rule(&id)
                .ok_or_else(|| Error::NotFound(format!("규칙 {id} (akasha rules 로 목록 보기)")))?;
            render::rule(&c.knowledge, &c.memories, r, json);
            Ok(0)
        }
        Cmd::Rule(RuleArgs { cmd: Some(cmd), .. }) => {
            let c = open(kdir, true)?;
            let dir = c.knowledge.dir.clone();
            match cmd {
                RuleCmd::Propose { domain, title, scope, why, stacks, projects, applies, evidence, body, file, by } => {
                    let actor = write::agent(&by.by)?;
                    let drafts = match file {
                        Some(f) => write::rule_drafts_from_file(&f)?,
                        None => vec![akasha_core::ops::RuleDraft {
                            domain: domain.unwrap_or_default(),
                            title: title.unwrap_or_default(),
                            scope_text: scope.unwrap_or_default(),
                            rationale: why.unwrap_or_default(),
                            stacks,
                            projects,
                            applies,
                            evidence: evidence.iter().map(|e| write::split_note(e)).collect(),
                            body,
                        }],
                    };
                    let mut results = Vec::new();
                    for d in &drafts {
                        results.push((d.title.clone(), akasha_core::ops::propose_rule(&dir, &actor, &c.memories, d)?));
                    }
                    render::proposed(&results, "규칙", json);
                    Ok(0)
                }
                RuleCmd::Evidence { id, evidence, applies, weak, by } => {
                    let actor = write::agent(&by.by)?;
                    let ev: Vec<_> = evidence.iter().map(|e| write::split_note(e)).collect();
                    let n = akasha_core::ops::add_evidence(&dir, &actor, &c.memories, &id, &ev, &applies, &weak)?;
                    render::message(&format!("{id}: {n}건 추가{}", if n == 0 { " (이미 모두 있음)" } else { "" }), json, serde_json::json!({ "id": id, "added": n }));
                    Ok(0)
                }
            }
        }
        Cmd::Rule(RuleArgs { id: None, cmd: None }) => Err(Error::Usage("akasha rule <ID> 또는 akasha rule propose … (akasha rule --help)".into())),
        Cmd::Conflict(cmd) => {
            let c = open(kdir, true)?;
            let dir = c.knowledge.dir.clone();
            match cmd {
                ConflictCmd::List => {
                    render::conflicts(&c.knowledge, json);
                    Ok(0)
                }
                ConflictCmd::Open { topic, members, proposal, file, by } => {
                    let actor = write::agent(&by.by)?;
                    let drafts = match file {
                        Some(f) => write::conflict_drafts_from_file(&f)?,
                        None => vec![write::ConflictDraft {
                            topic: topic.unwrap_or_default(),
                            members: members.iter().map(|m| write::split_claim(m)).collect::<Result<_>>()?,
                            proposal,
                            scope: None,
                        }],
                    };
                    let mut results = Vec::new();
                    for d in &drafts {
                        let out = akasha_core::ops::open_conflict(&dir, &actor, &c.memories, &d.topic, &d.members)?;
                        if let (akasha_core::ops::Proposed::Created(id), Some(p)) = (&out, &d.proposal) {
                            akasha_core::ops::propose_resolution(&dir, &actor, id, p, d.scope.as_deref())?;
                        }
                        results.push((d.topic.clone(), out));
                    }
                    render::proposed(&results, "충돌", json);
                    Ok(0)
                }
                ConflictCmd::Propose { id, text, scope, by } => {
                    let actor = write::agent(&by.by)?;
                    akasha_core::ops::propose_resolution(&dir, &actor, &id, &text, scope.as_deref())?;
                    render::message(&format!("{id}: 해소안 기록 · 앱 결정 대기에서 사람이 고릅니다"), json, serde_json::json!({ "id": id }));
                    Ok(0)
                }
            }
        }
        Cmd::Memory(MemCmd::List { folder, unused, kinds }) => {
            let c = open(kdir, true)?;
            let base: Vec<&Memory> = if unused {
                query::unused_memories(&c.memories, &query::cited_refs(&c.knowledge), &kinds)
            } else {
                c.memories.iter().filter(|m| kinds.is_empty() || m.kind.as_ref().is_some_and(|k| kinds.contains(k))).collect()
            };
            let list: Vec<&Memory> = base
                .into_iter()
                .filter(|m| folder.as_deref().is_none_or(|f| m.short.to_lowercase().contains(&f.to_lowercase())))
                .collect();
            render::memory_list(&list, json);
            Ok(0)
        }
        Cmd::Memory(MemCmd::Find { query, limit }) => {
            let c = open(kdir, true)?;
            let q = query.join(" ");
            render::memories(&memory::search(&c.memories, &q, limit), json);
            Ok(0)
        }
        Cmd::Memory(MemCmd::Show { reference }) => {
            let c = open(kdir, true)?;
            let m = memory::find_ref(&c.memories, &reference)
                .ok_or_else(|| Error::NotFound(format!("메모리 {reference} (akasha memory find <말>)")))?;
            render::memory_body(m, json);
            Ok(0)
        }
        Cmd::Search { query, limit } => {
            let c = open(kdir, true)?;
            let q = query.join(" ");
            render::hits(&query::search(&c.knowledge, &c.memories, &q, limit), json);
            Ok(0)
        }
        Cmd::Scan { dry_run } => {
            let dir = paths::resolve_knowledge(kdir)?;
            let report = scan::run(&dir, dry_run)?;
            render::scan_report(&report, dry_run, json);
            Ok(0)
        }
        Cmd::Doctor => {
            let c = open(kdir, true)?;
            let mut findings = doctor::check(&c.knowledge, &c.memories);
            findings.extend(c.mem_warnings.iter().map(|w| doctor::Finding {
                level: doctor::Level::Warn,
                target: w.target.clone(),
                message: w.message.clone(),
            }));
            // digest 가 설치돼 있는데 승인 상태와 어긋나면 알려 준다(앱 밖에서 knowledge 가 바뀐 경우 등).
            if let Some(home) = home_dir() {
                let (rules_file, _) = akasha_core::digest::locations(&c.knowledge, &home);
                if rules_file.exists() {
                    let plan = akasha_core::digest::plan(&c.knowledge, &home);
                    for p in akasha_core::digest::stale(&plan) {
                        findings.push(doctor::Finding {
                            level: doctor::Level::Warn,
                            target: p.display().to_string(),
                            message: "digest 가 승인 상태와 다름 — akasha digest 로 다시 만드세요".into(),
                        });
                    }
                    findings.extend(plan.warnings.into_iter().map(|w| doctor::Finding {
                        level: doctor::Level::Warn,
                        target: rules_file.display().to_string(),
                        message: w,
                    }));
                }
            }
            render::findings(&findings, json);
            Ok(if findings.iter().any(|f| f.level == doctor::Level::Error) { 3 } else { 0 })
        }
        Cmd::Init { dir, scan_roots, exclude } => {
            let home = home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
            let made = akasha_core::store::init(&dir, &scan_roots, &exclude, &home)?;
            render::init(&dir, &made, json);
            Ok(0)
        }
        Cmd::Export { file } => {
            let c = open(kdir, false)?;
            let home = home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
            let ex = akasha_core::transfer::export(&c.knowledge, &home);
            if file.as_os_str() == "-" {
                println!("{}", serde_json::to_string_pretty(&ex.file).expect("직렬화"));
                for w in &ex.warnings {
                    eprintln!("경고: {w}");
                }
            } else {
                akasha_core::transfer::write_file(&file, &ex.file)?;
                render::exported(&file, &ex, json);
            }
            Ok(0)
        }
        Cmd::Digest { dry_run } => {
            render::steps(&setup::digest_cmd(kdir, dry_run)?, json);
            Ok(0)
        }
        Cmd::Install { claude_md, no_pointer, no_copy, dry_run } => {
            let cli_source = std::env::current_exe().ok();
            let o = setup::InstallOpts { claude_md, no_pointer, no_copy, dry_run, cli_source };
            render::steps(&setup::install(kdir, &o)?, json);
            Ok(0)
        }
        Cmd::Uninstall { claude_md, dry_run } => {
            render::steps(&setup::uninstall(kdir, claude_md, dry_run)?, json);
            Ok(0)
        }
    }
}
