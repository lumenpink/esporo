//! Suite de contrato dos multiplos alvos (ticket #28).
//!
//! Cobre: parse do `ESPORO_TARGETS` com contrato por alvo, as
//! fixtures com os corpos reais conferidos em 2026-12-17, o
//! fail-fast de configuracao invalida, o legado de alvo unico,
//! a independencia de quorum por alvo, a classificacao de
//! hospedeiro externo e a leitura do heartbeat por alvo
//! (incl. o formato antigo da transicao).

use esporo::ports::{HealthFetcher, RawResponse, TransportError};
use esporo::probe::{poll_target, StateMachine};
use esporo::quorum::{
    classify_target, parse_peer_targets, IncidentKind, Observations, Verdict, VerdictTracker,
};
use esporo::targets::{parse_targets, resolve_targets, BodyContract};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

// ---------------------------------------------------------------- fake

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

fn resp(status: u16, body: &str) -> RawResponse {
    RawResponse {
        status,
        body: body.into(),
    }
}

fn cfg(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// A lista exata da implantacao, como documentada em
/// docs/dev/contrato-sonda.md.
const SPEC_IMPLANTACAO: &str = "gossnab|https://gossnab.lohn.in/healthz|200|=OK|obizero;lauda|https://lauda.lohn.in/healthz|200|=ok|obizero;gambi|https://gambi.2lp.in/api/healthz|200|\"pass\"|obizero;home_assistant|https://home.lohn.in/api/|401||obizero;trama|https://trama.2lp.in/healthz|200|=ok|obizero;ntfy|https://ntfy.2lp.in/v1/health|200|\"healthy\":true|obione;banca|https://banca.2lp.in/|200|BANCA //|externo";

// ---------------------------------------------------------------- parse

#[test]
fn parse_da_lista_da_implantacao() {
    let targets = parse_targets(SPEC_IMPLANTACAO).expect("lista valida");
    assert_eq!(targets.len(), 7);
    let nomes: Vec<&str> = targets.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        nomes,
        [
            "gossnab",
            "lauda",
            "gambi",
            "home_assistant",
            "trama",
            "ntfy",
            "banca"
        ]
    );
    assert_eq!(targets[0].body, BodyContract::Exact("OK".into()));
    assert_eq!(targets[1].body, BodyContract::Exact("ok".into()));
    assert_eq!(targets[2].body, BodyContract::Contains("\"pass\"".into()));
    assert_eq!(targets[3].status, 401);
    assert_eq!(targets[3].body, BodyContract::StatusOnly);
    assert_eq!(targets[5].host_node, "obione");
    assert_eq!(targets[6].host_node, "externo");
}

#[test]
fn config_invalida_e_hard_fail_ruidoso() {
    let casos: Vec<&str> = vec![
        "",                                                    // spec vazia
        "gossnab|https://x|200|=OK",                           // campo faltando
        "gossnab|https://x|200|=OK|obizero|extra",             // campo sobrando
        "gossnab|https://x|abc|=OK|obizero",                   // status nao numerico
        "gossnab|https://x|99|=OK|obizero",                    // status abaixo da faixa
        "gossnab|https://x|600|=OK|obizero",                   // status acima da faixa
        "|https://x|200|=OK|obizero",                          // nome vazio
        "gossnab||200|=OK|obizero",                            // url vazia
        "gossnab|https://x|200|=OK|",                          // hospedeiro vazio
        "gossnab|https://x|200|=OK|obizero;",                  // segmento vazio no fim
        "gossnab|https://x|200|=OK|obizero;gossnab|https://y|200|=OK|obione", // nome duplicado
    ];
    for spec in casos {
        let err = parse_targets(spec).expect_err("config invalida tem que falhar");
        assert!(
            err.to_string().contains("ERR_CONFIG"),
            "erro sem codigo ERR_CONFIG para {spec:?}: {err}"
        );
    }
}

#[test]
fn targets_e_legado_juntos_e_hard_fail() {
    let c = cfg(&[
        ("ESPORO_TARGETS", "gossnab|https://x|200|=OK|obizero"),
        ("ESPORO_TARGET_URL", "https://gossnab.2lp.in/healthz"),
    ]);
    let err = resolve_targets(&c).expect_err("os dois padroes juntos tem que falhar");
    assert!(err.to_string().contains("ERR_CONFIG"));
}

