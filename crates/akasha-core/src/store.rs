//! knowledge 폴더 읽기. 깨진 파일은 건너뛰고 경고로 남긴다(fail-soft) — 한 파일 때문에 전체가 멈추지 않게.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::model::{Config, Conflict, Decision, Exemplar, Project, Rule};
use crate::paths::normalize_for_compare;
use crate::schema::{self, Kind};
use crate::{Error, Result};

pub const CONFIG_FILE: &str = "akasha.json";
pub const EVENTS_FILE: &str = "events.jsonl";

#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub target: String,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Knowledge {
    pub dir: PathBuf,
    pub config: Option<Config>,
    pub projects: Vec<Project>,
    pub rules: Vec<Rule>,
    pub decisions: Vec<Decision>,
    pub exemplars: Vec<Exemplar>,
    pub conflicts: Vec<Conflict>,
    /// 항목 ID → 파일 경로
    pub files: HashMap<String, PathBuf>,
    pub warnings: Vec<Warning>,
}

/// JSON 파일 읽기(UTF-8 BOM 허용).
pub fn read_json(path: &Path) -> Result<Value> {
    let bytes = std::fs::read(path).map_err(|e| Error::Io(path.to_path_buf(), e))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| Error::Json(path.to_path_buf(), e))
}

/// 설정 파일을 읽고 검증한다(없거나 틀리면 오류 — 설정 없이는 스캔·메모리 위치를 모른다).
pub fn load_config(dir: &Path) -> Result<Config> {
    let path = dir.join(CONFIG_FILE);
    if !path.exists() {
        return Err(Error::NotConfigured(format!(
            "{} 이(가) 없습니다. `akasha init`으로 만드세요",
            path.display()
        )));
    }
    let v = read_json(&path)?;
    schema::validate(Kind::Config, &v).map_err(|errors| Error::Schema {
        target: path.display().to_string(),
        errors,
    })?;
    serde_json::from_value(v).map_err(|e| Error::Json(path, e))
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    files
}

impl Knowledge {
    /// 설정 + 모든 엔티티를 읽는다. 설정 오류만 실패, 엔티티 오류는 `warnings`.
    pub fn load(dir: &Path) -> Result<Knowledge> {
        let config = load_config(dir)?;
        let mut k = Knowledge::load_entities(dir);
        k.config = Some(config);
        Ok(k)
    }

    /// 설정 없이 엔티티만 읽는다(테스트·부분 점검용).
    pub fn load_entities(dir: &Path) -> Knowledge {
        let mut k = Knowledge {
            dir: dir.to_path_buf(),
            ..Default::default()
        };
        for kind in Kind::ENTITIES {
            let sub = dir.join(kind.dir().expect("엔티티 폴더"));
            for path in json_files(&sub) {
                k.load_one(kind, &path);
            }
        }
        k
    }

    fn load_one(&mut self, kind: Kind, path: &Path) {
        let target = path.display().to_string();
        let value = match read_json(path) {
            Ok(v) => v,
            Err(e) => return self.warn(&target, e.to_string()),
        };
        if let Err(errors) = schema::validate(kind, &value) {
            return self.warn(&target, format!("스키마 위반: {}", errors.join(" | ")));
        }
        let id = value["id"].as_str().unwrap_or_default().to_string();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        if stem != id {
            self.warn(&target, format!("파일 이름({stem})과 id({id})가 다름"));
        }
        if let Some(prev) = self.files.get(&id) {
            let msg = format!("id {id} 중복 — {} 와 겹침, 건너뜀", prev.display());
            return self.warn(&target, msg);
        }
        let ok = match kind {
            Kind::Project => push(&mut self.projects, value),
            Kind::Rule => push(&mut self.rules, value),
            Kind::Decision => push(&mut self.decisions, value),
            Kind::Exemplar => push(&mut self.exemplars, value),
            Kind::Conflict => push(&mut self.conflicts, value),
            Kind::Config | Kind::Event => unreachable!(),
        };
        match ok {
            Ok(()) => {
                self.files.insert(id, path.to_path_buf());
            }
            Err(e) => self.warn(&target, format!("읽기 실패: {e}")),
        }
    }

    fn warn(&mut self, target: &str, message: String) {
        self.warnings.push(Warning {
            target: target.to_string(),
            message,
        });
    }

