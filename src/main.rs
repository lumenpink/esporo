//! Esporo: loop principal de um no.
//!
//! Configuracao por ambiente (segredos so aqui, nunca em repo):
//! - `ESPORO_NODE_ID`     identidade do no (ex.: obizero)
//! - `ESPORO_TARGET_URL`  URL sondada (padrao: healthz do Gossnab)
//! - `ESPORO_INTERVAL_SECS` intervalo entre sondas (padrao: 60)
//! - `ESPORO_TIMEOUT_SECS`  timeout por sonda (padrao: 10)
//! - `ESPORO_HEARTBEAT_ADDR` servidor de heartbeat (padrao: 0.0.0.0:8471)
//! - `ESPORO_PEERS`       pares `no=url,no=url`
//! - `ESPORO_TARGET_HOST_NODE` no que hospeda o alvo (padrao: obizero)
//! - Politica (#10): `ESPORO_SILENCE_START`/`ESPORO_SILENCE_END`
//!   (padrao 22:00/06:00), `ESPORO_UTC_OFFSET_MIN` (padrao -180),
//!   `ESPORO_REMINDER_SECS` (padrao 14400)
//! - Canais (#5-#9): ver `docs/dev/canais.md`; canal sem
//!   configuracao completa nasce desligado, com log explicando.

