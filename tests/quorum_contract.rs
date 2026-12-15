//! Suite de contrato do quorum e da classificacao (ticket #4).

use esporo::quorum::{
    choose_emitter, classify, evaluate, heartbeat_fresh, IncidentKind, Observations, Verdict,
};

fn obs(pairs: &[(&str, Option<bool>)]) -> Observations {
    pairs.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

#[test]
fn dois_de_tres_confirmam_queda() {
    let c = evaluate(&obs(&[
        ("obizero", Some(false)),
        ("obione", Some(false)),
        ("obitwo", Some(true)),
    ]));
    assert_eq!(c.verdict, Verdict::ConfirmedDown);
}

#[test]
fn dois_de_tres_confirmam_pe() {
    let c = evaluate(&obs(&[
        ("obizero", Some(true)),
        ("obione", Some(true)),
        ("obitwo", Some(false)),
    ]));
    assert_eq!(c.verdict, Verdict::LoneDissent);
    assert_eq!(c.suspect.as_deref(), Some("obitwo"));
    assert_eq!(c.kind, Some(IncidentKind::ObserverProblem));
}

#[test]
fn um_voto_so_nao_decide() {
    let c = evaluate(&obs(&[
        ("obizero", Some(false)),
        ("obione", None),
        ("obitwo", None),
    ]));
    assert_eq!(c.verdict, Verdict::Indeterminate);
}

#[test]
fn classifica_servico_quando_host_vive() {
    let c = classify(
        &obs(&[
            ("obizero", Some(false)),
            ("obione", Some(false)),
            ("obitwo", Some(false)),
        ]),
        true,
    );
    assert_eq!(c.kind, Some(IncidentKind::ServiceDown));
}

#[test]
fn classifica_host_quando_host_mudo() {
    let c = classify(
        &obs(&[
            ("obizero", None),
            ("obione", Some(false)),
            ("obitwo", Some(false)),
        ]),
        false,
    );
    assert_eq!(c.kind, Some(IncidentKind::HostDown));
}

#[test]
fn heartbeat_velho_e_silencio() {
    assert!(heartbeat_fresh(1_000, 1_090));
    assert!(!heartbeat_fresh(1_000, 1_091));
}

#[test]
fn emissor_unico_com_failover() {
    let alive = vec!["obione".to_string(), "obitwo".to_string()];
    assert_eq!(choose_emitter(&alive, &[]).as_deref(), Some("obione"));
    assert_eq!(
        choose_emitter(&alive, &["obione".to_string()]).as_deref(),
        Some("obitwo")
    );
    assert_eq!(
        choose_emitter(&alive, &["obione".to_string(), "obitwo".to_string()]),
        None
    );
}

#[test]
fn tracker_so_emite_nas_bordas_confirmadas() {
    use esporo::quorum::VerdictTracker;
    let mut tr = VerdictTracker::new();
    let down = classify(
        &obs(&[
            ("obizero", Some(false)),
            ("obione", Some(false)),
            ("obitwo", Some(true)),
        ]),
        true,
    );
    assert!(tr.observe(down.clone()).is_some());
    // Repeticao do mesmo veredito nao emite de novo.
    assert!(tr.observe(down).is_none());
    let up = evaluate(&obs(&[
        ("obizero", Some(true)),
        ("obione", Some(true)),
        ("obitwo", Some(true)),
    ]));
    assert!(tr.observe(up).is_some());
}