    pub fn config(&self) -> &Config {
        self.config.as_ref().expect("Knowledge::load 로 읽은 경우에만 호출")
    }

    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == id)
    }

    pub fn rule(&self, id: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.id.eq_ignore_ascii_case(id))
    }

    pub fn project_by_path(&self, path: &str) -> Option<&Project> {
        let n = normalize_for_compare(path);
        self.projects.iter().find(|p| normalize_for_compare(&p.path) == n)
    }

    /// 이름으로 프로젝트 찾기. 정확히 맞는 것(id·이름·별칭·폴더명, 대소문자 무시)이 있으면 그것만,
    /// 없으면 부분 일치 전부.
    /// 이 경로를 품은 프로젝트(가장 깊은 것). 저장소 하위 폴더에서 `--project .` 를 쓸 때.
    pub fn project_containing(&self, path: &str) -> Option<&Project> {
        let n = normalize_for_compare(path);
        self.projects
            .iter()
            .filter(|p| {
                let root = normalize_for_compare(&p.path);
                n == root || n.strip_prefix(&root).is_some_and(|rest| rest.starts_with(['\\', '/']))
            })
            .max_by_key(|p| p.path.len())
    }

    pub fn find_projects(&self, query: &str) -> Vec<&Project> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let keys = |p: &Project| -> Vec<String> {
            let mut v = vec![p.id.to_lowercase(), p.name.to_lowercase(), p.folder_name().to_lowercase()];
            v.extend(p.aliases.iter().map(|a| a.to_lowercase()));
            v
        };
        let exact: Vec<&Project> = self
            .projects
            .iter()
            .filter(|p| keys(p).iter().any(|k| *k == q || k.strip_prefix("p-") == Some(q.as_str())))
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        self.projects
            .iter()
            .filter(|p| keys(p).iter().any(|k| k.contains(&q)))
            .collect()
    }

    /// 모든 엔티티 ID(참조 점검용).
    pub fn has_id(&self, id: &str) -> bool {
        self.files.contains_key(id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InitResult {
    /// 설정 파일을 새로 만들었나(이미 있으면 그대로 둠)
    pub config_created: bool,
    pub locator: PathBuf,
    /// 위치 파일이 원래 다른 곳을 가리키고 있었다면 그 경로
    pub previous_locator: Option<String>,
}

/// knowledge 저장소를 만든다. 기존 설정은 덮어쓰지 않는다. 위치 파일(`~/.claude/akasha/knowledge-path`)을 기록.
pub fn init(dir: &Path, scan_roots: &[String], exclude: &[String], home: &Path) -> Result<InitResult> {
    for kind in Kind::ENTITIES {
        let sub = dir.join(kind.dir().expect("엔티티 폴더"));
        std::fs::create_dir_all(&sub).map_err(|e| Error::Io(sub.clone(), e))?;
    }
    let cfg_path = dir.join(CONFIG_FILE);
    let config_created = !cfg_path.exists();
    if config_created {
        let exclude: Vec<String> = if exclude.is_empty() {
            vec![".worktrees".into(), ".venvs".into()]
        } else {
            exclude.to_vec()
        };
        let akasha_home = home.join(".claude").join("akasha");
        let cfg = serde_json::json!({
            "schemaVersion": 1,
            "scanRoots": scan_roots,
            "scanExclude": exclude,
            "memoryRoot": home.join(".claude").join("projects").to_string_lossy(),
            "digest": {
                "rulesFile": akasha_home.join("RULES.md").to_string_lossy(),
                "skillDir": home.join(".claude").join("skills").to_string_lossy(),
            }
        });
        crate::writer::write_entity(&cfg_path, Kind::Config, &cfg)?;
    }
    let locator = crate::paths::locator_file(home);
    let abs = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let abs_s = abs.to_string_lossy().to_string();
    let previous_locator = std::fs::read_to_string(&locator)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && normalize_for_compare(s) != normalize_for_compare(&abs_s));
    crate::writer::write_atomic(&locator, &format!("{abs_s}\n"))?;
    Ok(InitResult { config_created, locator, previous_locator })
}

fn push<T: DeserializeOwned>(list: &mut Vec<T>, v: Value) -> std::result::Result<(), serde_json::Error> {
    list.push(serde_json::from_value(v)?);
    Ok(())
}
