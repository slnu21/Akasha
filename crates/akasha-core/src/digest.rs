//! digest — 사람이 승인한 규칙을 세션이 읽는 파일로 펼친다(ADR 0003).
//!
//! - `RULES.md`(기본 `~/.claude/akasha/RULES.md`): 전역 규칙(status = global) 중 영역 스킬로 빠지지 않는 것.
//! - 영역 스킬(기본 `~/.claude/skills/akasha-<영역>/SKILL.md`): 그 작업일 때만 읽히는 규칙(지금은 UI).
//! - 프로젝트 한정 규칙(status = project)은 펼치지 않는다 — `akasha rules --project . --status project`로 조회.
//!
//! 생성물에는 표식을 넣고, 표식 없는 파일은 덮어쓰거나 지우지 않는다(사람이 만든 파일 보호).
//! 내용은 결정적이다(시각 없음) — 같으면 쓰지 않으므로 바뀐 것만 갱신된다.

use std::path::{Path, PathBuf};

use crate::model::Rule;
use crate::paths;
use crate::store::Knowledge;
use crate::writer::write_atomic;
use crate::{Error, Result};

/// 생성물 표식(첫 몇 줄 안에 있어야 한다).
pub const MARK: &str = "<!-- akasha:generated";
/// RULES.md 권장 상한(줄). 넘으면 경고 — 항상 읽히는 파일이라 길면 토큰세와 희석이 커진다.
pub const LINE_LIMIT: usize = 60;
/// 항상 읽히지 않고 스킬로 빠지는 영역.
pub const SKILL_DOMAINS: &[&str] = &["ui"];
/// RULES.md 안 영역 순서와 이름.
const DOMAINS: &[(&str, &str)] = &[
    ("comm", "소통"),
    ("workflow", "작업 절차"),
    ("git", "git"),
    ("verify", "검증"),
    ("env", "환경"),
    ("data", "데이터"),
    ("ui", "UI"),
    ("other", "기타"),
];
const RATIONALE_MAX: usize = 120;

pub fn domain_label(d: &str) -> &str {
    DOMAINS.iter().find(|(k, _)| *k == d).map(|(_, v)| *v).unwrap_or(d)
}

/// 생성할(또는 지울) 파일 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub path: PathBuf,
    /// None = 지운다(규칙이 0개가 된 영역 스킬)
    pub contents: Option<String>,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub outputs: Vec<Output>,
    pub global: usize,
    pub rules_lines: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub written: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub unchanged: usize,
}

impl Report {
    pub fn changed(&self) -> bool {
        !self.written.is_empty() || !self.removed.is_empty()
    }
}

/// digest 파일 위치(설정 → 기본값).
pub fn locations(k: &Knowledge, home: &Path) -> (PathBuf, PathBuf) {
    let d = k.config().digest.clone().unwrap_or_default();
    let rules = d
        .rules_file
        .map(|s| paths::expand_home(&s, home))
        .unwrap_or_else(|| paths::akasha_home(home).join("RULES.md"));
    let skills = d
        .skill_dir
        .map(|s| paths::expand_home(&s, home))
        .unwrap_or_else(|| home.join(".claude").join("skills"));
    (rules, skills)
}

fn cut(s: &str, max: usize) -> String {
    let s = s.trim().replace(['\r', '\n'], " ");
    if s.chars().count() <= max {
        return s;
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// 규칙 한 줄: `- 제목 — 이유 · 범위 · ID`. 스택 한정이면 앞에 `[스택]`.
pub fn rule_line(r: &Rule) -> String {
    let mut s = String::from("- ");
    if !r.scope.stacks.is_empty() {
        s.push_str(&format!("[{}] ", r.scope.stacks.join("·")));
    }
    s.push_str(r.title.trim());
    if !r.rationale.trim().is_empty() {
        s.push_str(" — ");
        s.push_str(&cut(&r.rationale, RATIONALE_MAX));
    }
    let scope = r.scope.text.trim();
    if !scope.is_empty() {
        s.push_str(&format!(" · 범위: {scope}"));
    }
    s.push_str(&format!(" · `{}`", r.id));
    s
}

fn by_domain<'a>(rules: &[&'a Rule], domain: &str) -> Vec<&'a Rule> {
    let mut v: Vec<&Rule> = rules.iter().copied().filter(|r| r.domain == domain).collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

