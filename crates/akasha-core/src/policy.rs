//! 행위자별 권한(ADR 0005). 스키마도 같은 제약을 이중으로 건다(`approved.by = user` 등).
//!
//! | 작업 | user(앱) | agent(CLI) | scan |
//! |---|---|---|---|
//! | 규칙 후보·근거 추가 | ✓ | ✓ | |
//! | 규칙 승격·폐기 | ✓ | ✗ | |
//! | 충돌 열기·해소안 | ✓ | ✓ | |
//! | 충돌 해소 | ✓ | ✗ | |
//! | 프로젝트 평가 | ✓ | ✗ | ✗ |
//! | 프로젝트 scan 블록 | | | ✓ |
//! | 결정·모범 사례 지정 | ✓ | ✗ | |
//! | 규칙 가져오기(다른 PC) | ✓ | ✗ | |

use std::fmt;
use std::str::FromStr;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    User,
    Scan,
    Agent(Option<String>),
}

impl FromStr for Actor {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "user" => Ok(Actor::User),
            "scan" => Ok(Actor::Scan),
            "agent" => Ok(Actor::Agent(None)),
            _ => match s.strip_prefix("agent:") {
                Some(tag)
                    if !tag.is_empty()
                        && tag
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) =>
                {
                    Ok(Actor::Agent(Some(tag.to_string())))
                }
                _ => Err(Error::Usage(format!("알 수 없는 행위자: {s}"))),
            },
        }
    }
}

impl fmt::Display for Actor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Actor::User => f.write_str("user"),
            Actor::Scan => f.write_str("scan"),
            Actor::Agent(None) => f.write_str("agent"),
            Actor::Agent(Some(t)) => write!(f, "agent:{t}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    ProposeRule,
    AddEvidence,
    PromoteRule,
    RetireRule,
    /// 범위·제목 고치기(사람만)
    EditRule,
    OpenConflict,
    ProposeResolution,
    ResolveConflict,
    RateProject,
    WriteScan,
    CreateDecision,
    CreateExemplar,
    /// 다른 PC에서 내보낸 전역 규칙 가져오기(사람만 — 곧바로 전역 규칙이 된다)
    ImportRules,
}

impl Op {
    fn label(self) -> &'static str {
        match self {
            Op::ProposeRule => "규칙 후보 등록",
            Op::AddEvidence => "근거 추가",
            Op::PromoteRule => "규칙 승격",
            Op::RetireRule => "규칙 폐기",
            Op::EditRule => "규칙 고치기",
            Op::OpenConflict => "충돌 열기",
            Op::ProposeResolution => "해소안 작성",
            Op::ResolveConflict => "충돌 해소",
            Op::RateProject => "프로젝트 평가",
            Op::WriteScan => "스캔 결과 기록",
            Op::CreateDecision => "결정 기록",
            Op::CreateExemplar => "모범 사례 지정",
            Op::ImportRules => "규칙 가져오기",
        }
    }
}

pub fn allowed(actor: &Actor, op: Op) -> bool {
    use Op::*;
    match actor {
        Actor::User => !matches!(op, WriteScan),
        Actor::Agent(_) => matches!(op, ProposeRule | AddEvidence | OpenConflict | ProposeResolution),
        Actor::Scan => matches!(op, WriteScan),
    }
}

pub fn check(actor: &Actor, op: Op) -> Result<()> {
    if allowed(actor, op) {
        Ok(())
    } else {
        let hint = match actor {
            Actor::Agent(_) => " — 이 판단은 사람이 앱에서 합니다(ADR 0005)",
            _ => "",
        };
        Err(Error::Policy(format!("{actor}는 「{}」을(를) 할 수 없음{hint}", op.label())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Op::*;

    const ALL: [Op; 13] = [
        ProposeRule, AddEvidence, PromoteRule, RetireRule, EditRule, OpenConflict, ProposeResolution,
        ResolveConflict, RateProject, WriteScan, CreateDecision, CreateExemplar, ImportRules,
    ];

    #[test]
    fn parse_and_display_roundtrip() {
        for s in ["user", "scan", "agent", "agent:seed", "agent:s-1.x_y"] {
            assert_eq!(s.parse::<Actor>().unwrap().to_string(), s);
        }
        for bad in ["", "agent:", "agent:a b", "admin", "User"] {
            assert!(bad.parse::<Actor>().is_err(), "{bad}");
        }
    }

    #[test]
    fn agent_can_only_propose() {
        let a = Actor::Agent(Some("s".into()));
        let ok: Vec<Op> = ALL.into_iter().filter(|o| allowed(&a, *o)).collect();
        assert_eq!(ok, vec![ProposeRule, AddEvidence, OpenConflict, ProposeResolution]);
        let err = check(&a, PromoteRule).unwrap_err();
        assert_eq!(err.exit_code(), 4);
    }

    #[test]
    fn scan_only_writes_scan_block() {
        let ok: Vec<Op> = ALL.into_iter().filter(|o| allowed(&Actor::Scan, *o)).collect();
        assert_eq!(ok, vec![WriteScan]);
    }

    #[test]
    fn user_decides_but_does_not_fake_scans() {
        for op in [PromoteRule, RetireRule, EditRule, ResolveConflict, RateProject, CreateDecision, CreateExemplar, ImportRules] {
            assert!(allowed(&Actor::User, op));
        }
        assert!(!allowed(&Actor::User, WriteScan));
    }
}
