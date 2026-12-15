//! Canais de alerta (tickets #5 a #9).
//!
//! Cada canal monta seus pedidos HTTP de forma pura (`build_requests`)
//! e envia atraves da porta `HttpPoster`. Falha de um canal nunca
//! bloqueia os outros: quem despacha coleta os resultados por canal.
//! Credenciais chegam por configuracao (ambiente, na implantacao);
//! nada de segredo em codigo ou em teste.

pub mod home_assistant;
pub mod lauda;
pub mod ntfy;
pub mod smtp2go;
pub mod telegram;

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

/// Alerta confirmado (pelo quorum) pronto para despacho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub service: String,
    pub kind: AlertKind,
    pub at_unix: i64,
    pub detail: String,
}

impl Alert {
    pub fn title(&self) -> String {
        match self.kind {
            AlertKind::Down => format!("[Esporo] {} caiu", self.service),
            AlertKind::Recovered => format!("[Esporo] {} voltou", self.service),
            AlertKind::Reminder => format!("[Esporo] {} segue caido", self.service),
            AlertKind::PeerSilent => format!("[Esporo] esporo {} em silencio", self.service),
        }
    }

    /// Corpo em Markdown (o mesmo texto serve a todos os canais).
    pub fn body_markdown(&self) -> String {
        format!(
            "**{}**\n\n- Servico/no: `{}`\n- Instante (unix): {}\n- Detalhe: {}",
            self.title(),
            self.service,
            self.at_unix,
            self.detail
        )
    }
}

/// Pedido HTTP ja montado por um canal.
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

/// Contrato comum dos canais.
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

/// Le um valor de configuracao de um mapa (ambiente injetado),
/// devolvendo erro de configuracao ausente em vez de panico.
pub fn required(
    cfg: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Result<String, ChannelError> {
    cfg.get(key)
        .cloned()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ChannelError::MissingConfig(key.to_string()))
}

/// Despacha o alerta por todos os canais, coletando o resultado
/// por canal: a falha de um nunca bloqueia os demais (ticket #10).
pub fn dispatch(
    alert: &Alert,
    channels: &[Box<dyn AlertChannel>],
    poster: &dyn HttpPoster,
) -> Vec<(ChannelKind, Result<(), ChannelError>)> {
    channels
        .iter()
        .map(|ch| (ch.kind(), ch.send(alert, poster)))
        .collect()
}