fn quote(p: &Path) -> String {
    paths::cli_command(p)
}

/// RULES.md 본문.
pub fn render_rules(global: &[&Rule], cli: &Path) -> String {
    let cli = quote(cli);
    let mut out = String::new();
    out.push_str("<!-- akasha:generated — 직접 고치지 마세요. Akasha 앱에서 승인·폐기하면 다시 만들어집니다. -->\n");
    out.push_str("# 이 PC의 공통 규칙 (Akasha)\n\n");
    let always: Vec<&Rule> = global.iter().copied().filter(|r| !SKILL_DOMAINS.contains(&r.domain.as_str())).collect();
    if global.is_empty() {
        out.push_str("아직 사용자가 승인한 공통 규칙이 없다.\n");
    } else {
        out.push_str(&format!(
            "사용자가 승인한 규칙 {}개 — 모든 세션에 적용된다. 사용자의 지금 지시나 저장소 CLAUDE.md 가 더 구체적이면 그쪽을 따른다.\n",
            global.len()
        ));
    }
    for (d, label) in DOMAINS {
        if SKILL_DOMAINS.contains(d) {
            continue;
        }
        let list = by_domain(&always, d);
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!("\n## {label}\n"));
        for r in list {
            out.push_str(&rule_line(r));
            out.push('\n');
        }
    }
    let skills: Vec<(&str, usize)> = SKILL_DOMAINS
        .iter()
        .map(|d| (*d, global.iter().filter(|r| r.domain == *d).count()))
        .filter(|(_, n)| *n > 0)
        .collect();
    if !skills.is_empty() {
        out.push_str("\n## 영역 스킬\n");
        for (d, n) in skills {
            out.push_str(&format!("- {} 작업이면 `akasha-{d}` 스킬을 읽는다 (규칙 {n}개).\n", domain_label(d)));
        }
    }
    out.push_str("\n## 더 보기\n");
    out.push_str(&format!("- 이 저장소에만 적용되는 규칙: `{cli} rules --project . --status project`\n"));
    out.push_str(&format!("- 규칙의 근거·범위: `{cli} rule <ID>` · 다른 프로젝트 위치: `{cli} where <이름>`\n"));
    out.push_str(&format!(
        "- 여러 저장소에 통할 교훈을 발견하면 `{cli} rule propose --help` 로 후보를 올린다 (승인은 사용자가 앱에서).\n"
    ));
    out
}

/// 영역 스킬 본문.
pub fn render_skill(domain: &str, rules: &[&Rule], cli: &Path) -> String {
    let label = domain_label(domain);
    let mut out = format!(
        "---\nname: akasha-{domain}\ndescription: 이 PC에서 사용자가 승인한 {label} 규칙 {n}개. {label} 화면·디자인을 만들거나 고칠 때 읽는다.\n---\n\n",
        n = rules.len()
    );
    out.push_str("<!-- akasha:generated — 직접 고치지 마세요. Akasha 앱에서 승인·폐기하면 다시 만들어집니다. -->\n");
    out.push_str(&format!("# {label} 규칙 (Akasha)\n\n"));
    for r in by_domain(rules, domain) {
        out.push_str(&rule_line(r));
        out.push('\n');
    }
    out.push_str(&format!("\n근거·범위: `{} rule <ID>`\n", quote(cli)));
    out
}

pub fn skill_file(skill_dir: &Path, domain: &str) -> PathBuf {
    skill_dir.join(format!("akasha-{domain}")).join("SKILL.md")
}

/// 교훈 모으기 스킬 이름(`akasha-harvest`). 규칙과 무관한 고정 내용 — 설치돼 있으면 늘 있다.
pub const HARVEST: &str = "harvest";

