//! Esporo: loop principal de um no.
//!
//! Configuracao por ambiente (segredos so aqui, nunca em repo):
//! - `ESPORO_NODE_ID`     identidade do no (ex.: obizero)
//! - `ESPORO_TARGETS`     lista de alvos com contrato por alvo
//!   (v1.1, ticket #28): `nome|url|status|trecho|no_hospedeiro`
//!   separados por `;` — ver `docs/dev/contrato-sonda.md`
//! - `ESPORO_TARGET_URL`  legado de alvo unico (padrao: healthz
//!   do Gossnab); junto de `ESPORO_TARGETS` e hard fail
//! - `ESPORO_TARGET_HOST_NODE` no que hospeda o alvo do legado
//!   (padrao: obizero)
//! - `ESPORO_INTERVAL_SECS` intervalo entre sondas (padrao: 60)
//! - `ESPORO_TIMEOUT_SECS`  timeout por sonda (padrao: 10)
//! - `ESPORO_HEARTBEAT_ADDR` servidor de heartbeat (padrao: 0.0.0.0:8471)
//! - `ESPORO_PEERS`       pares `no=url,no=url`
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
use esporo::probe::{poll_target, ServiceHealth, StateMachine};
use esporo::quorum::{
    choose_emitter, classify_target, parse_peer_targets, Observations, Verdict, VerdictTracker,
};
use esporo::targets::resolve_targets;
use std::collections::{BTreeMap, BTreeSet};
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
    /// Estado agregado do alvo primario (primeiro da lista):
    /// mantido pra leitores do formato antigo de heartbeat.
    up: bool,
    /// Estado por alvo (v1.1).
    targets: BTreeMap<String, bool>,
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
                    "targets": st.targets,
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

