//! Canal Lauda (ticket #6). Implementacao chega na fase 5.

use super::{Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct LaudaChannel;

impl LaudaChannel {
    pub fn from_config(_cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self)
    }
}

impl AlertChannel for LaudaChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Lauda
    }

    fn build_requests(&self, _alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![])
    }
}