/// 교훈 모으기 스킬 본문. 세션이 메모리를 훑어 후보만 올리게 한다(승인은 사람이 앱에서).
pub fn render_harvest_skill(cli: &Path) -> String {
    let cli = quote(cli);
    format!(
        "---\n\
name: akasha-harvest\n\
description: 여러 저장소의 Claude Code 자동 메모리에서 겹치거나 엇갈리는 교훈을 찾아 Akasha 규칙 후보·충돌로 올린다. 사용자가 「교훈 모아줘」「harvest」「메모리에서 규칙 후보 뽑아줘」라고 할 때.\n\
---\n\n\
<!-- akasha:generated — 직접 고치지 마세요. akasha digest 가 다시 만듭니다. -->\n\
# 교훈 모으기 (Akasha)\n\n\
**후보만 올린다.** 승격·폐기·충돌 해소는 사용자가 Akasha 앱에서 한다. 승인된 규칙은 다음 세션부터 모든 세션에 그대로 들어가므로, 제목은 범위 밖에서도 참인 문장으로 좁게 쓴다.\n\n\
**대상은 여러 저장소에 걸친 것뿐이다.** 두 곳 이상의 저장소 메모리가 같은 말을 하면(겹침) 규칙 후보로 합치고, 서로 다른 말을 하면(엇갈림) 충돌로 올린다. 한 저장소에만 있는 교훈은 그 저장소 메모리가 그 저장소 세션에 이미 들어가므로 **올리지 않고 그대로 둔다** — 저장소 이름·식별자·화면 같은 그 저장소 고유의 사실도 마찬가지.\n\n\
## 순서\n\n\
1. 대상: `{cli} memory list --unused --json` — 아직 어떤 규칙(폐기 포함)·모범 사례·충돌의 근거도 아닌 메모리. 주 대상은 `kind` 가 feedback·user 인 것. project·reference 는 행동 지침이 들어 있을 때만.\n\
2. 기존 규칙: `{cli} rules --all --json`.\n\
3. 본문: 고른 메모리마다 `{cli} memory show <ref>`.\n\
4. 묶기: 같은 행동 지침을 말하는 메모리끼리 한 묶음. 프로젝트 사실·진행 기록·접속 정보는 규칙이 아니므로 뺀다. 저장소는 참조의 `mem:<폴더>/` 부분으로 센다.\n\
5. 올리기 (모두 `--by harvest`):\n\
   - 기존 규칙과 같은 말이면 근거만 더한다(다른 저장소에서 같은 말이 나온 겹침): `{cli} rule evidence <ID> --evidence <ref> --by harvest`. 폐기된 규칙이면 더하지 말고 보고만.\n\
   - 기존 규칙·다른 저장소 메모리와 서로 다른 말을 하면 충돌로: `{cli} conflict open --help`.\n\
   - 새 묶음은 **근거 저장소가 두 곳 이상일 때만** 한 JSON 파일(배열)에 담아 `{cli} rule propose --file <파일> --by harvest`. 항목: `domain`(ui·verify·env·git·workflow·comm·data·other) · `title`(명령형 한 줄) · `scope`(사람이 읽는 범위) · `why`(근거가 된 사건) · `evidence`(묶음의 메모리 참조 전부) · 따르는 프로젝트 `applies`.\n\
   - 근거가 한 저장소뿐인 묶음은 올리지 않는다.\n\
6. 보고: 올린 후보를 근거 저장소 수가 많은 순으로(제목 · 저장소 수 · ID), 기존 규칙에 더한 근거, 연 충돌, 한 저장소뿐이라 둔 메모리 수. 한 저장소 근거지만 이 PC 전체에 해당할 것 같은 교훈(예: 셸·인코딩)은 올리지 말고 제목만 따로 적어 사용자 판단을 받는다. 끝에 「Akasha 앱의 결정 대기에서 승격·폐기」를 안내한다.\n\n\
## 주의\n\n\
- 같은 제목이 이미 있으면 propose 가 기존 ID 를 알려 준다 — 그때는 evidence 로.\n\
- 한글이 든 인자는 파일로 넘긴다(`--file`, UTF-8).\n\
- 메모리 파일은 읽기만 한다 — 고치거나 지우지 않는다.\n"
    )
}

