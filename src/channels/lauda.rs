//! Canal Lauda (ticket #6): e-mail em Markdown via `POST /compose`
//! da API do Lauda (HTTPS padrao, nunca portas internas). Corpo
//! sempre Markdown; o Papeli renderiza o papel timbrado no servidor.

use super::{required, Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct LaudaChannel {
    base_url: String,
    token: String,
    from: String,
    to: String,
}

impl LaudaChannel {
    pub fn from_config(cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self {
            base_url: cfg
                .get("ESPORO_LAUDA_URL")
                .cloned()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "https://lauda.lohn.in".to_string())
                .trim_end_matches('/')
                .to_string(),
            token: required(cfg, "ESPORO_LAUDA_TOKEN")?,
            from: required(cfg, "ESPORO_ALERT_FROM")?,
            to: required(cfg, "ESPORO_ALERT_TO")?,
        })
    }
}

impl AlertChannel for LaudaChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Lauda
    }

    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![Request {
            url: format!("{}/compose", self.base_url),
            headers: vec![
                (
                    "Authorization".to_string(),
                    format!("Bearer {}", self.token),
                ),
                ("Content-Type".to_string(), "application/json".to_string()),
            ],
            body: serde_json::json!({
                "from": self.from,
                "to": self.to,
                "subject": alert.title(),
                "body": alert.body_markdown(),
            })
            .to_string(),
        }])
    }
}
