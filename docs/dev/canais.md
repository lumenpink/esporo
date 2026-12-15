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
