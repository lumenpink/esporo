# Contrato da sonda e máquina de estados

Documento permanente do Esporo (a especificação vive aqui, não em
arquivo por ticket — GOSPLAN-005).

## Contrato do alvo (v1: Gossnab)

- `GET /healthz` responde **200** com corpo **`OK`**, sem autenticação
  (confirmado no código do Gossnab em 2026-12-14).
- Status diferente, corpo diferente ou falha de transporte = falha.
- A validação do contrato é do domínio; o adaptador de rede devolve
  status e corpo crus pela porta `HealthFetcher`.

## Máquina de estados (por nó observador)

- Intervalo de sondagem: 60 s (configurável), timeout curto.
- **3 falhas seguidas** → transição para `Down`.
- **2 sucessos seguidos** → transição para `Up`.
- Sucesso zera a contagem de falhas e vice-versa: piscada isolada
  não gera evento.
- Toda transição gera uma linha de log estruturada (JSON) com
  instante, serviço, estado anterior e novo estado.

## Portas (GOST-27)

- `Clock` — relógio injetável.
- `HealthFetcher` — GET cru do alvo.
- `HttpPoster` — POST genérico usado pelos canais (tickets #5–#9).

O domínio não faz I/O: adaptadores reais em `src/adapters.rs`,
fakes em memória nas suítes de contrato em `tests/`.
