//! Esporo: loop principal de um no.
//!
//! Configuracao por ambiente (nenhum segredo neste binario):
//! - `ESPORO_NODE_ID`     identidade do no (ex.: obizero)
//! - `ESPORO_TARGET_URL`  URL sondada (padrao: healthz do Gossnab)
//! - `ESPORO_INTERVAL_SECS` intervalo entre sondas (padrao: 60)
//! - `ESPORO_TIMEOUT_SECS`  timeout por sonda (padrao: 10)
//! - `ESPORO_HEARTBEAT_ADDR` endereco do servidor de heartbeat
//!   (padrao: 0.0.0.0:8471)
//! - `ESPORO_PEERS`       pares no formato `no=url,no=url`
//!   (ex.: `obione=http://obione:8471,obitwo=http://obitwo:8471`)
//! - `ESPORO_TARGET_HOST_NODE` no que hospeda o alvo (padrao: obizero)

use esporo::adapters::UreqFetcher;
use esporo::ports::{Clock, SystemClock};
use esporo::probe::{poll_once, ServiceHealth, StateMachine};
use esporo::quorum::{classify, heartbeat_fresh, Observations, VerdictTracker};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

#[derive(Clone)]
struct Shared {
    node: String,
    up: bool,
}

/// Servidor minimo de heartbeat: `GET /heartbeat` devolve a visao
/// local em JSON; `GET /healthz` responde `OK` (o proprio esporo
/// tambem e sondavel).
fn serve_heartbeat(addr: &str, shared: Arc<Mutex<Shared>>, clock: SystemClock) {
    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("heartbeat: nao foi possivel escutar em {addr}: {e}");
            return;
        }
    };
    for stream in listener.incoming() {
        let Ok(mut s) = stream else { continue };
        let mut buf = [0u8; 1024];
        let n = s.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let (status, body) = if req.starts_with("GET /heartbeat") {
            let st = shared.lock().unwrap();
            (
                "200 OK",
                serde_json::json!({
                    "node": st.node,
                    "ts": clock.now_unix(),
                    "up": st.up,
                })
                .to_string(),
            )
        } else if req.starts_with("GET /healthz") {
            ("200 OK", "OK".to_string())
        } else {
            ("404 Not Found", "not found".to_string())
        };
        let resp = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = s.write_all(resp.as_bytes());
    }
}

fn parse_peers(spec: &str) -> Vec<(String, String)> {
    spec.split(',')
        .filter_map(|part| {
            let (node, url) = part.trim().split_once('=')?;
            Some((node.to_string(), url.trim_end_matches('/').to_string()))
        })
        .collect()
}

/// Le o heartbeat de um par: devolve (fresco?, visao do alvo).
fn read_peer(url: &str, now: i64) -> Option<bool> {
    let fetcher = UreqFetcher::new(format!("{url}/heartbeat"), Duration::from_secs(5));
    let resp = esporo::ports::HealthFetcher::fetch(&fetcher).ok()?;
    let v: serde_json::Value = serde_json::from_str(&resp.body).ok()?;
    let ts = v.get("ts")?.as_i64()?;
    if !heartbeat_fresh(ts, now) {
        return None;
    }
    v.get("up")?.as_bool()
}

fn main() {
    let node = env_or("ESPORO_NODE_ID", "local");
    let url = env_or("ESPORO_TARGET_URL", "https://gossnab.2lp.in/healthz");
    let interval: u64 = env_or("ESPORO_INTERVAL_SECS", "60").parse().unwrap_or(60);
    let timeout: u64 = env_or("ESPORO_TIMEOUT_SECS", "10").parse().unwrap_or(10);
    let hb_addr = env_or("ESPORO_HEARTBEAT_ADDR", "0.0.0.0:8471");
    let peers = parse_peers(&env_or("ESPORO_PEERS", ""));
    let target_host_node = env_or("ESPORO_TARGET_HOST_NODE", "obizero");

    let shared = Arc::new(Mutex::new(Shared {
        node: node.clone(),
        up: true,
    }));
    {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || serve_heartbeat(&hb_addr, shared, SystemClock));
    }

    let fetcher = UreqFetcher::new(url.clone(), Duration::from_secs(timeout));
    let clock = SystemClock;
    let mut sm = StateMachine::new("gossnab");
    let mut tracker = VerdictTracker::new();

    println!(
        "{}",
        serde_json::json!({
            "ts": clock.now_unix(),
            "event": "start",
            "node": node,
            "target": url,
            "interval_secs": interval,
            "peers": peers.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        })
    );

    loop {
        let now = clock.now_unix();
        let ok = poll_once(&fetcher);
        if let Some(t) = sm.observe(ok, now) {
            println!("{}", t.log_line());
        }
        let local_up = sm.state() == ServiceHealth::Up;
        shared.lock().unwrap().up = local_up;

        // Observacoes: a propria visao + heartbeat dos pares.
        let mut obs: Observations = Default::default();
        obs.insert(node.clone(), Some(local_up));
        let mut host_alive = node == target_host_node;
        for (peer, purl) in &peers {
            let view = read_peer(purl, now);
            if peer == &target_host_node && view.is_some() {
                host_alive = true;
            }
            obs.insert(peer.clone(), view);
        }

        let classification = classify(&obs, host_alive);
        if let Some(c) = tracker.observe(classification) {
            println!(
                "{}",
                serde_json::json!({
                    "ts": now,
                    "event": "quorum_transition",
                    "node": node,
                    "verdict": format!("{:?}", c.verdict),
                    "kind": c.kind.map(|k| format!("{:?}", k)),
                    "suspect": c.suspect,
                })
            );
        }

        std::thread::sleep(Duration::from_secs(interval));
    }
}
