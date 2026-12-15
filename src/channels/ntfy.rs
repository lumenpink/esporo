//! Canal ntfy (ticket #8). Implementacao chega na fase 5.

use super::{Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct NtfyChannel;

impl NtfyChannel {
    pub fn from_config(_cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self)
    }
}

impl AlertChannel for NtfyChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Ntfy
    }

    fn build_requests(&self, _alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![])
    }
}
