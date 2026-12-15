//! Canal Home Assistant (ticket #5): notificacao persistente e, se
//! configurado, push pelo servico `notify` do HA. API REST oficial:
//! POST /api/services/persistent_notification/create e
//! POST /api/services/notify/<servico>, com Bearer token.

use super::{required, Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct HomeAssistantChannel {
    base_url: String,
    token: String,
    notify_service: Option<String>,
}

impl HomeAssistantChannel {
    pub fn from_config(cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self {
            base_url: required(cfg, "ESPORO_HA_URL")?
                .trim_end_matches('/')
                .to_string(),
            token: required(cfg, "ESPORO_HA_TOKEN")?,
            notify_service: cfg
                .get("ESPORO_HA_NOTIFY_SERVICE")
                .cloned()
                .filter(|v| !v.is_empty()),
        })
    }
}

impl AlertChannel for HomeAssistantChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::HomeAssistant
    }

    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        let headers = vec![
            (
                "Authorization".to_string(),
                format!("Bearer {}", self.token),
            ),
            ("Content-Type".to_string(), "application/json".to_string()),
        ];
        let mut reqs = vec![Request {
            url: format!(
                "{}/api/services/persistent_notification/create",
                self.base_url
            ),
            headers: headers.clone(),
            body: serde_json::json!({
                "title": alert.title(),
                "message": alert.body_markdown(),
                "notification_id": format!("esporo_{}_{}", alert.service, alert.at_unix),
            })
            .to_string(),
        }];
        if let Some(service) = &self.notify_service {
            reqs.push(Request {
                url: format!("{}/api/services/notify/{}", self.base_url, service),
                headers,
                body: serde_json::json!({
                    "title": alert.title(),
                    "message": alert.body_markdown(),
                })
                .to_string(),
            });
        }
        Ok(reqs)
    }
}
