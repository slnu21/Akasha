//! 검색 점수 계산과 슬러그(순수 함수).

/// 검색어를 소문자 낱말로 나눈다(빈 낱말 제외).
pub fn terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

/// 가중치가 있는 필드 목록에 대해 점수를 낸다.
/// 모든 낱말이 어딘가에 있어야(AND) 0보다 큰 점수. 낱말마다 걸린 필드 중 가장 높은 가중치를 더한다.
pub fn score(terms: &[String], fields: &[(&str, u32)]) -> u32 {
    if terms.is_empty() {
        return 0;
    }
    let lowered: Vec<(String, u32)> = fields.iter().map(|(f, w)| (f.to_lowercase(), *w)).collect();
    let mut total = 0;
    for t in terms {
        let best = lowered
            .iter()
            .filter(|(f, _)| f.contains(t.as_str()))
            .map(|(_, w)| *w)
            .max();
        match best {
            Some(w) => total += w,
            None => return 0,
        }
    }
    total
}

/// 영문 소문자·숫자·`-`만 남긴 슬러그. 연속 `-`는 하나로, 양끝 `-` 제거.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// 한 줄로 줄이고 길면 자른다(표시용).
pub fn one_line(s: &str, max_chars: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max_chars {
        flat
    } else {
        let cut: String = flat.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_requires_all_terms() {
        let t = terms("PowerShell 인코딩");
        assert_eq!(score(&t, &[("powershell encoding", 5), ("한글 인코딩 깨짐", 1)]), 6);
        assert_eq!(score(&t, &[("powershell only", 5)]), 0);
        assert_eq!(score(&[], &[("x", 1)]), 0);
    }

    #[test]
    fn score_takes_best_field_per_term() {
        let t = terms("ui");
        assert_eq!(score(&t, &[("UI rule", 5), ("ui body", 1)]), 5);
    }

    #[test]
    fn slug_rules() {
        assert_eq!(slug("md-reader"), "md-reader");
        assert_eq!(slug("work tracker"), "work-tracker");
        assert_eq!(slug("SlnU-blog"), "slnu-blog");
        assert_eq!(slug("__x__y"), "x-y");
        assert_eq!(slug("한결"), "");
    }

    #[test]
    fn one_line_truncates() {
        assert_eq!(one_line("a\n b   c", 10), "a b c");
        assert_eq!(one_line("가나다라마바", 4), "가나다…");
    }
}
