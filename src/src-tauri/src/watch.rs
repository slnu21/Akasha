//! 파일 감시: knowledge·메모리 폴더가 바뀌면 잠깐 모았다가(디바운스) 프론트에 `akasha://changed` 를 보낸다.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use tauri::{AppHandle, Emitter};

pub const EVENT: &str = "akasha://changed";
const QUIET: Duration = Duration::from_millis(400);

/// 관심 없는 변경(잠금·임시 파일)은 무시.
fn relevant(path: &std::path::Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name == ".lock" || name.contains(".tmp-") {
        return false;
    }
    matches!(path.extension().and_then(|e| e.to_str()), Some("json" | "jsonl" | "md")) || path.extension().is_none()
}

pub fn start(app: AppHandle, roots: Vec<PathBuf>) {
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel();
        let mut watcher = match notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                if ev.paths.iter().any(|p| relevant(p)) {
                    let _ = tx.send(());
                }
            }
        }) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("akasha: 파일 감시 시작 실패 {e}");
                return;
            }
        };
        for r in &roots {
            if let Err(e) = watcher.watch(r, RecursiveMode::Recursive) {
                eprintln!("akasha: 감시 불가 {}: {e}", r.display());
            }
        }
        // 디바운스: 신호가 QUIET 동안 멈추면 한 번 알림
        while rx.recv().is_ok() {
            let mut last = Instant::now();
            loop {
                match rx.recv_timeout(QUIET) {
                    Ok(()) => last = Instant::now(),
                    Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed() >= QUIET => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            let _ = app.emit(EVENT, ());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn ignores_lock_and_temp_files() {
        assert!(relevant(Path::new(r"C:\k\rules\R-UI-001.json")));
        assert!(relevant(Path::new(r"C:\k\events.jsonl")));
        assert!(relevant(Path::new(r"C:\m\x\memory\a.md")));
        assert!(!relevant(Path::new(r"C:\k\.lock")));
        assert!(!relevant(Path::new(r"C:\k\rules\R-UI-001.tmp-1234")));
        assert!(!relevant(Path::new(r"C:\k\notes.txt")));
    }
}
