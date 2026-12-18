//! Claude Code 자동 메모리 색인 — **읽기 전용**(ADR 0004).
//! `<memoryRoot>/<폴더 키>/memory/*.md` (MEMORY.md 색인 파일 제외). 참조 형식 `mem:<짧은 키>/<이름>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::paths::short_folder_key;
use crate::store::Warning;
use crate::text::{score, terms};
use crate::time::{iso_date, system_time_secs};

#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    /// `~/.claude/projects` 아래 폴더 이름 그대로
    pub folder: String,
    /// 참조용 짧은 키(홈·Documents 접두 제거)
    pub short: String,
    /// 파일 이름(확장자 제외)
    pub name: String,
    pub description: Option<String>,
    /// user | feedback | project | reference (프론트매터 `metadata.type` 또는 `type`)
    pub kind: Option<String>,
    pub path: PathBuf,
    /// 프론트매터를 뺀 본문
    pub body: String,
    /// 파일 수정일 YYYY-MM-DD
    pub modified: Option<String>,
}

impl Memory {
    pub fn reference(&self) -> String {
        format!("mem:{}/{}", self.short, self.name)
    }
}

/// 아주 작은 YAML 프론트매터 파서: `key: value`와 한 단계 들여쓴 하위 키(`parent.key`)만.
/// 반환: (키→값, 본문).
pub fn parse_frontmatter(text: &str) -> (BTreeMap<String, String>, &str) {
    let mut map = BTreeMap::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text.strip_prefix("---").and_then(|r| r.strip_prefix('\n').or_else(|| r.strip_prefix("\r\n"))) else {
        return (map, text);
    };
    let mut offset = 0;
    let mut parent: Option<String> = None;
    let mut end = None;
    for line in rest.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        if content == "---" {
            end = Some(offset + line.len());
            break;
        }
        offset += line.len();
        if content.trim().is_empty() || content.trim_start().starts_with('#') {
            continue;
        }
        let indented = content.starts_with(' ') || content.starts_with('\t');
        let Some((k, v)) = content.trim().split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if indented {
            if let Some(p) = &parent {
                map.insert(format!("{p}.{k}"), unquote(v));
            }
        } else if v.is_empty() {
            parent = Some(k.to_string());
        } else {
            parent = None;
            map.insert(k.to_string(), unquote(v));
        }
    }
    match end {
        Some(e) => (map, &rest[e..]),
        None => (BTreeMap::new(), text), // 닫는 --- 가 없으면 프론트매터 아님
    }
}

fn unquote(v: &str) -> String {
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        let inner = &v[1..v.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some(o) => out.push(o),
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        v[1..v.len() - 1].replace("''", "'")
    } else {
        v.to_string()
    }
}

/// 메모리 파일 하나를 해석(파일 시스템과 무관한 순수 부분).
pub fn parse_memory(folder: &str, short: &str, name: &str, path: PathBuf, text: &str) -> Memory {
    let (fm, body) = parse_frontmatter(text);
    Memory {
        folder: folder.to_string(),
        short: short.to_string(),
        name: name.to_string(),
        description: fm.get("description").cloned(),
        kind: fm.get("metadata.type").or_else(|| fm.get("type")).cloned(),
        path,
        body: body.trim_start_matches(['\r', '\n']).to_string(),
        modified: None,
    }
}

/// 메모리 루트 전체를 읽는다. 못 읽는 파일은 경고.
pub fn load_all(root: &Path, home: &Path) -> (Vec<Memory>, Vec<Warning>) {
    let mut mems = Vec::new();
    let mut warns = Vec::new();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("memory").is_dir())
        .collect();
    folders.sort();
    for dir in folders {
        let folder = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let short = short_folder_key(&folder, home);
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("memory"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .filter(|p| p.file_name().is_some_and(|n| n != "MEMORY.md"))
            .collect();
        files.sort();
        for path in files {
            let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let mut m = parse_memory(&folder, &short, &name, path.clone(), &text);
                    m.modified = std::fs::metadata(&path)
                        .and_then(|md| md.modified())
                        .ok()
                        .and_then(system_time_secs)
                        .map(iso_date);
                    mems.push(m);
                }
                Err(e) => warns.push(Warning {
                    target: path.display().to_string(),
                    message: format!("메모리 읽기 실패: {e}"),
                }),
            }
        }
    }
    (mems, warns)
}

