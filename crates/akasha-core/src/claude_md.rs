//! 전역 CLAUDE.md 의 Akasha 안내 블록(ADR 0003 「포인터 한 줄」).
//!
//! 블록은 표식 두 줄 사이에만 쓴다 — 그 밖의 사람 글은 한 글자도 바꾸지 않는다.
//! 넣기·빼기는 멱등이고, 원래 줄끝(CRLF/LF)을 따른다.

use std::path::Path;

pub const BEGIN: &str = "<!-- akasha:begin -->";
pub const END: &str = "<!-- akasha:end -->";

/// RULES.md 를 `@` 임포트로 부를 경로. 홈 아래면 `~/…`(M4 2차에서 검증한 형식),
/// 아니면 슬래시로 바꾼 절대 경로. 공백이 있으면 임포트가 끊기므로 None.
pub fn import_path(rules_file: &Path, home: &Path) -> Option<String> {
    let s = match rules_file.strip_prefix(home) {
        Ok(rel) => format!("~/{}", rel.to_string_lossy().replace('\\', "/")),
        Err(_) => rules_file.to_string_lossy().replace('\\', "/"),
    };
    (!s.chars().any(char::is_whitespace)).then_some(s)
}

/// 안내 블록(LF). 기본은 `@` 임포트(ADR 0003 선택지 5) — Claude Code 가 CLAUDE.md 를
/// 불러올 때 RULES.md 내용을 함께 펼친다. 임포트할 수 없는 경로(공백)면 「읽어라」 문장으로 대신한다.
/// CLI 는 절대 경로 — PATH 를 고치지 않아도 된다.
pub fn block(rules_file: &Path, cli: &Path, home: &Path) -> String {
    let project = format!(
        "- 이 저장소에만 적용되는 규칙은 `{} rules --project . --status project` 로 확인한다.\n",
        crate::paths::cli_command(cli)
    );
    match import_path(rules_file, home) {
        Some(p) => format!(
            "{BEGIN}\n## 공통 규칙 (Akasha)\n\
             - 사용자가 승인한 이 PC의 공통 규칙(여러 저장소의 메모리에서 모은 것) — 바로 아래에 불러온다.\n\
             {project}\n@{p}\n{END}\n"
        ),
        None => format!(
            "{BEGIN}\n## 공통 규칙 (Akasha)\n\
             - 작업을 시작하면 `{}` 를 읽는다 — 사용자가 승인한 이 PC의 공통 규칙(여러 저장소의 메모리에서 모은 것).\n\
             {project}{END}\n",
            rules_file.display()
        ),
    }
}

fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// (블록 시작 바이트, 끝 표식 줄 끝 바이트)
fn span(text: &str) -> Option<(usize, usize)> {
    let b = text.find(BEGIN)?;
    let e_rel = text[b..].find(END)?;
    let mut e = b + e_rel + END.len();
    if text[e..].starts_with("\r\n") {
        e += 2;
    } else if text[e..].starts_with('\n') {
        e += 1;
    }
    Some((b, e))
}

pub fn has_block(text: &str) -> bool {
    span(text).is_some()
}

/// 블록을 넣거나(없으면 끝에, 빈 줄 하나 띄고) 바꾼다.
pub fn upsert(text: &str, block_lf: &str) -> String {
    let nl = eol(text);
    let block = block_lf.replace('\n', nl);
    match span(text) {
        Some((b, e)) => format!("{}{}{}", &text[..b], block, &text[e..]),
        None => {
            let mut out = text.to_string();
            if !out.is_empty() {
                if !out.ends_with('\n') {
                    out.push_str(nl);
                }
                out.push_str(nl);
            }
            out.push_str(&block);
            out
        }
    }
}

