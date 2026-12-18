//! JSON Schema 검증. 스키마 원본은 repo `schema/*.schema.json`이고 바이너리에 내장한다
//! (CLI가 어느 폴더에서 실행돼도 같은 규칙으로 검증).

use std::sync::OnceLock;

use serde_json::Value;

const COMMON: &str = include_str!("../../../schema/common.schema.json");
const CONFIG: &str = include_str!("../../../schema/config.schema.json");
const PROJECT: &str = include_str!("../../../schema/project.schema.json");
const RULE: &str = include_str!("../../../schema/rule.schema.json");
const DECISION: &str = include_str!("../../../schema/decision.schema.json");
const EXEMPLAR: &str = include_str!("../../../schema/exemplar.schema.json");
const CONFLICT: &str = include_str!("../../../schema/conflict.schema.json");
const EVENT: &str = include_str!("../../../schema/event.schema.json");

const COMMON_ID: &str = "https://akasha.local/schema/common.schema.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Config,
    Project,
    Rule,
    Decision,
    Exemplar,
    Conflict,
    Event,
}

impl Kind {
    /// 엔티티 파일이 들어가는 knowledge 하위 폴더.
    pub fn dir(self) -> Option<&'static str> {
        match self {
            Kind::Project => Some("projects"),
            Kind::Rule => Some("rules"),
            Kind::Decision => Some("decisions"),
            Kind::Exemplar => Some("exemplars"),
            Kind::Conflict => Some("conflicts"),
            Kind::Config | Kind::Event => None,
        }
    }

    pub const ENTITIES: [Kind; 5] = [
        Kind::Project,
        Kind::Rule,
        Kind::Decision,
        Kind::Exemplar,
        Kind::Conflict,
    ];

    fn source(self) -> &'static str {
        match self {
            Kind::Config => CONFIG,
            Kind::Project => PROJECT,
            Kind::Rule => RULE,
            Kind::Decision => DECISION,
            Kind::Exemplar => EXEMPLAR,
            Kind::Conflict => CONFLICT,
            Kind::Event => EVENT,
        }
    }
}

pub struct Schemas {
    validators: Vec<(Kind, jsonschema::Validator)>,
}

impl Schemas {
    fn build() -> Self {
        let common: Value = serde_json::from_str(COMMON).expect("내장 common 스키마 JSON");
        let kinds = [
            Kind::Config,
            Kind::Project,
            Kind::Rule,
            Kind::Decision,
            Kind::Exemplar,
            Kind::Conflict,
            Kind::Event,
        ];
        let registry = jsonschema::Registry::new()
            .add(COMMON_ID, common)
            .and_then(|b| b.prepare())
            .expect("내장 common 스키마 등록");
        let validators = kinds
            .into_iter()
            .map(|k| {
                let schema: Value = serde_json::from_str(k.source()).expect("내장 스키마 JSON");
                let v = jsonschema::options()
                    .with_registry(&registry)
                    .should_validate_formats(true)
                    .build(&schema)
                    .unwrap_or_else(|e| panic!("내장 스키마 {k:?} 컴파일 실패: {e}"));
                (k, v)
            })
            .collect();
        Schemas { validators }
    }

    fn get(&self, kind: Kind) -> &jsonschema::Validator {
        &self
            .validators
            .iter()
            .find(|(k, _)| *k == kind)
            .expect("모든 Kind에 검증기가 있음")
            .1
    }

    /// 통과하면 `Ok`, 아니면 사람이 읽을 위반 목록(`/경로: 메시지`).
    pub fn validate(&self, kind: Kind, value: &Value) -> std::result::Result<(), Vec<String>> {
        let errors: Vec<String> = self
            .get(kind)
            .iter_errors(value)
            .map(|e| {
                let path = e.instance_path().to_string();
                let path = if path.is_empty() { "/".to_string() } else { path };
                format!("{path}: {e}")
            })
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// 프로세스 전체에서 한 번만 컴파일.
pub fn schemas() -> &'static Schemas {
    static S: OnceLock<Schemas> = OnceLock::new();
    S.get_or_init(Schemas::build)
}

pub fn validate(kind: Kind, value: &Value) -> std::result::Result<(), Vec<String>> {
    schemas().validate(kind, value)
}