/// 무엇을 쓰고 지울지 계산한다(디스크는 읽기만).
pub fn plan(k: &Knowledge, home: &Path) -> Plan {
    let cli = paths::installed_cli(home);
    let (rules_file, skill_dir) = locations(k, home);
    let global: Vec<&Rule> = k.rules.iter().filter(|r| r.status == "global").collect();
    let rules_md = render_rules(&global, &cli);
    let mut plan = Plan { global: global.len(), rules_lines: rules_md.lines().count(), ..Default::default() };
    if plan.rules_lines > LINE_LIMIT {
        plan.warnings.push(format!(
            "RULES.md 가 {}줄 — 권장 {LINE_LIMIT}줄을 넘었습니다. 규칙을 합치거나 프로젝트 한정으로 내리세요.",
            plan.rules_lines
        ));
    }
    plan.outputs.push(Output { path: rules_file, contents: Some(rules_md) });
    for d in SKILL_DOMAINS {
        let list: Vec<&Rule> = global.iter().copied().filter(|r| r.domain == *d).collect();
        let path = skill_file(&skill_dir, d);
        let contents = (!list.is_empty()).then(|| render_skill(d, &list, &cli));
        plan.outputs.push(Output { path, contents });
    }
    plan.outputs.push(Output { path: skill_file(&skill_dir, HARVEST), contents: Some(render_harvest_skill(&cli)) });
    plan
}

/// 표식이 있는 생성물인가(없는 파일은 false).
pub fn is_generated(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .map(|s| s.lines().take(8).any(|l| l.contains(MARK)))
        .unwrap_or(false)
}

/// 계획을 디스크에 반영. 표식 없는 기존 파일은 건드리지 않고 오류.
pub fn apply(plan: &Plan) -> Result<Report> {
    let mut rep = Report::default();
    for o in &plan.outputs {
        let exists = o.path.exists();
        if exists && !is_generated(&o.path) {
            return Err(Error::Usage(format!(
                "{} 는 Akasha 가 만든 파일이 아닙니다(표식 없음) — 덮어쓰지 않습니다. 옮기거나 지운 뒤 다시 실행하세요.",
                o.path.display()
            )));
        }
        match &o.contents {
            Some(c) => {
                if exists && std::fs::read_to_string(&o.path).ok().as_deref() == Some(c.as_str()) {
                    rep.unchanged += 1;
                } else {
                    write_atomic(&o.path, c)?;
                    rep.written.push(o.path.clone());
                }
            }
            None if exists => {
                std::fs::remove_file(&o.path).map_err(|e| Error::Io(o.path.clone(), e))?;
                if let Some(dir) = o.path.parent() {
                    let _ = std::fs::remove_dir(dir); // 비었을 때만 지워진다
                }
                rep.removed.push(o.path.clone());
            }
            None => {}
        }
    }
    Ok(rep)
}

/// 디스크 내용이 계획과 다른 파일(오래된 digest) 목록.
pub fn stale(plan: &Plan) -> Vec<PathBuf> {
    plan.outputs
        .iter()
        .filter(|o| {
            let now = std::fs::read_to_string(&o.path).ok();
            match &o.contents {
                Some(c) => now.as_deref() != Some(c.as_str()),
                None => now.is_some() && is_generated(&o.path),
            }
        })
        .map(|o| o.path.clone())
        .collect()
}

