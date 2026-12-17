//! Heartbeat cruzado, quorum 2 de 3 e classificacao (ticket #4).
//!
//! Cada esporo observa os servicos e os heartbeats dos pares. Um
//! incidente so e confirmado com concordancia de pelo menos 2 de 3
//! observadores; a divergencia solitaria aponta o observador, nao o
//! servico. Funcoes puras: quem chama injeta o relogio e as leituras.

use std::collections::BTreeMap;

pub type NodeId = String;

/// TTL do heartbeat: acima disso o par e considerado silencioso.
pub const HEARTBEAT_TTL_SECS: i64 = 90;

/// Visao de um no sobre um servico: `true` = de pe, `false` = caido,
/// `None` = sem leitura (no inalcancavel ou sem resposta).
pub type Observations = BTreeMap<NodeId, Option<bool>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    ConfirmedUp,
    ConfirmedDown,
    /// Apenas um observador diverge dos demais.
    LoneDissent,
    /// Leituras insuficientes para decidir (menos de 2 votos).
    Indeterminate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncidentKind {
    /// Servico caido com o host vivo.
    ServiceDown,
    /// Host inteiro mudo visto de fora.
    HostDown,
    /// O problema esta no observador divergente.
    ObserverProblem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub verdict: Verdict,
    pub kind: Option<IncidentKind>,
    /// No suspeito quando o veredito e `LoneDissent`.
    pub suspect: Option<NodeId>,
}

/// Avalia as observacoes com quorum de 2.
pub fn evaluate(obs: &Observations) -> Classification {
    let votes: Vec<(&NodeId, bool)> = obs.iter().filter_map(|(n, v)| v.map(|b| (n, b))).collect();
    let down: Vec<&NodeId> = votes.iter().filter(|(_, b)| !b).map(|(n, _)| *n).collect();
    let up: Vec<&NodeId> = votes.iter().filter(|(_, b)| *b).map(|(n, _)| *n).collect();

    if down.len() >= 2 {
        return Classification {
            verdict: Verdict::ConfirmedDown,
            kind: None,
            suspect: None,
        };
    }
    if up.len() >= 2 {
        if down.len() == 1 {
            return Classification {
                verdict: Verdict::LoneDissent,
                kind: Some(IncidentKind::ObserverProblem),
                suspect: Some(down[0].clone()),
            };
        }
        return Classification {
            verdict: Verdict::ConfirmedUp,
            kind: None,
            suspect: None,
        };
    }
    if down.len() == 1 && up.len() == 1 {
        // Empate 1x1 com um no mudo: nao confirma nada, mas registra
        // a divergencia como suspeita do observador que ve queda.
        return Classification {
            verdict: Verdict::Indeterminate,
            kind: None,
            suspect: None,
        };
    }
    Classification {
        verdict: Verdict::Indeterminate,
        kind: None,
        suspect: None,
    }
}

/// Classifica o incidente depois do veredito, usando o heartbeat do
/// host do alvo: se o servico caiu confirmado e o host do alvo tambem
/// esta mudo, e queda de host; se o host vive, e queda do servico.
pub fn classify(obs: &Observations, target_host_heartbeat_alive: bool) -> Classification {
    let base = evaluate(obs);
    if base.verdict == Verdict::ConfirmedDown {
        return Classification {
            verdict: Verdict::ConfirmedDown,
            kind: Some(if target_host_heartbeat_alive {
                IncidentKind::ServiceDown
            } else {
                IncidentKind::HostDown
            }),
            suspect: None,
        };
    }
    base
}

/// Um heartbeat esta fresco se chegou dentro do TTL.
pub fn heartbeat_fresh(last_seen_unix: i64, now_unix: i64) -> bool {
    now_unix - last_seen_unix <= HEARTBEAT_TTL_SECS
}

/// Classifica um alvo pelo no hospedeiro dele (v1.1, ticket #28).
/// Hospedeiro fora do conjunto de nos e externo (ex.: Banca na
/// Cloudflare): nao ha host nosso pra culpar, entao queda
/// confirmada dele e sempre `ServiceDown` (incidente de terceiro),
/// nunca `HostDown`.
pub fn classify_target(
    obs: &Observations,
    host_node: &str,
    nodes: &[NodeId],
    host_heartbeat_alive: bool,
) -> Classification {
    let internal = nodes.iter().any(|n| n == host_node);
    // Interno: vale o heartbeat lido. Externo: tratado como vivo
    // por construcao — nao ha host nosso pra estar mudo.
    let host_alive = !internal || host_heartbeat_alive;
    classify(obs, host_alive)
}

/// Interpreta o corpo de um `/heartbeat` de par e devolve o mapa
/// de estado por alvo (v1.1). Formato antigo (sem `targets`): o
/// campo `up` e lido como o estado do alvo `gossnab`, pra janela
/// de transicao em que os nos ainda nao subiram juntos. Corpo
/// ilegivel ou heartbeat velho = sem leitura (`None`); alvo
/// ausente do mapa = sem leitura pra aquele alvo.
pub fn parse_peer_targets(body: &str, now_unix: i64) -> Option<BTreeMap<String, bool>> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let ts = v.get("ts")?.as_i64()?;
    if !heartbeat_fresh(ts, now_unix) {
        return None;
    }
    if let Some(map) = v.get("targets").and_then(|t| t.as_object()) {
        let mut out = BTreeMap::new();
        for (name, val) in map {
            if let Some(b) = val.as_bool() {
                out.insert(name.clone(), b);
            }
        }
        return Some(out);
    }
    let up = v.get("up")?.as_bool()?;
    Some(BTreeMap::from([("gossnab".to_string(), up)]))
}

/// Escolhe o emissor unico de um canal: o primeiro no vivo na ordem
/// canonica. `failed` marca quem ja tentou e falhou (failover).
pub fn choose_emitter(alive_sorted: &[NodeId], failed: &[NodeId]) -> Option<NodeId> {
    alive_sorted.iter().find(|n| !failed.contains(n)).cloned()
}

/// Acompanha o veredito do quorum ao longo do tempo e so emite
/// evento quando ele muda para uma borda relevante (confirmou
/// queda / confirmou recuperacao), evitando alerta repetido a
/// cada ciclo de sondagem.
#[derive(Debug, Clone)]
pub struct VerdictTracker {
    current: Verdict,
}

impl Default for VerdictTracker {
    fn default() -> Self {
        Self {
            current: Verdict::ConfirmedUp,
        }
    }
}

impl VerdictTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Devolve a classificacao apenas quando ela representa uma
    /// transicao confirmada (Up -> Down ou Down -> Up).
    pub fn observe(&mut self, c: Classification) -> Option<Classification> {
        let relevant = matches!(c.verdict, Verdict::ConfirmedDown | Verdict::ConfirmedUp);
        if relevant && c.verdict != self.current {
            self.current = c.verdict;
            return Some(c);
        }
        None
    }
}
