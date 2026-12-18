//! 경로 계산: knowledge 위치 찾기, Claude Code 메모리 폴더 키.

use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// knowledge 위치를 알려 주는 환경 변수.
pub const ENV_KNOWLEDGE: &str = "AKASHA_KNOWLEDGE";

/// Akasha 가 `~` 로 볼 폴더를 바꾸는 환경 변수(테스트용). USERPROFILE 을 바꾸면 WebView2 가 뜨지 않아서 따로 둔다.
pub const ENV_USER_HOME: &str = "AKASHA_USER_HOME";

/// 우선순위: AKASHA_USER_HOME > USERPROFILE > HOME (빈 값은 없는 것으로).
pub fn home_dir() -> Option<PathBuf> {
    pick_home(|k| std::env::var_os(k))
}

fn pick_home(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    [ENV_USER_HOME, "USERPROFILE", "HOME"]
        .into_iter()
        .filter_map(var)
        .find(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// `~/.claude/akasha` — 위치 파일·digest·설치된 CLI·백업이 모이는 곳.
pub fn akasha_home(home: &Path) -> PathBuf {
    home.join(".claude").join("akasha")
}

/// `~/.claude/akasha/knowledge-path` — `akasha init`이 knowledge 경로를 한 줄로 적어 두는 곳.
pub fn locator_file(home: &Path) -> PathBuf {
    akasha_home(home).join("knowledge-path")
}

/// `akasha install`이 CLI를 복사해 두는 곳. digest·CLAUDE.md 안내는 이 절대 경로를 가리킨다(PATH 불필요).
pub fn installed_cli(home: &Path) -> PathBuf {
    akasha_home(home).join("bin").join(if cfg!(windows) { "akasha.exe" } else { "akasha" })
}

/// 세션이 그대로 복사해 실행할 CLI 명령 머리. PowerShell 은 `"경로" 인자`를 문자열 식으로 읽어 실패하고,
/// Git Bash 는 따옴표 없는 `\`를 먹는다 → 슬래시로 바꾸고 따옴표 없이(두 셸 모두 실행됨).
/// 경로에 공백이 있을 때만 따옴표(Bash 기준 — PowerShell 은 앞에 `&` 필요).
pub fn cli_command(cli: &Path) -> String {
    let s = cli.to_string_lossy().replace('\\', "/");
    if s.contains(' ') {
        format!("\"{s}\"")
    } else {
        s
    }
}

/// 전역(사용자) CLAUDE.md — 모든 세션이 읽는 곳.
pub fn global_claude_md(home: &Path) -> PathBuf {
    home.join(".claude").join("CLAUDE.md")
}

/// `~` 또는 `~/...`로 시작하면 홈으로 펼친다.
pub fn expand_home(s: &str, home: &Path) -> PathBuf {
    if s == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        return home.join(rest);
    }
    PathBuf::from(s)
}

/// 우선순위: 명시 인자 > 환경 변수 > 위치 파일.
pub fn resolve_knowledge(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    if let Some(v) = std::env::var_os(ENV_KNOWLEDGE) {
        if !v.is_empty() {
            return Ok(PathBuf::from(v));
        }
    }
    let home = home_dir().ok_or_else(|| Error::NotConfigured("홈 폴더를 알 수 없음".into()))?;
    let loc = locator_file(&home);
    match std::fs::read_to_string(&loc) {
        Ok(s) if !s.trim().is_empty() => Ok(expand_home(s.trim(), &home)),
        _ => Err(Error::NotConfigured(format!(
            "knowledge 위치를 모릅니다. `akasha init <폴더> --scan-root <폴더>`로 만들거나 \
             --knowledge / {ENV_KNOWLEDGE} 로 지정하세요 (위치 파일: {})",
            loc.display()
        ))),
    }
}

/// Claude Code가 세션 폴더를 `~/.claude/projects/<키>`로 바꾸는 규칙: 영숫자가 아닌 글자는 모두 `-`.
/// 예: `C:\Users\me\Documents\Workspace\claude` → `C--Users-me-Documents-Workspace-claude`
pub fn folder_key(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// 참조(`mem:<키>/<이름>`)에 쓰는 짧은 키: 홈(+`Documents`) 접두를 뗀다.
/// 예: `C--Users-me-Documents-Workspace-claude` → `Workspace-claude`
pub fn short_folder_key(full: &str, home: &Path) -> String {
    let home_key = folder_key(&home.to_string_lossy());
    for prefix in [format!("{home_key}-Documents-"), format!("{home_key}-")] {
        if let Some(rest) = full.strip_prefix(&prefix) {
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    full.to_string()
}

/// 경로 비교용 정규화(Windows: 대소문자·구분자 무시, 끝 구분자 제거).
pub fn normalize_for_compare(p: &str) -> String {
    p.trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_key_matches_claude_code() {
        assert_eq!(
            folder_key(r"C:\Users\me\Documents\Workspace\claude"),
            "C--Users-me-Documents-Workspace-claude"
        );
        assert_eq!(
            folder_key(r"C:\Users\me\Documents\Workspace\.worktrees\Tilebound\develop-x"),
            "C--Users-me-Documents-Workspace--worktrees-Tilebound-develop-x"
        );
        // 한글도 영숫자가 아니므로 `-` (D : / 작 업 / → 다섯 개)
        assert_eq!(folder_key("D:/작업/a b"), "D-----a-b");
    }

    #[test]
    fn short_key_strips_home_and_documents() {
        let home = Path::new(r"C:\Users\me");
        assert_eq!(
            short_folder_key("C--Users-me-Documents-Workspace-claude", home),
            "Workspace-claude"
        );
        assert_eq!(short_folder_key("C--Users-me-Desktop-x", home), "Desktop-x");
        assert_eq!(short_folder_key("D--other", home), "D--other");
        // 홈 그 자체는 비지 않게 원래 키 유지
        assert_eq!(short_folder_key("C--Users-me-", home), "C--Users-me-");
    }

    #[test]
    fn user_home_override_wins() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| std::ffi::OsString::from(v))
        };
        let both = env(&[("AKASHA_USER_HOME", r"C:\fake"), ("USERPROFILE", r"C:\Users\me")]);
        assert_eq!(pick_home(both), Some(PathBuf::from(r"C:\fake")));
        let empty = env(&[("AKASHA_USER_HOME", ""), ("USERPROFILE", r"C:\Users\me")]);
        assert_eq!(pick_home(empty), Some(PathBuf::from(r"C:\Users\me")), "빈 값은 없는 것으로");
        assert_eq!(pick_home(env(&[("HOME", "/home/me")])), Some(PathBuf::from("/home/me")));
        assert_eq!(pick_home(env(&[])), None);
    }

    #[test]
    fn expand_home_variants() {
        let home = Path::new(r"C:\Users\me");
        assert_eq!(expand_home("~", home), PathBuf::from(r"C:\Users\me"));
        assert_eq!(expand_home("~/a", home), home.join("a"));
        assert_eq!(expand_home(r"D:\k", home), PathBuf::from(r"D:\k"));
    }

    #[test]
    fn normalize_compare() {
        assert_eq!(normalize_for_compare(r"C:\A\B\"), normalize_for_compare("c:/a/b"));
    }

    #[test]
    fn cli_command_runs_in_powershell_and_bash() {
        // 따옴표로 감싼 경로는 PowerShell 에서 문자열 식이 되어 실행되지 않는다(실측).
        assert_eq!(cli_command(Path::new(r"C:\Users\me\.claude\akasha\bin\akasha.exe")), "C:/Users/me/.claude/akasha/bin/akasha.exe");
        assert_eq!(cli_command(Path::new(r"C:\Users\Kim Lee\akasha.exe")), "\"C:/Users/Kim Lee/akasha.exe\"");
    }
}
