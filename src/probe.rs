//! Sonda de saude + maquina de estados por no (ticket #3).
//!
//! Contrato do alvo (Gossnab): `GET /healthz` responde 200 com corpo
//! `OK`, sem autenticacao. Qualquer outra coisa — status diferente,
//! corpo diferente ou falha de transporte — conta como falha.
//!
//! Regras de transicao: 3 falhas seguidas derrubam; 2 sucessos
//! seguidos recuperam. Piscada isolada nao gera evento.

use crate::ports::{HealthFetcher, RawResponse, TransportError};

/// Avalia a resposta crua contra o contrato do alvo.
pub fn contract_ok(resp: &RawResponse) -> bool {
    resp.status == 200 && resp.body.trim() == "OK"
}

/// Executa uma sondagem completa atraves da porta.
pub fn poll_once(fetcher: &dyn HealthFetcher) -> bool {
    match fetcher.fetch() {
        Ok(resp) => contract_ok(&resp),
        Err(TransportError(_)) => false,
    }
}

/// Executa uma sondagem julgada pelo contrato do alvo (v1.1,
/// ticket #28). Falha de transporte conta como falha.
pub fn poll_target(fetcher: &dyn HealthFetcher, target: &crate::targets::Target) -> bool {
    match fetcher.fetch() {
        Ok(resp) => target.accepts(&resp),
        Err(TransportError(_)) => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceHealth {
    Up,
    Down,
}

/// Transicao de estado registrada em log estruturado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub service: String,
    pub from: ServiceHealth,
    pub to: ServiceHealth,
    pub at_unix: i64,
}

impl Transition {
    /// Linha de log estruturada (JSON) da transicao.
    pub fn log_line(&self) -> String {
        serde_json::json!({
            "ts": self.at_unix,
            "event": "transition",
            "service": self.service,
            "from": format!("{:?}", self.from).to_lowercase(),
            "to": format!("{:?}", self.to).to_lowercase(),
        })
        .to_string()
    }
}

/// Maquina de estados de um servico vigiado, por no observador.
#[derive(Debug, Clone)]
pub struct StateMachine {
    service: String,
    fail_threshold: u32,
    recover_threshold: u32,
    consecutive_failures: u32,
    consecutive_successes: u32,
    state: ServiceHealth,
}

impl StateMachine {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            fail_threshold: 3,
            recover_threshold: 2,
            consecutive_failures: 0,
            consecutive_successes: 0,
            state: ServiceHealth::Up,
        }
    }

    pub fn state(&self) -> ServiceHealth {
        self.state
    }

    /// Alimenta o resultado de uma sondagem; devolve a transicao, se houve.
    pub fn observe(&mut self, ok: bool, at_unix: i64) -> Option<Transition> {
        if ok {
            self.consecutive_failures = 0;
            self.consecutive_successes += 1;
            if self.state == ServiceHealth::Down
                && self.consecutive_successes >= self.recover_threshold
            {
                self.state = ServiceHealth::Up;
                self.consecutive_successes = 0;
                return Some(Transition {
                    service: self.service.clone(),
                    from: ServiceHealth::Down,
                    to: ServiceHealth::Up,
                    at_unix,
                });
            }
        } else {
            self.consecutive_successes = 0;
            self.consecutive_failures += 1;
            if self.state == ServiceHealth::Up && self.consecutive_failures >= self.fail_threshold {
                self.state = ServiceHealth::Down;
                self.consecutive_failures = 0;
                return Some(Transition {
                    service: self.service.clone(),
                    from: ServiceHealth::Up,
                    to: ServiceHealth::Down,
                    at_unix,
                });
            }
        }
        None
    }
}
