//! Canais de alerta (tickets #5 a #9). Esqueleto da fase 4 do #5:
//! os tipos comuns e o contrato; os canais chegam um por ticket.

pub mod home_assistant;

use crate::ports::{HttpPoster, TransportError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    HomeAssistant,
    Lauda,
    Smtp2go,
    Ntfy,
    Telegram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Down,
    Recovered,
    Reminder,
    PeerSilent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub service: String,
    pub kind: AlertKind,
    pub at_unix: i64,
    pub detail: String,
}

impl Alert {
    pub fn title(&self) -> String {
        String::new()
    }

    pub fn body_markdown(&self) -> String {
        String::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelError {
    Transport(String),
    Status(u16),
    MissingConfig(String),
}

impl From<TransportError> for ChannelError {
    fn from(e: TransportError) -> Self {
        ChannelError::Transport(e.0)
    }
}

pub trait AlertChannel {
    fn kind(&self) -> ChannelKind;
    fn build_requests(&self, alert: &Alert) -> Result<Vec<Request>, ChannelError>;
    fn send(&self, alert: &Alert, poster: &dyn HttpPoster) -> Result<(), ChannelError> {
        for req in self.build_requests(alert)? {
            let status = poster.post(&req.url, &req.headers, &req.body)?;
            if !(200..300).contains(&status) {
                return Err(ChannelError::Status(status));
            }
        }
        Ok(())
    }
}

pub fn required(
    cfg: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Result<String, ChannelError> {
    cfg.get(key)
        .cloned()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ChannelError::MissingConfig(key.to_string()))
}
