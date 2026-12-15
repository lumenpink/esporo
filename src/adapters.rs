//! Adaptadores reais das portas (I/O). Ficam na borda; o dominio nao
//! conhece este modulo.

use crate::ports::{HealthFetcher, HttpPoster, RawResponse, TransportError};
use std::time::Duration;

/// Sonda HTTP(S) via ureq, com verificacao de certificado da plataforma.
pub struct UreqFetcher {
    url: String,
    timeout: Duration,
}

impl UreqFetcher {
    pub fn new(url: impl Into<String>, timeout: Duration) -> Self {
        Self {
            url: url.into(),
            timeout,
        }
    }
}

impl HealthFetcher for UreqFetcher {
    fn fetch(&self) -> Result<RawResponse, TransportError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .build()
            .into();
        // Erros de status (4xx/5xx) viram Ok aqui: quem julga o contrato
        // e o dominio, nao o transporte.
        let mut resp = agent
            .get(&self.url)
            .config()
            .http_status_as_error(false)
            .build()
            .call()
            .map_err(|e| TransportError(e.to_string()))?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| TransportError(e.to_string()))?;
        Ok(RawResponse { status, body })
    }
}

/// POST HTTP(S) generico via ureq (canais de alerta).
pub struct UreqPoster {
    timeout: Duration,
}

impl UreqPoster {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl HttpPoster for UreqPoster {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<u16, TransportError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(self.timeout))
            .build()
            .into();
        let mut req = agent.post(url).config().http_status_as_error(false).build();
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let resp = req.send(body).map_err(|e| TransportError(e.to_string()))?;
        Ok(resp.status().as_u16())
    }
}
