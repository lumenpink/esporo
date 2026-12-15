//! Sonda de saude + maquina de estados por no (ticket #3).
//! Implementacao chega na fase 5; a fase 4 fixa o contrato nos testes.

use crate::ports::{HealthFetcher, RawResponse};

pub fn contract_ok(_resp: &RawResponse) -> bool {
    false
}

pub fn poll_once(_fetcher: &dyn HealthFetcher) -> bool {
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceHealth {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub service: String,
    pub from: ServiceHealth,
    pub to: ServiceHealth,
    pub at_unix: i64,
}

impl Transition {
    pub fn log_line(&self) -> String {
        String::new()
    }
}

#[derive(Debug, Clone)]
pub struct StateMachine {
    service: String,
}

impl StateMachine {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    pub fn state(&self) -> ServiceHealth {
        ServiceHealth::Up
    }

    pub fn observe(&mut self, _ok: bool, _at_unix: i64) -> Option<Transition> {
        let _ = &self.service;
        None
    }
}
