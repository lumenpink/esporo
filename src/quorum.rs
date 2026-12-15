//! Heartbeat cruzado, quorum 2 de 3 e classificacao (ticket #4).
//! Implementacao chega na fase 5; a fase 4 fixa o contrato nos testes.

use std::collections::BTreeMap;

pub type NodeId = String;

pub const HEARTBEAT_TTL_SECS: i64 = 90;

pub type Observations = BTreeMap<NodeId, Option<bool>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    ConfirmedUp,
    ConfirmedDown,
    LoneDissent,
    Indeterminate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncidentKind {
    ServiceDown,
    HostDown,
    ObserverProblem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub verdict: Verdict,
    pub kind: Option<IncidentKind>,
    pub suspect: Option<NodeId>,
}

pub fn evaluate(_obs: &Observations) -> Classification {
    Classification {
        verdict: Verdict::Indeterminate,
        kind: None,
        suspect: None,
    }
}

pub fn classify(obs: &Observations, _target_host_heartbeat_alive: bool) -> Classification {
    evaluate(obs)
}

pub fn heartbeat_fresh(_last_seen_unix: i64, _now_unix: i64) -> bool {
    false
}

pub fn choose_emitter(_alive_sorted: &[NodeId], _failed: &[NodeId]) -> Option<NodeId> {
    None
}

#[derive(Debug, Clone, Default)]
pub struct VerdictTracker {
    current: Option<Verdict>,
}

impl VerdictTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, _c: Classification) -> Option<Classification> {
        None
    }
}