/// 설치된 경우(RULES.md 가 있는 경우)에만 다시 만든다 — 앱의 판단 직후 호출. 설치 전이면 Ok(None).
pub fn refresh_if_installed(knowledge_dir: &Path, home: &Path) -> Result<Option<Report>> {
    let k = Knowledge::load(knowledge_dir)?;
    let (rules_file, _) = locations(&k, home);
    if !rules_file.exists() {
        return Ok(None);
    }
    apply(&plan(&k, home)).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Scope, Stamp};

    fn rule(id: &str, domain: &str, title: &str, stacks: &[&str]) -> Rule {
        Rule {
            id: id.into(),
            title: title.into(),
            body: None,
            domain: domain.into(),
            status: "global".into(),
            scope: Scope { text: "모든 세션".into(), projects: vec![], stacks: stacks.iter().map(|s| s.to_string()).collect() },
            rationale: "이유".into(),
            evidence: vec![],
            applies_to: vec![],
            weak_at: vec![],
            exemplars: vec![],
            supersedes: vec![],
            created: Stamp { by: "user".into(), at: "2026-11-28T00:00:00Z".into() },
            approved: None,
            updated: None,
        }
    }

    #[test]
    fn line_has_title_reason_scope_id_and_stack_tag() {
        let r = rule("R-ENV-001", "env", "PowerShell 우선", &["tauri", "wpf"]);
        assert_eq!(rule_line(&r), "- [tauri·wpf] PowerShell 우선 — 이유 · 범위: 모든 세션 · `R-ENV-001`");
    }

    #[test]
    fn long_reason_is_cut_on_char_boundary() {
        let mut r = rule("R-COM-001", "comm", "한국어", &[]);
        r.rationale = "가".repeat(300);
        let line = rule_line(&r);
        assert!(line.contains('…'));
        assert!(line.chars().filter(|c| *c == '가').count() == RATIONALE_MAX - 1);
    }

    #[test]
    fn rules_md_groups_by_domain_and_sends_ui_to_skill() {
        let a = rule("R-GIT-001", "git", "커밋 확인 후 머지", &[]);
        let b = rule("R-COM-001", "comm", "한국어로", &[]);
        let c = rule("R-UI-001", "ui", "기본형 금지", &[]);
        let md = render_rules(&[&a, &b, &c], Path::new(r"C:\h\akasha.exe"));
        assert!(md.starts_with(MARK));
        let com = md.find("## 소통").unwrap();
        let git = md.find("## git").unwrap();
        assert!(com < git, "영역 순서 고정");
        assert!(!md.contains("기본형 금지"), "UI 규칙은 RULES.md 에 펼치지 않음");
        assert!(md.contains("`akasha-ui` 스킬을 읽는다 (규칙 1개)"));
        assert!(md.contains("`C:/h/akasha.exe rules --project . --status project`"));
        assert!(md.contains("규칙 3개"));
    }

    #[test]
    fn empty_rules_md_says_so() {
        let md = render_rules(&[], Path::new("akasha"));
        assert!(md.contains("아직 사용자가 승인한 공통 규칙이 없다"));
        assert!(!md.contains("## 영역 스킬"));
    }

    #[test]
    fn skill_has_frontmatter_and_mark() {
        let c = rule("R-UI-001", "ui", "기본형 금지", &[]);
        let s = render_skill("ui", &[&c], Path::new("akasha"));
        assert!(s.starts_with("---\nname: akasha-ui\ndescription: "));
        assert!(s.lines().take(8).any(|l| l.contains(MARK)));
        assert!(s.contains("기본형 금지"));
    }

    #[test]
    fn harvest_skill_is_marked_and_uses_cli_path() {
        let s = render_harvest_skill(Path::new(r"C:\h\.claude\akasha\bin\akasha.exe"));
        assert!(s.starts_with("---\nname: akasha-harvest\ndescription: "));
        assert!(s.lines().take(8).any(|l| l.contains(MARK)), "표식이 있어야 digest·uninstall 이 관리한다");
        assert!(s.contains("`C:/h/.claude/akasha/bin/akasha.exe memory list --unused --json`"));
        assert!(s.contains("rule propose --file <파일> --by harvest"));
        assert!(!s.contains("promote"), "스킬은 승격하지 않는다");
    }

    #[test]
    fn harvest_skill_only_takes_cross_repo_lessons() {
        let s = render_harvest_skill(Path::new(r"C:\h\.claude\akasha\bin\akasha.exe"));
        assert!(s.contains("**근거 저장소가 두 곳 이상일 때만**"), "새 후보는 여러 저장소 근거가 있을 때만");
        assert!(s.contains("근거가 한 저장소뿐인 묶음은 올리지 않는다"));
        assert!(s.contains("conflict open"), "엇갈림은 충돌로");
        assert!(!s.contains("한 저장소에만 해당하면 `projects`"), "한 저장소 한정 후보를 만들라는 옛 안내가 없어야 한다");
    }
}
