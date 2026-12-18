//! 통합 테스트 공용: 임시 폴더, 예시 knowledge 복사.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

pub fn examples() -> PathBuf {
    repo_root().join("schema").join("examples")
}

/// 테스트가 끝나면 지워지는 임시 폴더.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "akasha-test-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &dest);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}

pub fn read(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn write(path: &Path, v: &serde_json::Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_string_pretty(v).unwrap()).unwrap();
}

/// 예시 knowledge 를 임시 폴더로 복사하고 설정의 경로를 임시 폴더 기준으로 바꾼다.
pub fn example_knowledge(tmp: &TempDir, scan_root: &Path, memory_root: &Path) -> PathBuf {
    let k = tmp.path().join("knowledge");
    copy_dir(&examples(), &k);
    let cfg = serde_json::json!({
        "schemaVersion": 1,
        "scanRoots": [scan_root.to_string_lossy()],
        "scanExclude": [".worktrees"],
        "memoryRoot": memory_root.to_string_lossy(),
    });
    write(&k.join("akasha.json"), &cfg);
    k
}

pub fn git_init(dir: &Path, commit: bool) {
    std::fs::create_dir_all(dir).unwrap();
    let run = |args: &[&str]| {
        let ok = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
    };
    run(&["init", "-q", "-b", "main"]);
    if commit {
        std::fs::write(dir.join("README.md"), "x").unwrap();
        run(&["add", "-A"]);
        run(&["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "init"]);
    }
}
