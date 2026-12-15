//! Canal bot de Telegram (ticket #9). Implementacao chega na fase 5.

use super::{Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct TelegramChannel;

impl TelegramChannel {
    pub fn from_config(_cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self)
    }
}

impl AlertChannel for TelegramChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Telegram
    }

    fn build_requests(&self, _alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![])
    }
}
