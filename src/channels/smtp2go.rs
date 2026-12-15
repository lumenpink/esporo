//! Canal direto smtp2go -> caixa externa (ticket #7), via API HTTP
//! oficial (`POST https://api.smtp2go.com/v3/email/send`). Fecha o
//! circuito quando o Lauda/obizero esta fora: o destino e a caixa
//! externa de alerta, nao o Lauda. A chave entra por configuracao
//! (ambiente na implantacao), nunca em repo.

use super::{required, Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Smtp2goChannel {
    api_key: String,
    sender: String,
    external_to: String,
}

impl Smtp2goChannel {
    pub fn from_config(cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self {
            api_key: required(cfg, "ESPORO_SMTP2GO_API_KEY")?,
            sender: required(cfg, "ESPORO_ALERT_FROM")?,
            external_to: required(cfg, "ESPORO_ALERT_EXTERNAL_TO")?,
        })
    }
}

impl AlertChannel for Smtp2goChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Smtp2go
    }

    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![Request {
            url: "https://api.smtp2go.com/v3/email/send".to_string(),
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: serde_json::json!({
                "api_key": self.api_key,
                "to": [self.external_to],
                "sender": self.sender,
                "subject": alert.title(),
                "text_body": alert.body_markdown(),
            })
            .to_string(),
        }])
    }
}
