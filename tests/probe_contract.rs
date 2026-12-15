//! Suite de contrato da sonda e da maquina de estados (ticket #3).
//! Roda contra um fake em memoria da porta `HealthFetcher` — a mesma
//! suite vale para qualquer adaptador que respeite a porta.

use esporo::ports::{HealthFetcher, RawResponse, TransportError};
use esporo::probe::{contract_ok, poll_once, ServiceHealth, StateMachine};
use std::collections::VecDeque;
use std::sync::Mutex;

struct FakeFetcher {
    script: Mutex<VecDeque<Result<RawResponse, TransportError>>>,
}

impl FakeFetcher {
    fn new(script: Vec<Result<RawResponse, TransportError>>) -> Self {
        Self {
            script: Mutex::new(script.into()),
        }
    }
}

impl HealthFetcher for FakeFetcher {
    fn fetch(&self) -> Result<RawResponse, TransportError> {
        self.script
            .lock()
            .unwrap()
            .pop_front()
            .expect("roteiro esgotado")
    }
}

fn ok() -> Result<RawResponse, TransportError> {
    Ok(RawResponse {
        status: 200,
        body: "OK".into(),
    })
}

#[test]
fn contrato_aceita_200_ok() {
    assert!(contract_ok(&RawResponse {
        status: 200,
        body: "OK".into()
    }));
    assert!(contract_ok(&RawResponse {
        status: 200,
        body: "OK\n".into()
    }));
}

#[test]
fn contrato_rejeita_status_e_corpo_errados() {
    assert!(!contract_ok(&RawResponse {
        status: 500,
        body: "OK".into()
    }));
    assert!(!contract_ok(&RawResponse {
        status: 200,
        body: "DEGRADED".into()
    }));
    assert!(!contract_ok(&RawResponse {
        status: 404,
        body: "".into()
    }));
}

#[test]
fn falha_de_transporte_conta_como_falha() {
    let fake = FakeFetcher::new(vec![Err(TransportError("timeout".into()))]);
    assert!(!poll_once(&fake));
}

#[test]
fn tres_falhas_seguidas_derrubam() {
    let mut sm = StateMachine::new("gossnab");
    assert_eq!(sm.observe(false, 100), None);
    assert_eq!(sm.observe(false, 160), None);
    let t = sm.observe(false, 220).expect("terceira falha transiciona");
    assert_eq!(t.from, ServiceHealth::Up);
    assert_eq!(t.to, ServiceHealth::Down);
    assert_eq!(t.at_unix, 220);
    assert_eq!(sm.state(), ServiceHealth::Down);
}

#[test]
fn piscada_nao_derruba_nem_recupera() {
    let mut sm = StateMachine::new("gossnab");
    assert_eq!(sm.observe(false, 1), None);
    assert_eq!(sm.observe(false, 2), None);
    assert_eq!(sm.observe(true, 3), None); // zera a contagem de falhas
    assert_eq!(sm.observe(false, 4), None);
    assert_eq!(sm.observe(false, 5), None);
    assert_eq!(sm.state(), ServiceHealth::Up);
}

#[test]
fn dois_sucessos_recuperam() {
    let mut sm = StateMachine::new("gossnab");
    for i in 0..3 {
        sm.observe(false, i);
    }
    assert_eq!(sm.state(), ServiceHealth::Down);
    assert_eq!(sm.observe(true, 10), None);
    let t = sm.observe(true, 11).expect("segundo sucesso recupera");
    assert_eq!(t.to, ServiceHealth::Up);
}

#[test]
fn sonda_completa_contra_fake_respeita_a_maquina() {
    let fake = FakeFetcher::new(vec![ok(), ok(), ok()]);
    let mut sm = StateMachine::new("gossnab");
    for i in 0..3 {
        assert!(poll_once(&fake));
        assert_eq!(sm.observe(true, i), None);
    }
    assert_eq!(sm.state(), ServiceHealth::Up);
}

#[test]
fn linha_de_log_e_estruturada() {
    let mut sm = StateMachine::new("gossnab");
    sm.observe(false, 1);
    sm.observe(false, 2);
    let t = sm.observe(false, 3).unwrap();
    let line = t.log_line();
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(v["event"], "transition");
    assert_eq!(v["service"], "gossnab");
    assert_eq!(v["from"], "up");
    assert_eq!(v["to"], "down");
    assert_eq!(v["ts"], 3);
}
