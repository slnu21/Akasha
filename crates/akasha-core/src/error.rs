//! 오류와 CLI 종료 코드(설계: docs/design/cli.md — 0 성공 · 2 사용법 · 3 스키마 · 4 권한 · 5 잠금).

use std::fmt;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Io(PathBuf, std::io::Error),
    Json(PathBuf, serde_json::Error),
    /// 스키마 위반. `target` = 파일 경로 또는 항목 ID.
    Schema { target: String, errors: Vec<String> },
    /// 정책상 이 행위자에게 허용되지 않는 작업.
    Policy(String),
    LockTimeout(PathBuf),
    /// knowledge 위치를 모르거나 설정 파일이 없음.
    NotConfigured(String),
    Usage(String),
    NotFound(String),
}

impl Error {
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Usage(_) => 2,
            Error::Schema { .. } => 3,
            Error::Policy(_) => 4,
            Error::LockTimeout(_) => 5,
            _ => 1,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(p, e) => write!(f, "파일 오류 {}: {e}", p.display()),
            Error::Json(p, e) => write!(f, "JSON 파싱 실패 {}: {e}", p.display()),
            Error::Schema { target, errors } => {
                write!(f, "스키마 위반 {target}")?;
                for e in errors.iter().take(5) {
                    write!(f, "\n  - {e}")?;
                }
                if errors.len() > 5 {
                    write!(f, "\n  … 외 {}건", errors.len() - 5)?;
                }
                Ok(())
            }
            Error::Policy(m) => write!(f, "권한 없음: {m}"),
            Error::LockTimeout(p) => write!(f, "잠금 시간 초과: {}", p.display()),
            Error::NotConfigured(m) => write!(f, "설정 필요: {m}"),
            Error::Usage(m) => write!(f, "사용법 오류: {m}"),
            Error::NotFound(m) => write!(f, "찾을 수 없음: {m}"),
        }
    }
}

impl std::error::Error for Error {}
