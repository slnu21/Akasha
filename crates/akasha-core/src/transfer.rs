//! 규칙 옮기기 — PC를 옮길 때 「승인한 전역 규칙」만 파일 하나로 가져간다.
//!
//! - 내보내기(읽기 전용, CLI·앱): 전역 규칙의 영역·제목·세부 지침·범위 문구·스택·이유만 담는다.
//!   근거(mem: 참조)·프로젝트 연결·후보·충돌은 그 PC에서만 뜻이 있어 빼고,
//!   글 속의 이 PC 홈 경로는 `~` 로 바꾼다(다른 절대 경로는 경고로만 알린다).
//! - 가져오기(사람만, 앱): 같은 제목이 있으면 건너뛰고, ID 가 겹치면 그 영역의 새 ID 를 준다.
//!   가져온 규칙은 이 PC의 사용자가 승인한 전역 규칙이 된다(ADR 0005).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::ids::{domain_prefix, next_rule_id};
use crate::ops::title_key;
use crate::policy::{self, Actor, Op};
use crate::schema::Kind;
use crate::store::Knowledge;
use crate::time::now_iso;
use crate::writer::{append_event, to_pretty, write_atomic, write_entity, StoreLock};
use crate::{Error, Result};

pub const FORMAT: &str = "akasha-rules";
pub const VERSION: u32 = 1;
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// 내보낸 파일 한 개.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RulesFile {
    pub format: String,
    pub version: u32,
    pub exported: String,
    pub rules: Vec<PortableRule>,
}

/// 옮길 수 있는 규칙: 이 PC에만 뜻이 있는 것(근거·프로젝트·승인 기록)은 뺐다.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PortableRule {
    /// 원래 PC의 ID — 새 PC에서 비어 있으면 그대로 쓴다
    pub id: String,
    pub domain: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub scope: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stacks: Vec<String>,
    pub rationale: String,
}

/// 내보내기 결과.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub file: RulesFile,
    /// 홈 경로를 `~` 로 바꾼 규칙
    pub home_replaced: Vec<String>,
    /// 다른 절대 경로가 남은 규칙 — 새 PC에서 맞는지 확인 필요
    pub warnings: Vec<String>,
    /// 옮기지 않은 프로젝트 한정 규칙 수(그 PC의 프로젝트에 묶여 있음)
    pub skipped_project: usize,
}

/// 승인한 전역 규칙을 옮길 수 있는 형태로.
pub fn export(k: &Knowledge, home: &Path) -> Exported {
    let mut rules: Vec<_> = k.rules.iter().filter(|r| r.status == "global").collect();
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    let home_s = home.to_string_lossy();
    let mut home_replaced = Vec::new();
    let mut warnings = Vec::new();
    let mut out = Vec::new();
    for r in rules {
        let mut changed = false;
        let mut fix = |s: &str| {
            let (t, n) = replace_home(s, &home_s);
            changed |= n > 0;
            t
        };
        let p = PortableRule {
            id: r.id.clone(),
            domain: r.domain.clone(),
            title: fix(&r.title),
            body: r.body.as_deref().map(&mut fix),
            scope: fix(&r.scope.text),
            stacks: r.scope.stacks.clone(),
            rationale: fix(&r.rationale),
        };
        if changed {
            home_replaced.push(r.id.clone());
        }
        let texts = [Some(p.title.as_str()), p.body.as_deref(), Some(p.scope.as_str()), Some(p.rationale.as_str())];
        let paths: Vec<String> = texts.into_iter().flatten().flat_map(absolute_paths).collect();
        if !paths.is_empty() {
            warnings.push(format!("{}: 절대 경로가 남아 있음 ({}) — 새 PC에서도 맞는지 확인", r.id, paths.join(", ")));
        }
        out.push(p);
    }
    Exported {
        file: RulesFile { format: FORMAT.into(), version: VERSION, exported: now_iso(), rules: out },
        home_replaced,
        warnings,
        skipped_project: k.rules.iter().filter(|r| r.status == "project").count(),
    }
}

/// 파일로 쓴다(사람이 읽기 좋은 JSON).
pub fn write_file(path: &Path, f: &RulesFile) -> Result<()> {
    let v = serde_json::to_value(f).expect("RulesFile 직렬화");
    write_atomic(path, &to_pretty(&v))
}

