# Canais de alerta

Documento permanente do Esporo. Regras comuns a todos os canais
(tickets #5–#9):

- Cada canal monta seus pedidos HTTP de forma pura e envia pela
  porta `HttpPoster`; a mesma suíte de contrato
  (`tests/channels_contract.rs`) roda contra um fake em memória.
- Falha de um canal nunca bloqueia os outros: o despachante coleta
  o resultado por canal.
- Credenciais chegam por configuração (ambiente, na implantação);
  nenhum segredo em código, teste ou repo.
- O corpo do alerta é o mesmo texto em Markdown para todos.

## Home Assistant (#5)

- API REST oficial do HA: `POST /api/services/persistent_notification/create`
  (notificação persistente) e, se `ESPORO_HA_NOTIFY_SERVICE` estiver
  configurado, `POST /api/services/notify/<servico>` (push).
- Autenticação: Bearer token de longa duração (`ESPORO_HA_TOKEN`),
  base em `ESPORO_HA_URL`. Aceite ao vivo só na implantação.

## Lauda (#6)

- E-mail em Markdown via `POST /compose` da API do Lauda (`{from, to, subject, body}`), sempre em Markdown, nunca HTML pronto; o Papeli renderiza o papel timbrado no servidor.
- Base `ESPORO_LAUDA_URL` (padrao `https://lauda.lohn.in`, HTTPS padrao, nunca portas internas), Bearer em `ESPORO_LAUDA_TOKEN`, remetente/destinatario em `ESPORO_ALERT_FROM`/`ESPORO_ALERT_TO`. Aceite ao vivo so na implantacao (o token de servico do Lauda tem historico de 401; nada de gerar token no escuro).

## smtp2go → caixa externa (#7)

- Envio direto dos esporos pela API HTTP oficial do smtp2go (`POST https://api.smtp2go.com/v3/email/send`), sem passar pelo Lauda nem pelo obizero.
- Destino: a caixa externa de alerta (`ESPORO_ALERT_EXTERNAL_TO`) — decisao da Lumen: sem o Lauda, a mensagem para o Lauda nunca chegaria. Chave em `ESPORO_SMTP2GO_API_KEY`, remetente em `ESPORO_ALERT_FROM`; a conta smtp2go e implantacao via env, nao decisao de desenvolvimento.

## ntfy (#8)

- Push no Android via ntfy autohospedado no obione (stack do tulipa-infra#141): POST simples no topico com cabecalhos Title/Priority/Tags e Bearer token.
- Prioridade 5 em queda e em silencio de par, 4 em lembrete, 3 em recuperacao. Base em `ESPORO_NTFY_URL`, topico em `ESPORO_NTFY_TOPIC`, token em `ESPORO_NTFY_TOKEN`; o app no Android e implantacao, nao decisao de desenvolvimento.

## Bot de Telegram (#9)

- Segundo push, por caminho totalmente independente do ntfy: envio direto dos esporos a API do bot (`POST https://api.telegram.org/bot<token>/sendMessage`) com `chat_id` e o texto Markdown comum.
- O token faz parte da URL por desenho da API do Telegram; ele chega por `ESPORO_TELEGRAM_TOKEN` (ambiente/cofre na implantacao), nunca em repo. `ESPORO_TELEGRAM_CHAT_ID` define a conversa destino; criar o bot e implantacao, nao decisao de desenvolvimento.
