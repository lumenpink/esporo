//! Canal ntfy (ticket #8): POST simples no topico autenticado do
//! ntfy autohospedado no obione. Prioridade maxima em queda,
//! padrao nas demais notificacoes.

use super::{required, Alert, AlertChannel, AlertKind, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct NtfyChannel {
    base_url: String,
    topic: String,
    token: String,
}

impl NtfyChannel {
    pub fn from_config(cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self {
            base_url: required(cfg, "ESPORO_NTFY_URL")?
                .trim_end_matches('/')
                .to_string(),
            topic: required(cfg, "ESPORO_NTFY_TOPIC")?,
            token: required(cfg, "ESPORO_NTFY_TOKEN")?,
        })
    }
}

impl AlertChannel for NtfyChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Ntfy
    }

    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        let priority = match alert.kind {
            AlertKind::Down | AlertKind::PeerSilent => "5",
            AlertKind::Reminder => "4",
            AlertKind::Recovered => "3",
        };
        Ok(vec![Request {
            url: format!("{}/{}", self.base_url, self.topic),
            headers: vec![
                (
                    "Authorization".to_string(),
                    format!("Bearer {}", self.token),
                ),
                ("Title".to_string(), alert.title()),
                ("Priority".to_string(), priority.to_string()),
                ("Tags".to_string(), "esporo,infra".to_string()),
            ],
            body: alert.body_markdown(),
        }])
    }
}