/// 앱의 내보내기 위치: `~/Downloads`(없으면 홈)의 `akasha-rules-YYYYMMDD.json`, 있으면 `-2`, `-3` …
pub fn default_export_path(home: &Path, date: &str) -> PathBuf {
    let downloads = home.join("Downloads");
    let dir = if downloads.is_dir() { downloads } else { home.to_path_buf() };
    let stamp: String = date.chars().filter(char::is_ascii_digit).take(8).collect();
    let base = format!("akasha-rules-{stamp}");
    let mut p = dir.join(format!("{base}.json"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{base}-{n}.json"));
        n += 1;
    }
    p
}

/// 홈 경로(구분자 `\`·`/`, 대소문자 무시)를 `~` 로. 경로 조각 중간(`…\me2`)은 바꾸지 않는다.
pub fn replace_home(text: &str, home: &str) -> (String, usize) {
    let home = home.trim_end_matches(['\\', '/']);
    if home.len() < 3 {
        return (text.to_string(), 0);
    }
    let variants = [home.replace('/', "\\"), home.replace('\\', "/")];
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut n = 0;
    let mut i = 0;
    while i < text.len() {
        let hit = variants.iter().find(|v| {
            let end = i + v.len();
            end <= bytes.len()
                && text.is_char_boundary(end)
                && bytes[i..end].eq_ignore_ascii_case(v.as_bytes())
                && text[end..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || "-_.".contains(c)))
        });
        match hit {
            Some(v) => {
                out.push('~');
                i += v.len();
                n += 1;
            }
            None => {
                let c = text[i..].chars().next().expect("문자 경계");
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    (out, n)
}

/// 글 속의 절대 경로(`C:\…`, `D:/…`, `\\서버\…`) — 경고용.
pub fn absolute_paths(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let drive = i + 2 < chars.len()
            && chars[i].is_ascii_alphabetic()
            && chars[i + 1] == ':'
            && matches!(chars[i + 2], '\\' | '/')
            && (i == 0 || !chars[i - 1].is_alphanumeric());
        let unc = i + 2 < chars.len()
            && chars[i] == '\\'
            && chars[i + 1] == '\\'
            && chars[i + 2].is_alphanumeric()
            && (i == 0 || chars[i - 1].is_whitespace());
        if drive || unc {
            let end = (i..chars.len())
                .find(|&j| chars[j].is_whitespace() || "`'\"()<>,;".contains(chars[j]))
                .unwrap_or(chars.len());
            found.push(chars[i..end].iter().collect());
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

/// 가져오기 파일 읽기: 형식·버전·필수 칸 확인.
pub fn parse(content: &str) -> Result<RulesFile> {
    let content = content.trim_start_matches('\u{feff}');
    let v: Value = serde_json::from_str(content).map_err(|e| Error::Usage(format!("규칙 파일이 JSON 이 아님: {e}")))?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(Error::Usage("Akasha 규칙 내보내기 파일이 아님 (format: akasha-rules)".into()));
    }
    let f: RulesFile = serde_json::from_value(v).map_err(|e| Error::Usage(format!("규칙 파일 형식 오류: {e}")))?;
    if f.version > VERSION {
        return Err(Error::Usage(format!("더 새 버전({})의 파일 — Akasha 를 업데이트한 뒤 가져오세요", f.version)));
    }
    Ok(f)
}

/// 규칙 하나를 어떻게 할지.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Action {
    /// 새 ID 로(원래 ID 가 비어 있으면 그대로) 전역 규칙 추가
    #[serde(rename_all = "camelCase")]
    Add { id: String, renamed: bool },
    /// 추가하지 않음
    #[serde(rename_all = "camelCase")]
    Skip { reason: String, existing: Option<String> },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Planned {
    pub from: String,
    pub title: String,
    pub domain: String,
    #[serde(flatten)]
    pub action: Action,
}

/// 무엇을 추가하고 건너뛸지(쓰지 않음). 같은 제목: 이 PC에 있으면(폐기 포함) 건너뜀 — 폐기는 이 PC의 판단이라 되살리지 않는다.
pub fn plan(k: &Knowledge, f: &RulesFile) -> Vec<Planned> {
    let mut taken: Vec<String> = k.rules.iter().map(|r| r.id.clone()).collect();
    let mut seen_titles: Vec<String> = Vec::new();
    f.rules
        .iter()
        .map(|r| {
            let key = title_key(&r.title);
            let existing = k.rules.iter().find(|e| title_key(&e.title) == key);
            let action = if domain_prefix(&r.domain).is_none() {
                Action::Skip { reason: format!("알 수 없는 영역 {}", r.domain), existing: None }
            } else if r.title.trim().chars().count() < 4 || r.scope.trim().chars().count() < 2 || r.rationale.trim().chars().count() < 2 {
                Action::Skip { reason: "제목·범위·이유가 너무 짧음".into(), existing: None }
            } else if let Some(e) = existing {
                let reason = if e.status == "retired" { "이 PC에서 폐기한 규칙과 같은 제목" } else { "같은 제목이 이미 있음" };
                Action::Skip { reason: reason.into(), existing: Some(e.id.clone()) }
            } else if seen_titles.contains(&key) {
                Action::Skip { reason: "파일 안에서 같은 제목이 반복됨".into(), existing: None }
            } else {
                seen_titles.push(key);
                let prefix = domain_prefix(&r.domain).expect("영역 확인됨");
                let keep = is_rule_id_of(&r.id, prefix) && !taken.contains(&r.id);
                let id = if keep {
                    r.id.clone()
                } else {
                    next_rule_id(taken.iter().map(String::as_str), &r.domain).expect("영역 확인됨")
                };
                taken.push(id.clone());
                Action::Add { renamed: id != r.id, id }
            };
            Planned { from: r.id.clone(), title: r.title.clone(), domain: r.domain.clone(), action }
        })
        .collect()
}

/// 그 영역의 규칙 ID 형식(`R-<접두>-NNN`, 스키마 ruleId 와 같음)인가.
fn is_rule_id_of(id: &str, prefix: &str) -> bool {
    id.strip_prefix("R-")
        .and_then(|s| s.strip_prefix(prefix))
        .and_then(|s| s.strip_prefix('-'))
        .is_some_and(|n| n.len() == 3 && n.chars().all(|c| c.is_ascii_digit()))
}

/// 가져오기(사람만). 잠금 안에서 다시 계획을 세우고 추가할 것만 쓴다. 반환: 실제로 한 일.
pub fn import(dir: &Path, actor: &Actor, f: &RulesFile) -> Result<Vec<Planned>> {
    policy::check(actor, Op::ImportRules)?;
    let _lock = StoreLock::acquire(dir, LOCK_WAIT)?;
    let k = Knowledge::load(dir)?;
    let planned = plan(&k, f);
    let at = now_iso();
    for (p, r) in planned.iter().zip(&f.rules) {
        let Action::Add { id, .. } = &p.action else { continue };
        let mut scope = Map::new();
        scope.insert("text".into(), r.scope.trim().into());
        if !r.stacks.is_empty() {
            scope.insert("stacks".into(), json!(r.stacks));
        }
        let mut rule = Map::new();
        rule.insert("id".into(), id.clone().into());
        rule.insert("type".into(), "rule".into());
        rule.insert("title".into(), r.title.trim().into());
        if let Some(b) = r.body.as_deref().filter(|b| !b.trim().is_empty()) {
            rule.insert("body".into(), b.into());
        }
        rule.insert("domain".into(), r.domain.clone().into());
        rule.insert("status".into(), "global".into());
        rule.insert("scope".into(), Value::Object(scope));
        rule.insert("rationale".into(), r.rationale.trim().into());
        rule.insert("created".into(), json!({ "by": actor.to_string(), "at": at }));
        rule.insert("approved".into(), json!({ "by": actor.to_string(), "at": at }));
        let path = dir.join("rules").join(format!("{id}.json"));
        write_entity(&path, Kind::Rule, &Value::Object(rule))?;
        let summary: String = format!("가져옴: {}", r.title).chars().take(200).collect();
        append_event(
            dir,
            &json!({ "ts": at, "actor": actor.to_string(), "op": "create", "target": id, "summary": summary,
                     "data": { "via": "import", "from": r.id, "exported": f.exported } }),
        )?;
    }
    Ok(planned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_becomes_tilde_with_either_separator_and_any_case() {
        let home = r"C:\Users\me";
        let (t, n) = replace_home(r"설치본 C:\Users\me\.claude\akasha\bin · c:/users/ME/Docs 끝", home);
        assert_eq!(t, r"설치본 ~\.claude\akasha\bin · ~/Docs 끝");
        assert_eq!(n, 2);
    }

    #[test]
    fn home_prefix_of_another_folder_is_left_alone() {
        let (t, n) = replace_home(r"C:\Users\me2\x 와 C:\Users\me", r"C:\Users\me\");
        assert_eq!(t, r"C:\Users\me2\x 와 ~");
        assert_eq!(n, 1);
    }

    #[test]
    fn finds_absolute_paths_but_not_urls_or_tilde() {
        let s = r"D:\dev\tool 과 `E:/x/y` 그리고 \\nas\share 는 경로, https://a.b/c 와 ~/x 와 a:b 는 아님";
        assert_eq!(absolute_paths(s), vec![r"D:\dev\tool", "E:/x/y", r"\\nas\share"]);
    }

    #[test]
    fn export_file_name_is_dated_and_never_overwrites() {
        let tmp = std::env::temp_dir().join(format!("akasha-xfer-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("Downloads")).unwrap();
        let p1 = default_export_path(&tmp, "2026-12-18T01:02:03Z");
        assert_eq!(p1, tmp.join("Downloads").join("akasha-rules-20261218.json"));
        std::fs::write(&p1, "{}").unwrap();
        assert_eq!(default_export_path(&tmp, "2026-12-18"), tmp.join("Downloads").join("akasha-rules-20261218-2.json"));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn rule_id_must_match_domain_and_three_digits() {
        assert!(is_rule_id_of("R-GIT-001", "GIT"));
        assert!(!is_rule_id_of("R-GIT-001", "UI"));
        assert!(!is_rule_id_of("R-GIT-1", "GIT"));
        assert!(!is_rule_id_of("R-GIT-0001", "GIT"));
        assert!(!is_rule_id_of("X-GIT-001", "GIT"));
    }

    #[test]
    fn parse_rejects_other_files_and_newer_versions() {
        assert!(parse("{\"a\":1}").is_err());
        assert!(parse("not json").is_err());
        let newer = r#"{"format":"akasha-rules","version":99,"exported":"x","rules":[]}"#;
        assert!(parse(newer).unwrap_err().to_string().contains("업데이트"));
        let ok = "\u{feff}{\"format\":\"akasha-rules\",\"version\":1,\"exported\":\"x\",\"rules\":[]}";
        assert_eq!(parse(ok).unwrap().rules.len(), 0);
    }
}
