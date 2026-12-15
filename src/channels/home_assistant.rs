//! Canal Home Assistant (ticket #5). Implementacao chega na fase 5.

use super::{Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct HomeAssistantChannel;

impl HomeAssistantChannel {
    pub fn from_config(_cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self)
    }
}

impl AlertChannel for HomeAssistantChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::HomeAssistant
    }

    fn build_requests(&self, _alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![])
    }
}