use esporo::adapters::{UreqFetcher, UreqPoster};
use esporo::channels::home_assistant::HomeAssistantChannel;
use esporo::channels::lauda::LaudaChannel;
use esporo::channels::ntfy::NtfyChannel;
use esporo::channels::smtp2go::Smtp2goChannel;
use esporo::channels::telegram::TelegramChannel;
use esporo::channels::{dispatch, Alert, AlertChannel, AlertKind};
use esporo::policy::{Decision, Policy, SilenceWindow};
use esporo::ports::{Clock, SystemClock};
use esporo::probe::{poll_once, ServiceHealth, StateMachine};
use esporo::quorum::{
    choose_emitter, classify, heartbeat_fresh, Observations, Verdict, VerdictTracker,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_map() -> BTreeMap<String, String> {
    std::env::vars()
        .filter(|(k, _)| k.starts_with("ESPORO_"))
        .collect()
}

fn log_json(v: serde_json::Value) {
    println!("{v}");
}

#[derive(Clone)]
struct Shared {
    node: String,
    up: bool,
}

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

/// Monta os canais a partir da configuracao; canal incompleto
/// nasce desligado com log, nunca com panico.
fn build_channels(cfg: &BTreeMap<String, String>) -> Vec<Box<dyn AlertChannel>> {
    let mut out: Vec<Box<dyn AlertChannel>> = Vec::new();
    macro_rules! try_channel {
        ($name:expr, $ctor:expr) => {
            match $ctor {
                Ok(ch) => out.push(Box::new(ch)),
                Err(e) => log_json(serde_json::json!({
                    "event": "channel_disabled",
                    "channel": $name,
                    "reason": format!("{:?}", e),
                })),
            }
        };
    }
    try_channel!("home_assistant", HomeAssistantChannel::from_config(cfg));
    try_channel!("lauda", LaudaChannel::from_config(cfg));
    try_channel!("smtp2go", Smtp2goChannel::from_config(cfg));
    try_channel!("ntfy", NtfyChannel::from_config(cfg));
    try_channel!("telegram", TelegramChannel::from_config(cfg));
    out
}

fn dispatch_and_log(
    alert: &Alert,
    channels: &[Box<dyn AlertChannel>],
    poster: &UreqPoster,
    now: i64,
) {
    for (kind, result) in dispatch(alert, channels, poster) {
        log_json(serde_json::json!({
            "ts": now,
            "event": if result.is_ok() { "alert_sent" } else { "alert_channel_error" },
            "channel": format!("{:?}", kind),
            "service": alert.service,
            "alert_kind": format!("{:?}", alert.kind),
            "error": result.err().map(|e| format!("{:?}", e)),
        }));
    }
}

fn main() {
    let node = env_or("ESPORO_NODE_ID", "local");
    let url = env_or("ESPORO_TARGET_URL", "https://gossnab.2lp.in/healthz");
    let interval: u64 = env_or("ESPORO_INTERVAL_SECS", "60").parse().unwrap_or(60);
    let timeout: u64 = env_or("ESPORO_TIMEOUT_SECS", "10").parse().unwrap_or(10);
    let hb_addr = env_or("ESPORO_HEARTBEAT_ADDR", "0.0.0.0:8471");
    let peers = parse_peers(&env_or("ESPORO_PEERS", ""));
    let target_host_node = env_or("ESPORO_TARGET_HOST_NODE", "obizero");

    let cfg = env_map();
    let channels = build_channels(&cfg);
    let poster = UreqPoster::new(Duration::from_secs(10));
    let silence = SilenceWindow::parse(
        &env_or("ESPORO_SILENCE_START", "22:00"),
        &env_or("ESPORO_SILENCE_END", "06:00"),
    )
    .unwrap_or(SilenceWindow {
        start_min: 22 * 60,
        end_min: 6 * 60,
    });
    let mut policy = Policy::new(
        silence,
        env_or("ESPORO_UTC_OFFSET_MIN", "-180")
            .parse()
            .unwrap_or(-180),
        env_or("ESPORO_REMINDER_SECS", "14400")
            .parse()
            .unwrap_or(14400),
    );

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

    log_json(serde_json::json!({
        "ts": clock.now_unix(),
        "event": "start",
        "node": node,
        "target": url,
        "interval_secs": interval,
        "peers": peers.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "channels_enabled": channels.len(),
    }));

    loop {
        let now = clock.now_unix();
        let ok = poll_once(&fetcher);
        if let Some(t) = sm.observe(ok, now) {
            println!("{}", t.log_line());
        }
        let local_up = sm.state() == ServiceHealth::Up;
        shared.lock().unwrap().up = local_up;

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

        // Emissor unico por canal: primeiro no vivo na ordem canonica.
        let alive: Vec<String> = obs
            .iter()
            .filter_map(|(n, v)| v.map(|_| n.clone()))
            .collect();
        let emitter = choose_emitter(&alive, &[]);
        let i_am_emitter = emitter.as_deref() == Some(node.as_str());

        let classification = classify(&obs, host_alive);
        if let Some(c) = tracker.observe(classification) {
            log_json(serde_json::json!({
                "ts": now,
                "event": "quorum_transition",
                "node": node,
                "verdict": format!("{:?}", c.verdict),
                "kind": c.kind.map(|k| format!("{:?}", k)),
                "suspect": c.suspect,
            }));
            let alert = Alert {
                service: "gossnab".to_string(),
                kind: if c.verdict == Verdict::ConfirmedDown {
                    AlertKind::Down
                } else {
                    AlertKind::Recovered
                },
                at_unix: now,
                detail: format!("classificacao: {:?}", c.kind),
            };
            if i_am_emitter {
                match policy.on_alert(alert, now) {
                    Decision::DeliverNow(a) => dispatch_and_log(&a, &channels, &poster, now),
                    Decision::Hold(a) => log_json(serde_json::json!({
                        "ts": now,
                        "event": "alert_held_silence",
                        "service": a.service,
                        "alert_kind": format!("{:?}", a.kind),
                    })),
                }
            } else {
                log_json(serde_json::json!({
                    "ts": now,
                    "event": "alert_suppressed_not_emitter",
                    "emitter": emitter,
                }));
            }
        }

        // Retidos do silencio e lembretes de queda longa.
        if i_am_emitter {
            for a in policy.tick("gossnab", now) {
                dispatch_and_log(&a, &channels, &poster, now);
            }
        }

        std::thread::sleep(Duration::from_secs(interval));
    }
}