/// Le o heartbeat de um par e devolve o mapa de estado por alvo
/// dele; `None` = sem leitura (inalcancavel, velho ou ilegivel).
fn read_peer(url: &str, now: i64) -> Option<BTreeMap<String, bool>> {
    let fetcher = UreqFetcher::new(format!("{url}/heartbeat"), Duration::from_secs(5));
    let resp = esporo::ports::HealthFetcher::fetch(&fetcher).ok()?;
    parse_peer_targets(&resp.body, now)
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
    let interval: u64 = env_or("ESPORO_INTERVAL_SECS", "60").parse().unwrap_or(60);
    let timeout: u64 = env_or("ESPORO_TIMEOUT_SECS", "10").parse().unwrap_or(10);
    let hb_addr = env_or("ESPORO_HEARTBEAT_ADDR", "0.0.0.0:8471");
    let peers = parse_peers(&env_or("ESPORO_PEERS", ""));

    let cfg = env_map();

    // Alvos com contrato por alvo (v1.1). Configuracao invalida
    // aborta a subida com erro ruidoso: fail-fast, sem fallback.
    let targets = match resolve_targets(&cfg) {
        Ok(t) => t,
        Err(e) => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "event": "fatal",
                    "error": e.to_string(),
                })
            );
            std::process::exit(1);
        }
    };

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
    let utc_offset_min: i64 = env_or("ESPORO_UTC_OFFSET_MIN", "-180")
        .parse()
        .unwrap_or(-180);
    let reminder_secs: i64 = env_or("ESPORO_REMINDER_SECS", "14400")
        .parse()
        .unwrap_or(14400);

    // Estado por alvo: uma maquina, um tracker de quorum e uma
    // politica (lembrete) por alvo, na ordem da configuracao.
    let primary = targets[0].name.clone();
    let mut fetchers: Vec<UreqFetcher> = Vec::new();
    let mut machines: Vec<StateMachine> = Vec::new();
    let mut trackers: Vec<VerdictTracker> = Vec::new();
    let mut policies: Vec<Policy> = Vec::new();
    for t in &targets {
        fetchers.push(UreqFetcher::new(
            t.url.clone(),
            Duration::from_secs(timeout),
        ));
        machines.push(StateMachine::new(t.name.clone()));
        trackers.push(VerdictTracker::new());
        policies.push(Policy::new(silence, utc_offset_min, reminder_secs));
    }

    // Conjunto de nos conhecidos (eu + pares), pra classificacao
    // de hospedeiro interno x externo.
    let mut node_set: Vec<String> = vec![node.clone()];
    for (peer, _) in &peers {
        node_set.push(peer.clone());
    }

    let shared = Arc::new(Mutex::new(Shared {
        node: node.clone(),
        up: true,
        targets: targets.iter().map(|t| (t.name.clone(), true)).collect(),
    }));
    {
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || serve_heartbeat(&hb_addr, shared, SystemClock));
    }

    let clock = SystemClock;

    log_json(serde_json::json!({
        "ts": clock.now_unix(),
        "event": "start",
        "node": node,
        "targets": targets.iter().map(|t| serde_json::json!({
            "name": t.name,
            "url": t.url,
            "host_node": t.host_node,
        })).collect::<Vec<_>>(),
        "interval_secs": interval,
        "peers": peers.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "channels_enabled": channels.len(),
    }));

    loop {
        let now = clock.now_unix();

        // 1. Sonda cada alvo contra o contrato dele.
        let mut local: BTreeMap<String, bool> = BTreeMap::new();
        for (i, t) in targets.iter().enumerate() {
            let ok = poll_target(&fetchers[i], t);
            if let Some(tr) = machines[i].observe(ok, now) {
                println!("{}", tr.log_line());
            }
            local.insert(t.name.clone(), machines[i].state() == ServiceHealth::Up);
        }
        {
            let mut st = shared.lock().unwrap();
            st.up = local.get(&primary).copied().unwrap_or(true);
            st.targets = local.clone();
        }

        // 2. Le os heartbeats dos pares uma vez por ciclo.
        let mut peer_views: BTreeMap<String, Option<BTreeMap<String, bool>>> = BTreeMap::new();
        for (peer, purl) in &peers {
            peer_views.insert(peer.clone(), read_peer(purl, now));
        }

        // Emissor unico por canal: primeiro no vivo na ordem
        // canonica. Vivo = heartbeat fresco lido neste ciclo.
        let mut alive_set: BTreeSet<String> = BTreeSet::new();
        alive_set.insert(node.clone());
        for (peer, view) in &peer_views {
            if view.is_some() {
                alive_set.insert(peer.clone());
            }
        }
        let alive: Vec<String> = alive_set.into_iter().collect();
        let emitter = choose_emitter(&alive, &[]);
        let i_am_emitter = emitter.as_deref() == Some(node.as_str());

        // 3. Quorum, classificacao e alerta por alvo.
        for (i, t) in targets.iter().enumerate() {
            let mut obs: Observations = Default::default();
            obs.insert(node.clone(), Some(local[t.name.as_str()]));
            for (peer, _) in &peers {
                let view = peer_views
                    .get(peer)
                    .and_then(|v| v.as_ref())
                    .and_then(|m| m.get(&t.name).copied());
                obs.insert(peer.clone(), view);
            }
            // Host do alvo vivo = sou eu ou o heartbeat dele chegou.
            let host_alive = t.host_node == node
                || peer_views
                    .get(&t.host_node)
                    .map(|v| v.is_some())
                    .unwrap_or(false);

            let classification = classify_target(&obs, &t.host_node, &node_set, host_alive);
            if let Some(c) = trackers[i].observe(classification) {
                log_json(serde_json::json!({
                    "ts": now,
                    "event": "quorum_transition",
                    "node": node,
                    "service": t.name,
                    "verdict": format!("{:?}", c.verdict),
                    "kind": c.kind.map(|k| format!("{:?}", k)),
                    "suspect": c.suspect,
                }));
                let alert = Alert {
                    service: t.name.clone(),
                    kind: if c.verdict == Verdict::ConfirmedDown {
                        AlertKind::Down
                    } else {
                        AlertKind::Recovered
                    },
                    at_unix: now,
                    detail: format!("classificacao: {:?}", c.kind),
                };
                if i_am_emitter {
                    match policies[i].on_alert(alert, now) {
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
                        "service": t.name,
                        "emitter": emitter,
                    }));
                }
            }

            // Retidos do silencio e lembretes de queda longa, por alvo.
            if i_am_emitter {
                for a in policies[i].tick(&t.name, now) {
                    dispatch_and_log(&a, &channels, &poster, now);
                }
            }
        }

        std::thread::sleep(Duration::from_secs(interval));
    }
}