#[test]
fn legado_sozinho_preserva_a_v1() {
    let c = cfg(&[
        ("ESPORO_TARGET_URL", "https://gossnab.custom/healthz"),
        ("ESPORO_TARGET_HOST_NODE", "obione"),
    ]);
    let targets = resolve_targets(&c).expect("legado valido");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].name, "gossnab");
    assert_eq!(targets[0].url, "https://gossnab.custom/healthz");
    assert_eq!(targets[0].host_node, "obione");
    assert_eq!(targets[0].body, BodyContract::Exact("OK".into()));
    assert!(targets[0].accepts(&resp(200, "OK")));
    assert!(!targets[0].accepts(&resp(200, "ok")));
}

#[test]
fn sem_configuracao_usa_o_padrao_da_v1() {
    let targets = resolve_targets(&cfg(&[])).expect("padrao valido");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].name, "gossnab");
    assert_eq!(targets[0].host_node, "obizero");
}

// ------------------------------------------------------- contrato por alvo

#[test]
fn fixtures_dos_corpos_reais() {
    let targets = parse_targets(SPEC_IMPLANTACAO).unwrap();
    let by = |n: &str| targets.iter().find(|t| t.name == n).unwrap();

    // Gossnab: OK maiusculo, igualdade.
    assert!(by("gossnab").accepts(&resp(200, "OK")));
    assert!(by("gossnab").accepts(&resp(200, "OK\n")));
    assert!(!by("gossnab").accepts(&resp(200, "ok")));
    // Lauda e Trama: ok minusculo, igualdade — OK maiusculo NAO passa.
    assert!(by("lauda").accepts(&resp(200, "ok")));
    assert!(!by("lauda").accepts(&resp(200, "OK")));
    assert!(by("trama").accepts(&resp(200, "ok\n")));
    // Gambi: JSON com "status":"pass", contencao.
    assert!(by("gambi").accepts(&resp(200, "{\"status\":\"pass\"}")));
    assert!(!by("gambi").accepts(&resp(200, "{\"status\":\"fail\"}")));
    assert!(!by("gambi").accepts(&resp(503, "{\"status\":\"pass\"}")));
    // ntfy: healthy:true, contencao.
    assert!(by("ntfy").accepts(&resp(200, "{\"healthy\":true}")));
    assert!(!by("ntfy").accepts(&resp(200, "{\"healthy\":false}")));
    // Banca: HTML com o titulo, contencao; 200 de erro nao passa.
    assert!(by("banca").accepts(&resp(200, "<title>BANCA // Tulipa</title>")));
    assert!(!by("banca").accepts(&resp(200, "<title>Error</title>")));
    assert!(!by("banca").accepts(&resp(502, "BANCA //")));
}

#[test]
fn home_assistant_sonda_pelo_401_sem_token() {
    let targets = parse_targets(SPEC_IMPLANTACAO).unwrap();
    let ha = targets.iter().find(|t| t.name == "home_assistant").unwrap();
    // 401 = core respondendo, corpo irrelevante.
    assert!(ha.accepts(&resp(401, "")));
    assert!(ha.accepts(&resp(401, "401: Unauthorized")));
    // 200 nao e o contrato: sem token, 200 seria outra coisa no caminho.
    assert!(!ha.accepts(&resp(200, "{\"message\": \"API running.\"}")));
    assert!(!ha.accepts(&resp(502, "")));
}

#[test]
fn sonda_por_alvo_contra_fake() {
    let targets = parse_targets(SPEC_IMPLANTACAO).unwrap();
    let lauda = targets.iter().find(|t| t.name == "lauda").unwrap();
    let fake = FakeFetcher::new(vec![
        Ok(resp(200, "ok")),
        Ok(resp(200, "OK")),
        Err(TransportError("timeout".into())),
    ]);
    assert!(poll_target(&fake, lauda));
    assert!(!poll_target(&fake, lauda));
    assert!(!poll_target(&fake, lauda)); // transporte falho = falha
}

// ------------------------------------------------- independencia por alvo

