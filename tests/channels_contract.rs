//! Suite de contrato dos canais (tickets #5 a #9): mesma forma para
//! todos — monta pedidos puros, envia por um `HttpPoster` fake em
//! memoria, confere URL/cabecalhos/corpo e a propagacao de falhas.

use esporo::channels::home_assistant::HomeAssistantChannel;
use esporo::channels::telegram::TelegramChannel;
use esporo::channels::lauda::LaudaChannel;
use esporo::channels::ntfy::NtfyChannel;
use esporo::channels::smtp2go::Smtp2goChannel;
use esporo::channels::{Alert, AlertChannel, AlertKind, ChannelError, ChannelKind};
use esporo::ports::{HttpPoster, TransportError};
use std::collections::BTreeMap;
use std::sync::Mutex;

type SentLog = Mutex<Vec<(String, Vec<(String, String)>, String)>>;

#[derive(Default)]
struct FakePoster {
    sent: SentLog,
    fail_status: Option<u16>,
    fail_transport: bool,
}

impl HttpPoster for FakePoster {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<u16, TransportError> {
        if self.fail_transport {
            return Err(TransportError("sem rede".into()));
        }
        self.sent
            .lock()
            .unwrap()
            .push((url.to_string(), headers.to_vec(), body.to_string()));
        Ok(self.fail_status.unwrap_or(200))
    }
}

fn cfg(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn alert() -> Alert {
    Alert {
        service: "gossnab".into(),
        kind: AlertKind::Down,
        at_unix: 1_767_000_000,
        detail: "confirmado por 2 de 3".into(),
    }
}

#[test]
fn home_assistant_monta_persistente_e_push() {
    let ch = HomeAssistantChannel::from_config(&cfg(&[
        ("ESPORO_HA_URL", "http://ha.local:8123"),
        ("ESPORO_HA_TOKEN", "tok-teste"),
        ("ESPORO_HA_NOTIFY_SERVICE", "mobile_app_telefone"),
    ]))
    .unwrap();
    assert_eq!(ch.kind(), ChannelKind::HomeAssistant);
    let reqs = ch.build_requests(&alert()).unwrap();
    assert_eq!(reqs.len(), 2);
    assert!(reqs[0]
        .url
        .ends_with("/api/services/persistent_notification/create"));
    assert!(reqs[1]
        .url
        .ends_with("/api/services/notify/mobile_app_telefone"));
    assert!(reqs[0]
        .headers
        .contains(&("Authorization".into(), "Bearer tok-teste".into())));
    let poster = FakePoster::default();
    ch.send(&alert(), &poster).unwrap();
    assert_eq!(poster.sent.lock().unwrap().len(), 2);
}

#[test]
fn home_assistant_sem_config_falha_sem_panico() {
    let ch = HomeAssistantChannel::from_config(&cfg(&[]));
    assert!(matches!(ch, Err(ChannelError::MissingConfig(_))));
}

#[test]
fn lauda_monta_compose_markdown() {
    let ch = LaudaChannel::from_config(&cfg(&[
        ("ESPORO_LAUDA_TOKEN", "tok"),
        ("ESPORO_ALERT_FROM", "esporo@2lp.in"),
        ("ESPORO_ALERT_TO", "lumen@exemplo"),
    ]))
    .unwrap();
    assert_eq!(ch.kind(), ChannelKind::Lauda);
    let reqs = ch.build_requests(&alert()).unwrap();
    assert_eq!(reqs[0].url, "https://lauda.lohn.in/compose");
    let v: serde_json::Value = serde_json::from_str(&reqs[0].body).unwrap();
    assert_eq!(v["subject"], "[Esporo] gossnab caiu");
    assert!(v["body"]
        .as_str()
        .unwrap()
        .contains("**[Esporo] gossnab caiu**"));
}

#[test]
fn smtp2go_aponta_para_caixa_externa() {
    let ch = Smtp2goChannel::from_config(&cfg(&[
        ("ESPORO_SMTP2GO_API_KEY", "chave-teste"),
        ("ESPORO_ALERT_FROM", "esporo@2lp.in"),
        ("ESPORO_ALERT_EXTERNAL_TO", "externa@exemplo"),
    ]))
    .unwrap();
    assert_eq!(ch.kind(), ChannelKind::Smtp2go);
    let reqs = ch.build_requests(&alert()).unwrap();
    assert_eq!(reqs[0].url, "https://api.smtp2go.com/v3/email/send");
    let v: serde_json::Value = serde_json::from_str(&reqs[0].body).unwrap();
    assert_eq!(v["to"][0], "externa@exemplo");
}

#[test]
fn ntfy_usa_topico_autenticado_e_prioridade_alta_na_queda() {
    let ch = NtfyChannel::from_config(&cfg(&[
        ("ESPORO_NTFY_URL", "https://ntfy.exemplo"),
        ("ESPORO_NTFY_TOPIC", "alertas-esporo"),
        ("ESPORO_NTFY_TOKEN", "tk_teste"),
    ]))
    .unwrap();
    assert_eq!(ch.kind(), ChannelKind::Ntfy);
    let reqs = ch.build_requests(&alert()).unwrap();
    assert_eq!(reqs[0].url, "https://ntfy.exemplo/alertas-esporo");
    assert!(reqs[0].headers.contains(&("Priority".into(), "5".into())));
}

#[test]
fn falha_de_status_e_de_transporte_propagam_sem_panico() {
    let ch = NtfyChannel::from_config(&cfg(&[
        ("ESPORO_NTFY_URL", "https://ntfy.exemplo"),
        ("ESPORO_NTFY_TOPIC", "t"),
        ("ESPORO_NTFY_TOKEN", "tk"),
    ]))
    .unwrap();
    let p500 = FakePoster {
        fail_status: Some(500),
        ..Default::default()
    };
    assert_eq!(ch.send(&alert(), &p500), Err(ChannelError::Status(500)));
    let psem = FakePoster {
        fail_transport: true,
        ..Default::default()
    };
    assert!(matches!(
        ch.send(&alert(), &psem),
        Err(ChannelError::Transport(_))
    ));
}

#[test]
fn telegram_monta_send_message() {
    let ch = TelegramChannel::from_config(&cfg(&[
        ("ESPORO_TELEGRAM_TOKEN", "bot-teste"),
        ("ESPORO_TELEGRAM_CHAT_ID", "12345"),
    ]))
    .unwrap();
    assert_eq!(ch.kind(), ChannelKind::Telegram);
    let reqs = ch.build_requests(&alert()).unwrap();
    assert_eq!(
        reqs[0].url,
        "https://api.telegram.org/botbot-teste/sendMessage"
    );
    let v: serde_json::Value = serde_json::from_str(&reqs[0].body).unwrap();
    assert_eq!(v["chat_id"], "12345");
}

