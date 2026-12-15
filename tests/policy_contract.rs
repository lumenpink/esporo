//! Suite de contrato da politica de alerta (ticket #10).

use esporo::channels::{Alert, AlertKind};
use esporo::policy::{local_minute_of_day, Decision, Policy, SilenceWindow};

const OFFSET: i64 = -180; // America/Sao_Paulo

/// 2026-12-14 12:00 UTC = 09:00 local.
const MIDDAY_UTC: i64 = 1_797_249_600;
/// 2026-12-15 02:00 UTC = 2026-12-14 23:00 local.
const NIGHT_UTC: i64 = 1_797_300_000;
/// 2026-12-15 09:00 UTC = 06:00 local (fim da janela padrao).
const DAWN_UTC: i64 = 1_797_325_200;

fn policy() -> Policy {
    Policy::new(
        SilenceWindow::parse("22:00", "06:00").unwrap(),
        OFFSET,
        4 * 3600,
    )
}

fn down(at: i64) -> Alert {
    Alert {
        service: "gossnab".into(),
        kind: AlertKind::Down,
        at_unix: at,
        detail: "confirmado".into(),
    }
}

#[test]
fn janela_cruza_meia_noite() {
    let w = SilenceWindow::parse("22:00", "06:00").unwrap();
    assert!(w.contains(23 * 60));
    assert!(w.contains(0));
    assert!(w.contains(5 * 60 + 59));
    assert!(!w.contains(6 * 60));
    assert!(!w.contains(12 * 60));
    assert!(!w.contains(21 * 60 + 59));
}

#[test]
fn minuto_local_respeita_deslocamento() {
    assert_eq!(local_minute_of_day(MIDDAY_UTC, OFFSET), 9 * 60);
    assert_eq!(local_minute_of_day(NIGHT_UTC, OFFSET), 23 * 60);
    assert_eq!(local_minute_of_day(DAWN_UTC, OFFSET), 6 * 60);
}

#[test]
fn de_dia_entrega_na_hora() {
    let mut p = policy();
    assert_eq!(
        p.on_alert(down(MIDDAY_UTC), MIDDAY_UTC),
        Decision::DeliverNow(down(MIDDAY_UTC))
    );
    assert_eq!(p.held_count(), 0);
}

#[test]
fn de_madrugada_registra_e_segura() {
    let mut p = policy();
    assert_eq!(
        p.on_alert(down(NIGHT_UTC), NIGHT_UTC),
        Decision::Hold(down(NIGHT_UTC))
    );
    assert_eq!(p.held_count(), 1);
}

#[test]
fn retidos_sao_empurrados_ao_fim_da_janela() {
    let mut p = policy();
    p.on_alert(down(NIGHT_UTC), NIGHT_UTC);
    let flushed = p.tick("gossnab", DAWN_UTC);
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].kind, AlertKind::Down);
    assert_eq!(p.held_count(), 0);
}

#[test]
fn lembrete_so_depois_do_intervalo() {
    let mut p = policy();
    p.on_alert(down(MIDDAY_UTC), MIDDAY_UTC);
    assert!(p.tick("gossnab", MIDDAY_UTC + 3600).is_empty());
    let out = p.tick("gossnab", MIDDAY_UTC + 4 * 3600);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, AlertKind::Reminder);
    // Sem segundo lembrete imediato.
    assert!(p.tick("gossnab", MIDDAY_UTC + 4 * 3600 + 60).is_empty());
}

#[test]
fn recuperacao_limpa_o_estado_da_queda() {
    let mut p = policy();
    p.on_alert(down(MIDDAY_UTC), MIDDAY_UTC);
    let rec = Alert {
        kind: AlertKind::Recovered,
        ..down(MIDDAY_UTC + 600)
    };
    p.on_alert(rec, MIDDAY_UTC + 600);
    assert!(p.tick("gossnab", MIDDAY_UTC + 8 * 3600).is_empty());
}
