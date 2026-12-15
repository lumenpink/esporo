//! Politica de alerta (ticket #10).
//! Implementacao chega na fase 5; a fase 4 fixa o contrato nos testes.

use crate::channels::{Alert, AlertKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceWindow {
    pub start_min: u32,
    pub end_min: u32,
}

impl SilenceWindow {
    pub fn parse(_start: &str, _end: &str) -> Option<Self> {
        Some(Self {
            start_min: 0,
            end_min: 0,
        })
    }

    pub fn contains(&self, _local_min: u32) -> bool {
        false
    }
}

pub fn local_minute_of_day(_unix: i64, _utc_offset_min: i64) -> u32 {
    0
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
}

impl Policy {
    pub fn new(silence: SilenceWindow, utc_offset_min: i64, reminder_secs: i64) -> Self {
        Self {
            silence,
            utc_offset_min,
            reminder_secs,
        }
    }

    pub fn is_silent(&self, _now_unix: i64) -> bool {
        false
    }

    pub fn on_alert(&mut self, alert: Alert, _now_unix: i64) -> Decision {
        let _ = alert.kind;
        Decision::DeliverNow(alert)
    }

    pub fn tick(&mut self, _service: &str, _now_unix: i64) -> Vec<Alert> {
        Vec::new()
    }

    pub fn held_count(&self) -> usize {
        0
    }
}
