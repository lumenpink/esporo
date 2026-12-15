//! Canal direto smtp2go (ticket #7). Implementacao chega na fase 5.

use super::{Alert, AlertChannel, ChannelError, ChannelKind, Request};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Smtp2goChannel;

impl Smtp2goChannel {
    pub fn from_config(_cfg: &BTreeMap<String, String>) -> Result<Self, ChannelError> {
        Ok(Self)
    }
}

impl AlertChannel for Smtp2goChannel {
    fn kind(&self) -> ChannelKind {
        ChannelKind::Smtp2go
    }

    fn build_requests(&self, _alert: &Alert) -> Result<Vec<Request>, ChannelError> {
        Ok(vec![])
    }
}
