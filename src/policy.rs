//! Politica de alerta (ticket #10).
//!
//! - Um aviso ao cair, um ao voltar; lembrete apenas se a queda
//!   durar alem do intervalo configurado.
//! - Janela de silencio configuravel (padrao 22h-06h, decisao da
//!   Lumen em 2026-12-14): o registro do incidente e imediato; so a
//!   entrega espera, e os alertas retidos sao empurrados em ordem
//!   ao fim da janela.
//! - Tempo local = UTC + deslocamento configurado (sem dependencia
//!   de banco de fusos no dominio puro).

use crate::channels::{Alert, AlertKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceWindow {
    pub start_min: u32,
    pub end_min: u32,
}

impl SilenceWindow {
    /// Constroi a partir de "HH:MM".
    pub fn parse(start: &str, end: &str) -> Option<Self> {
        Some(Self {
            start_min: parse_hhmm(start)?,
            end_min: parse_hhmm(end)?,
        })
    }

    pub fn contains(&self, local_min: u32) -> bool {
        if self.start_min <= self.end_min {
            local_min >= self.start_min && local_min < self.end_min
        } else {
            // Janela que cruza a meia-noite (22h -> 06h).
            local_min >= self.start_min || local_min < self.end_min
        }
    }
}

fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

/// Minuto do dia local (0..1440) para um instante unix e um
/// deslocamento UTC em minutos (ex.: -180 para America/Sao_Paulo).
pub fn local_minute_of_day(unix: i64, utc_offset_min: i64) -> u32 {
    let local = unix + utc_offset_min * 60;
    let secs = local.rem_euclid(86_400);
    (secs / 60) as u32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    DeliverNow(Alert),
    Hold(Alert),
}

#[derive(Debug, Clone)]
pub struct Policy {
    pub silence: SilenceWindow,
    pub utc_offset_min: i64,
    pub reminder_secs: i64,
    held: Vec<Alert>,
    down_since: Option<i64>,
    last_delivered_down_unix: Option<i64>,
}

impl Policy {
    pub fn new(silence: SilenceWindow, utc_offset_min: i64, reminder_secs: i64) -> Self {
        Self {
            silence,
            utc_offset_min,
            reminder_secs,
            held: Vec::new(),
            down_since: None,
            last_delivered_down_unix: None,
        }
    }

    pub fn is_silent(&self, now_unix: i64) -> bool {
        self.silence
            .contains(local_minute_of_day(now_unix, self.utc_offset_min))
    }

    /// Registra um alerta confirmado. O registro e imediato; a
    /// decisao diz se a entrega sai agora ou fica retida.
    pub fn on_alert(&mut self, alert: Alert, now_unix: i64) -> Decision {
        match alert.kind {
            AlertKind::Down => {
                self.down_since = Some(now_unix);
                self.last_delivered_down_unix = Some(now_unix);
            }
            AlertKind::Recovered => {
                self.down_since = None;
                self.last_delivered_down_unix = None;
            }
            _ => {}
        }
        if self.is_silent(now_unix) {
            self.held.push(alert.clone());
            Decision::Hold(alert)
        } else {
            Decision::DeliverNow(alert)
        }
    }

    /// Tick periodico: devolve lembrete (se a queda ja dura alem do
    /// intervalo) e/ou os alertas retidos cujo silencio acabou.
    pub fn tick(&mut self, service: &str, now_unix: i64) -> Vec<Alert> {
        let mut out = Vec::new();
        if !self.is_silent(now_unix) && !self.held.is_empty() {
            let flushed = std::mem::take(&mut self.held);
            // A entrega dos retidos conta como entrega: reinicia o
            // relogio do lembrete para nao disparar um segundo aviso
            // no mesmo tick.
            if flushed.iter().any(|a| a.kind == AlertKind::Down) {
                self.last_delivered_down_unix = Some(now_unix);
            }
            out.extend(flushed);
        }
        if let (Some(since), Some(last)) = (self.down_since, self.last_delivered_down_unix) {
            if now_unix - last >= self.reminder_secs {
                let reminder = Alert {
                    service: service.to_string(),
                    kind: AlertKind::Reminder,
                    at_unix: now_unix,
                    detail: format!("caido desde {since} (unix)"),
                };
                self.last_delivered_down_unix = Some(now_unix);
                if self.is_silent(now_unix) {
                    self.held.push(reminder);
                } else {
                    out.push(reminder);
                }
            }
        }
        out
    }

    pub fn held_count(&self) -> usize {
        self.held.len()
    }
}
