//! Alvos vigiados e seus contratos (ticket #28).
//!
//! Na v1 o alvo era unico (Gossnab) e o contrato vivia fixo no
//! codigo (`200` + corpo `OK`). A v1.1 torna alvo e contrato dado
//! de configuracao: `ESPORO_TARGETS` lista os alvos e cada um traz
//! o seu contrato (status esperado + contrato de corpo), porque
//! cada servico responde a saude do seu jeito — conferir a tabela
//! em `docs/dev/contrato-sonda.md`.
//!
//! A validacao acontece na borda, no parse (parse, don't
//! validate): quem recebe um `Target` recebe um alvo valido.
//! Configuracao invalida e hard fail ruidoso (`ERR_CONFIG`),
//! nunca fallback silencioso (GOST 2.3/2.4).

use crate::ports::RawResponse;
use std::collections::BTreeMap;
use std::fmt;

/// Contrato de corpo de um alvo, resolvido no parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyContract {
    /// So o status julga (ex.: Home Assistant, 401 sem token).
    StatusOnly,
    /// O corpo, apos `trim`, e igual ao esperado (ex.: `OK`, `ok`).
    Exact(String),
    /// O corpo contem o trecho (ex.: `"pass"`, `"healthy":true`).
    Contains(String),
}

/// Um alvo vigiado, ja validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub url: String,
    pub status: u16,
    pub body: BodyContract,
    /// No que hospeda o alvo; fora do conjunto de nos = externo.
    pub host_node: String,
}

impl Target {
    /// Julga a resposta crua contra o contrato do alvo.
    pub fn accepts(&self, resp: &RawResponse) -> bool {
        if resp.status != self.status {
            return false;
        }
        match &self.body {
            BodyContract::StatusOnly => true,
            BodyContract::Exact(want) => resp.body.trim() == want,
            BodyContract::Contains(needle) => resp.body.contains(needle.as_str()),
        }
    }
}

/// Erro de configuracao: a subida aborta com este codigo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ERR_CONFIG: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

fn err(msg: impl Into<String>) -> ConfigError {
    ConfigError(msg.into())
}

/// Parse de um `ESPORO_TARGETS`: alvos separados por `;`, cada um
/// como `nome|url|status|trecho|no_hospedeiro`. O trecho comeca
/// com `=` para igualdade de corpo, e contencao sem o prefixo e
/// vazio para so-status.
pub fn parse_targets(spec: &str) -> Result<Vec<Target>, ConfigError> {
    if spec.trim().is_empty() {
        return Err(err("ESPORO_TARGETS vazio"));
    }
    let mut out: Vec<Target> = Vec::new();
    for seg in spec.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            return Err(err("ESPORO_TARGETS com segmento vazio"));
        }
        let fields: Vec<&str> = seg.split('|').collect();
        if fields.len() != 5 {
            return Err(err(format!(
                "alvo '{seg}': esperados 5 campos (nome|url|status|trecho|no_hospedeiro), vieram {}",
                fields.len()
            )));
        }
        let name = fields[0].trim();
        let url = fields[1].trim();
        let status_raw = fields[2].trim();
        let trecho = fields[3].trim();
        let host_node = fields[4].trim();
        if name.is_empty() {
            return Err(err(format!("alvo '{seg}': nome vazio")));
        }
        if url.is_empty() {
            return Err(err(format!("alvo '{name}': url vazia")));
        }
        if host_node.is_empty() {
            return Err(err(format!("alvo '{name}': no hospedeiro vazio")));
        }
        let status: u16 = status_raw.parse().map_err(|_| {
            err(format!(
                "alvo '{name}': status '{status_raw}' nao e numerico"
            ))
        })?;
        if !(100..=599).contains(&status) {
            return Err(err(format!(
                "alvo '{name}': status {status} fora da faixa 100-599"
            )));
        }
        let body = if trecho.is_empty() {
            BodyContract::StatusOnly
        } else if let Some(rest) = trecho.strip_prefix('=') {
            if rest.is_empty() {
                return Err(err(format!("alvo '{name}': trecho '=' sem corpo esperado")));
            }
            BodyContract::Exact(rest.to_string())
        } else {
            BodyContract::Contains(trecho.to_string())
        };
        if out.iter().any(|t| t.name == name) {
            return Err(err(format!("nome de alvo duplicado: '{name}'")));
        }
        out.push(Target {
            name: name.to_string(),
            url: url.to_string(),
            status,
            body,
            host_node: host_node.to_string(),
        });
    }
    Ok(out)
}

/// O alvo unico do legado (v1): Gossnab, `200` + corpo `OK`.
pub fn legacy_target(url: &str, host_node: &str) -> Target {
    Target {
        name: "gossnab".to_string(),
        url: url.to_string(),
        status: 200,
        body: BodyContract::Exact("OK".to_string()),
        host_node: host_node.to_string(),
    }
}

/// Resolve a lista de alvos a partir da configuracao do ambiente.
///
/// - `ESPORO_TARGETS` definido: e a lista, e a unica fonte.
/// - `ESPORO_TARGETS` junto do legado (`ESPORO_TARGET_URL` ou
///   `ESPORO_TARGET_HOST_NODE`): hard fail — um so padrao por
///   responsabilidade (unicidade canonica, GOST 2.4).
/// - Sem `ESPORO_TARGETS`: o legado forma o alvo unico, com os
///   padroes da v1.
pub fn resolve_targets(cfg: &BTreeMap<String, String>) -> Result<Vec<Target>, ConfigError> {
    let legacy_present =
        cfg.contains_key("ESPORO_TARGET_URL") || cfg.contains_key("ESPORO_TARGET_HOST_NODE");
    if let Some(spec) = cfg.get("ESPORO_TARGETS") {
        if legacy_present {
            return Err(err(
                "ESPORO_TARGETS definido junto de ESPORO_TARGET_URL/ESPORO_TARGET_HOST_NODE: um so padrao por responsabilidade",
            ));
        }
        return parse_targets(spec);
    }
    let url = cfg
        .get("ESPORO_TARGET_URL")
        .map(String::as_str)
        .unwrap_or("https://gossnab.2lp.in/healthz");
    let host_node = cfg
        .get("ESPORO_TARGET_HOST_NODE")
        .map(String::as_str)
        .unwrap_or("obizero");
    if url.trim().is_empty() {
        return Err(err("ESPORO_TARGET_URL vazio"));
    }
    if host_node.trim().is_empty() {
        return Err(err("ESPORO_TARGET_HOST_NODE vazio"));
    }
    Ok(vec![legacy_target(url, host_node)])
}