fn obs(pairs: &[(&str, Option<bool>)]) -> Observations {
    pairs.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

#[test]
fn quorum_de_um_alvo_nao_vaza_pro_outro() {
    let nodes: Vec<String> = ["obizero", "obione", "obitwo"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut tracker_gossnab = VerdictTracker::new();
    let mut tracker_ntfy = VerdictTracker::new();

    // Gossnab caido confirmado (host vivo); ntfy de pe confirmado.
    let down = classify_target(
        &obs(&[
            ("obizero", Some(false)),
            ("obione", Some(false)),
            ("obitwo", Some(false)),
        ]),
        "obizero",
        &nodes,
        true,
    );
    let up = classify_target(
        &obs(&[
            ("obizero", Some(true)),
            ("obione", Some(true)),
            ("obitwo", Some(true)),
        ]),
        "obione",
        &nodes,
        true,
    );
    let ev_g = tracker_gossnab.observe(down).expect("gossnab emite a queda");
    assert_eq!(ev_g.verdict, Verdict::ConfirmedDown);
    assert_eq!(ev_g.kind, Some(IncidentKind::ServiceDown));
    // O tracker do ntfy nao viu borda nenhuma: segue de pe, sem evento.
    assert!(tracker_ntfy.observe(up).is_none());
}

#[test]
fn maquina_de_estados_e_por_alvo() {
    let mut gossnab = StateMachine::new("gossnab");
    let mut ntfy = StateMachine::new("ntfy");
    for i in 0..3 {
        gossnab.observe(false, i);
        ntfy.observe(true, i);
    }
    assert_eq!(
        gossnab.state(),
        esporo::probe::ServiceHealth::Down
    );
    assert_eq!(ntfy.state(), esporo::probe::ServiceHealth::Up);
}

#[test]
fn hospedeiro_externo_nunca_e_queda_de_host() {
    let nodes: Vec<String> = ["obizero", "obione", "obitwo"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    // Banca: hospedeiro "externo" nao esta no conjunto de nos.
    // Mesmo com host_alive=false, a classificacao e de servico
    // (terceiro), nunca HostDown.
    let c = classify_target(
        &obs(&[
            ("obizero", Some(false)),
            ("obione", Some(false)),
            ("obitwo", Some(false)),
        ]),
        "externo",
        &nodes,
        false,
    );
    assert_eq!(c.verdict, Verdict::ConfirmedDown);
    assert_eq!(c.kind, Some(IncidentKind::ServiceDown));

    // Alvo interno com host mudo segue HostDown.
    let c2 = classify_target(
        &obs(&[
            ("obizero", Some(false)),
            ("obione", Some(false)),
            ("obitwo", Some(false)),
        ]),
        "obizero",
        &nodes,
        false,
    );
    assert_eq!(c2.kind, Some(IncidentKind::HostDown));
}

// ---------------------------------------------------- heartbeat por alvo

#[test]
fn heartbeat_novo_carrega_mapa_por_alvo() {
    let body = "{\"node\":\"obione\",\"ts\":1000,\"up\":true,\"targets\":{\"gossnab\":true,\"ntfy\":false}}";
    let m = parse_peer_targets(body, 1000).expect("heartbeat fresco");
    assert_eq!(m.get("gossnab"), Some(&true));
    assert_eq!(m.get("ntfy"), Some(&false));
    // Alvo ausente do mapa = sem leitura, nao chute.
    assert_eq!(m.get("lauda"), None);
}

#[test]
fn heartbeat_antigo_e_lido_como_gossnab() {
    let body = "{\"node\":\"obione\",\"ts\":1000,\"up\":false}";
    let m = parse_peer_targets(body, 1000).expect("heartbeat fresco");
    assert_eq!(m.len(), 1);
    assert_eq!(m.get("gossnab"), Some(&false));
}

#[test]
fn heartbeat_velho_ou_ilegivel_e_sem_leitura() {
    let velho = "{\"node\":\"obione\",\"ts\":1000,\"up\":true,\"targets\":{\"gossnab\":true}}";
    assert!(parse_peer_targets(velho, 1000 + 91).is_none());
    assert!(parse_peer_targets("nao e json", 1000).is_none());
    assert!(parse_peer_targets("{\"node\":\"obione\"}", 1000).is_none());
}
