//! 쓰기 기초: 저장소 잠금, 원자적 파일 교체, 이벤트 추가. 모든 쓰기는 여기를 거친다.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fs2::FileExt;
use serde_json::Value;

use crate::schema::{self, Kind};
use crate::store::EVENTS_FILE;
use crate::{Error, Result};

pub const LOCK_FILE: &str = ".lock";

/// knowledge 전체 쓰기 잠금. drop 시 해제.
pub struct StoreLock {
    file: File,
}

impl StoreLock {
    pub fn acquire(dir: &Path, timeout: Duration) -> Result<StoreLock> {
        let path = dir.join(LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| Error::Io(path.clone(), e))?;
        let start = Instant::now();
        loop {
            match file.try_lock_exclusive() {
                Ok(()) => return Ok(StoreLock { file }),
                Err(_) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => return Err(Error::LockTimeout(path)),
            }
        }
    }
}

impl Drop for StoreLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
    }
}

/// 사람이 읽기 좋은 JSON(2칸 들여쓰기, 끝 줄바꿈).
pub fn to_pretty(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("Value 직렬화");
    s.push('\n');
    s
}

/// 임시 파일에 쓴 뒤 rename — 쓰는 도중에 끊겨도 원본이 반쯤 깨지지 않는다.
pub fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::Io(parent.to_path_buf(), e))?;
    }
    let tmp: PathBuf = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, contents).map_err(|e| Error::Io(tmp.clone(), e))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        Error::Io(path.to_path_buf(), e)
    })
}

/// 검증 후 원자적으로 쓴다. 위반이면 쓰지 않는다.
pub fn write_entity(path: &Path, kind: Kind, v: &Value) -> Result<()> {
    schema::validate(kind, v).map_err(|errors| Error::Schema {
        target: path.display().to_string(),
        errors,
    })?;
    write_atomic(path, &to_pretty(v))
}

/// `events.jsonl`에 한 줄 추가(검증 후). 잠금을 쥔 상태에서 호출한다.
pub fn append_event(dir: &Path, event: &Value) -> Result<()> {
    schema::validate(Kind::Event, event).map_err(|errors| Error::Schema {
        target: "event".into(),
        errors,
    })?;
    let path = dir.join(EVENTS_FILE);
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| Error::Io(path.clone(), e))?;
    let line = serde_json::to_string(event).expect("Value 직렬화");
    writeln!(f, "{line}").map_err(|e| Error::Io(path, e))
}
