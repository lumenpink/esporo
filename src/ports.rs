//! Portas (GOST-27): o dominio nao faz I/O. Relogio e rede vivem atras
//! destas traits; adaptadores reais em `adapters`, fakes em memoria
//! nos testes de contrato.

/// Relogio injetavel: segundos desde a epoch Unix.
pub trait Clock {
    fn now_unix(&self) -> i64;
}

/// Relogio do sistema (adaptador fino sobre `std::time`).
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

/// Resposta crua de uma sonda HTTP, antes da validacao de contrato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawResponse {
    pub status: u16,
    pub body: String,
}

/// Falha de transporte ao executar a sonda (DNS, conexao, timeout...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(pub String);

/// Porta de rede da sonda: executa um GET e devolve a resposta crua.
pub trait HealthFetcher {
    fn fetch(&self) -> Result<RawResponse, TransportError>;
}

/// Porta de emissao HTTP generica (canais de alerta): POST com corpo e
/// cabecalhos ja montados pelo dominio; devolve o status HTTP.
pub trait HttpPoster {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<u16, TransportError>;
}
