//! Akasha core — knowledge 저장소를 읽고·검증하고·스캔하는 단일 경로.
//!
//! 앱(Tauri)과 `akasha` CLI가 같은 코드를 쓴다(ADR 0002). 자동 메모리는 읽기 전용(ADR 0004),
//! 승격·해소·평가 같은 판단은 사람만 한다(ADR 0005, [`policy`]).

pub mod claude_md;
pub mod digest;
pub mod doctor;
pub mod error;
pub mod ids;
pub mod memory;
pub mod model;
pub mod ops;
pub mod paths;
pub mod policy;
pub mod query;
pub mod scan;
pub mod schema;
pub mod setup;
pub mod store;
pub mod text;
pub mod time;
pub mod transfer;
pub mod view;
pub mod writer;

pub use error::{Error, Result};
