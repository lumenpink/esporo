//! Esporo: loop principal de um no.
//!
//! Configuracao por ambiente (nenhum segredo neste binario):
//! - `ESPORO_NODE_ID`     identidade do no (ex.: obizero)
//! - `ESPORO_TARGET_URL`  URL sondada (padrao: healthz do Gossnab)
//! - `ESPORO_INTERVAL_SECS` intervalo entre sondas (padrao: 60)
//! - `ESPORO_TIMEOUT_SECS`  timeout por sonda (padrao: 10)

use esporo::adapters::UreqFetcher;
use esporo::ports::{Clock, SystemClock};
use esporo::probe::{poll_once, StateMachine};
use std::time::Duration;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

fn main() {
    let node = env_or("ESPORO_NODE_ID", "local");
    let url = env_or("ESPORO_TARGET_URL", "https://gossnab.2lp.in/healthz");
    let interval: u64 = env_or("ESPORO_INTERVAL_SECS", "60")
        .parse()
        .unwrap_or(60);
    let timeout: u64 = env_or("ESPORO_TIMEOUT_SECS", "10").parse().unwrap_or(10);

    let fetcher = UreqFetcher::new(url.clone(), Duration::from_secs(timeout));
    let clock = SystemClock;
    let mut sm = StateMachine::new("gossnab");

    println!(
        "{}",
        serde_json::json!({
            "ts": clock.now_unix(),
            "event": "start",
            "node": node,
            "target": url,
            "interval_secs": interval,
        })
    );

    loop {
        let ok = poll_once(&fetcher);
        if let Some(t) = sm.observe(ok, clock.now_unix()) {
            println!("{}", t.log_line());
        }
        std::thread::sleep(Duration::from_secs(interval));
    }
}