/// 블록을 뺀다. 넣을 때 붙인 앞 빈 줄도 함께. 블록이 없으면 None.
pub fn remove(text: &str) -> Option<String> {
    let (mut b, e) = span(text)?;
    let head = &text[..b];
    for sep in ["\r\n\r\n", "\n\n"] {
        if head.ends_with(sep) {
            b -= sep.len() / 2;
            break;
        }
    }
    Some(format!("{}{}", &text[..b], &text[e..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blk() -> String {
        block(
            Path::new(r"C:\h\.claude\akasha\RULES.md"),
            Path::new(r"C:\h\.claude\akasha\bin\akasha.exe"),
            Path::new(r"C:\h"),
        )
    }

    #[test]
    fn block_imports_rules_under_home() {
        let b = blk();
        assert!(b.starts_with(BEGIN) && b.trim_end().ends_with(END));
        // 임포트 줄은 백틱 밖, 줄 머리에 홀로 — 백틱 안이면 Claude Code 가 펼치지 않는다.
        assert!(b.contains("\n\n@~/.claude/akasha/RULES.md\n<!-- akasha:end -->"));
        assert!(!b.contains("를 읽는다"));
        assert!(b.contains("`C:/h/.claude/akasha/bin/akasha.exe rules --project . --status project`"));
    }

    #[test]
    fn import_path_forms() {
        let home = Path::new(r"C:\Users\me");
        assert_eq!(import_path(Path::new(r"C:\Users\me\.claude\akasha\RULES.md"), home).as_deref(), Some("~/.claude/akasha/RULES.md"));
        assert_eq!(import_path(Path::new(r"D:\k\RULES.md"), home).as_deref(), Some("D:/k/RULES.md"));
        // 홈 아래면 홈 이름의 공백은 상관없다
        let spaced = Path::new(r"C:\Users\John Doe");
        assert_eq!(import_path(Path::new(r"C:\Users\John Doe\.claude\akasha\RULES.md"), spaced).as_deref(), Some("~/.claude/akasha/RULES.md"));
        assert_eq!(import_path(Path::new(r"D:\my rules\RULES.md"), home), None);
    }

    #[test]
    fn block_falls_back_to_read_pointer_when_path_has_space() {
        let b = block(Path::new(r"D:\my rules\RULES.md"), Path::new(r"C:\h\akasha.exe"), Path::new(r"C:\h"));
        assert!(b.contains(r"`D:\my rules\RULES.md` 를 읽는다"));
        assert!(!b.lines().any(|l| l.starts_with('@')));
    }

    #[test]
    fn upsert_switches_old_read_pointer_to_import() {
        let old = format!("앞\n\n{BEGIN}\n## 공통 규칙 (Akasha)\n- 작업을 시작하면 `C:\\h\\.claude\\akasha\\RULES.md` 를 읽는다.\n{END}\n");
        let out = upsert(&old, &blk());
        assert!(out.contains("@~/.claude/akasha/RULES.md"));
        assert!(!out.contains("를 읽는다"));
        assert_eq!(out.matches(BEGIN).count(), 1);
    }

    #[test]
    fn upsert_appends_once_and_is_idempotent() {
        let src = "# 계정 규약\n\n- 한국어\n";
        let once = upsert(src, &blk());
        assert!(once.starts_with(src));
        assert!(once.contains("- 한국어\n\n<!-- akasha:begin -->"));
        assert_eq!(upsert(&once, &blk()), once);
        assert_eq!(once.matches(BEGIN).count(), 1);
    }

    #[test]
    fn upsert_replaces_in_place_keeping_surroundings() {
        let src = format!("앞\n\n{BEGIN}\n옛 내용\n{END}\n뒤\n");
        let out = upsert(&src, &blk());
        assert!(out.starts_with("앞\n\n<!-- akasha:begin -->\n## 공통 규칙"));
        assert!(out.ends_with(&format!("{END}\n뒤\n")));
        assert!(!out.contains("옛 내용"));
    }

    #[test]
    fn crlf_file_stays_crlf() {
        let src = "# 규약\r\n- 한국어\r\n";
        let out = upsert(src, &blk());
        assert!(!out.replace("\r\n", "").contains('\n'), "LF 단독 줄끝이 섞이면 안 됨");
        assert_eq!(remove(&out).unwrap(), src);
    }

    #[test]
    fn remove_restores_original_and_none_when_absent() {
        let src = "# 계정 규약\n\n- 한국어\n";
        assert_eq!(remove(&upsert(src, &blk())).unwrap(), src);
        assert_eq!(remove(src), None);
        let no_newline = "끝에 줄바꿈 없음";
        assert_eq!(remove(&upsert(no_newline, &blk())).unwrap(), format!("{no_newline}\n"));
    }

    #[test]
    fn empty_file_gets_block_only() {
        assert_eq!(upsert("", &blk()), blk());
    }
}