/// `mem:<키>/<이름>` 참조 → 메모리. 키는 짧은 키·원래 폴더 이름 둘 다 받는다.
pub fn find_ref<'a>(mems: &'a [Memory], reference: &str) -> Option<&'a Memory> {
    let (key, name) = reference.strip_prefix("mem:")?.split_once('/')?;
    mems.iter()
        .find(|m| m.name == name && (m.short == key || m.folder == key))
}

/// 검색(이름 5 · 설명 3 · 본문 1, 모든 낱말 포함). 점수 내림차순, 같으면 최근 수정 먼저.
pub fn search<'a>(mems: &'a [Memory], query: &str, limit: usize) -> Vec<(&'a Memory, u32)> {
    let t = terms(query);
    let mut hits: Vec<(&Memory, u32)> = mems
        .iter()
        .map(|m| {
            let s = score(
                &t,
                &[
                    (&m.name, 5),
                    (m.description.as_deref().unwrap_or(""), 3),
                    (&m.short, 2),
                    (&m.body, 1),
                ],
            );
            (m, s)
        })
        .filter(|(_, s)| *s > 0)
        .collect();
    hits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.modified.cmp(&a.0.modified)));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\nname: always-korean\ndescription: \"진행 보고도 \\\"한국어\\\"로\"\nmetadata:\n  node_type: memory\n  type: feedback\n---\n\n본문 첫 줄\n**Why:** 이유\n";

    #[test]
    fn frontmatter_nested_and_quoted() {
        let (fm, body) = parse_frontmatter(SAMPLE);
        assert_eq!(fm["name"], "always-korean");
        assert_eq!(fm["description"], "진행 보고도 \"한국어\"로");
        assert_eq!(fm["metadata.type"], "feedback");
        assert!(body.contains("본문 첫 줄"));
    }

    #[test]
    fn frontmatter_absent_or_unclosed() {
        let (fm, body) = parse_frontmatter("그냥 본문");
        assert!(fm.is_empty());
        assert_eq!(body, "그냥 본문");
        let (fm, _) = parse_frontmatter("---\nname: x\n본문만 있고 닫힘 없음");
        assert!(fm.is_empty());
    }

    #[test]
    fn frontmatter_crlf_and_bom() {
        let text = "\u{feff}---\r\nname: a\r\ntype: user\r\n---\r\nbody\r\n";
        let (fm, body) = parse_frontmatter(text);
        assert_eq!(fm["type"], "user");
        assert_eq!(body.trim(), "body");
    }

    fn mem(short: &str, name: &str, desc: &str, body: &str, modified: &str) -> Memory {
        let mut m = parse_memory(
            &format!("C--Users-me-Documents-{short}"),
            short,
            name,
            PathBuf::new(),
            &format!("---\nname: {name}\ndescription: {desc}\ntype: project\n---\n{body}"),
        );
        m.modified = Some(modified.into());
        m
    }

    #[test]
    fn parse_memory_fields() {
        let m = parse_memory("F", "S", "always-korean", PathBuf::new(), SAMPLE);
        assert_eq!(m.kind.as_deref(), Some("feedback"));
        assert_eq!(m.reference(), "mem:S/always-korean");
        assert!(m.body.starts_with("본문 첫 줄"));
    }

    #[test]
    fn find_ref_accepts_short_and_full_keys() {
        let mems = vec![mem("Workspace-claude", "a", "d", "b", "2026-01-01")];
        assert!(find_ref(&mems, "mem:Workspace-claude/a").is_some());
        assert!(find_ref(&mems, "mem:C--Users-me-Documents-Workspace-claude/a").is_some());
        assert!(find_ref(&mems, "mem:Workspace-claude/zz").is_none());
        assert!(find_ref(&mems, "Workspace-claude/a").is_none());
    }

    #[test]
    fn search_ranks_name_over_body_then_recency() {
        let mems = vec![
            mem("W", "notes", "기타", "powershell 이야기", "2026-11-01"),
            mem("W", "powershell-utf8-bom", "BOM 함정", "", "2026-10-01"),
            mem("W", "old", "powershell 설명", "", "2026-01-01"),
            mem("W", "new", "powershell 설명", "", "2026-11-20"),
        ];
        let names: Vec<&str> = search(&mems, "PowerShell", 10).iter().map(|(m, _)| m.name.as_str()).collect();
        assert_eq!(names, vec!["powershell-utf8-bom", "new", "old", "notes"]);
        assert_eq!(search(&mems, "powershell", 2).len(), 2);
        assert!(search(&mems, "없는말", 10).is_empty());
    }
}
