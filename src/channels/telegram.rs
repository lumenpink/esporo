//! Canal bot de Telegram (ticket #9): envio direto a API do bot
//! (`POST https://api.telegram.org/bot<token>/sendMessage`). O token
//! faz parte da URL por desenho da API do Telegram; ele chega por
//! configuracao (ambiente/cofre na implantacao), nunca em repo.

use super::{required, Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct TelegramChannel {
    token: String,
    chat_id: String,
}

impl TelegramChannel {
    pub fn from_config(cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self {
            token: required(cfg, "ESPORO_TELEGRAM_TOKEN")?,
            chat_id: required(cfg, "ESPORO_TELEGRAM_CHAT_ID")?,
        })
    }
}

impl AlertChannel for TelegramChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Telegram
    }

    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![Request {
            url: format!("https://api.telegram.org/bot{}/sendMessage", self.token),
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: serde_json::json!({
                "chat_id": self.chat_id,
                "text": alert.body_markdown(),
            })
            .to_string(),
        }])
    }
}
