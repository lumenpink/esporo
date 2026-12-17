# Contrato da sonda e máquina de estados

Documento permanente do Esporo (a especificação vive aqui, não em
arquivo por ticket — GOSPLAN-005).

## Da v1 ao contrato por alvo (v1.1, ticket #28)

Na v1 havia um único alvo (o Gossnab) e um contrato fixo no código:
`200` + corpo `OK`. A conferência das sondas de 2026-12-17 mostrou
que quase nenhum outro serviço cumpre esse contrato — cada um
responde a saúde do seu jeito. A v1.1 torna o contrato **dado de
configuração por alvo**: status esperado + contrato de corpo.

## Configuração dos alvos

`ESPORO_TARGETS`: alvos separados por `;`, cada um no formato

```
nome|url|status|trecho|no_hospedeiro
```

- `nome` — identidade do alvo nos logs, no heartbeat e nos alertas.
  Único na lista; duplicado é erro de configuração.
- `url` — URL sondada a cada ciclo.
- `status` — status HTTP esperado (número, 100–599).
- `trecho` — contrato de corpo, sem ambiguidade:
  - vazio: só o status julga;
  - começando com `=`: o corpo, após `trim`, é **igual** ao resto
    (ex.: `=OK`, `=ok`);
  - qualquer outro valor: o corpo **contém** o trecho
    (ex.: `"pass"`, `"healthy":true`, `BANCA //`).
- `no_hospedeiro` — nó que hospeda o alvo, usado na classificação
  (serviço × host). Valor fora do conjunto de nós = hospedeiro
  externo (ex.: `externo` pra Banca).

O modo do contrato é resolvido uma vez, no parse da borda
(parse, don't validate): o domínio recebe um `Target` já válido.

### Fail-fast (GOST §2.3 e §2.4)

- Configuração inválida aborta a subida com `ERR_CONFIG` ruidoso,
  nomeando o alvo e o campo: campo faltando, status não numérico ou
  fora da faixa, nome duplicado, nome/url/hospedeiro vazios. Nada de
  fallback silencioso nem de alvo "mais ou menos" aceito.
- `ESPORO_TARGETS` e o legado (`ESPORO_TARGET_URL` /
  `ESPORO_TARGET_HOST_NODE`) definidos ao mesmo tempo = hard fail:
  um só padrão por responsabilidade (unicidade canônica).

### Legado de alvo único

Sem `ESPORO_TARGETS`, o comportamento da v1 fica intacto:
`ESPORO_TARGET_URL` (padrão: healthz do Gossnab) e
`ESPORO_TARGET_HOST_NODE` (padrão: `obizero`) formam o alvo único
`gossnab`, com o contrato histórico `200` + corpo igual a `OK`.

## Alvos da implantação (sondas conferidas em 2026-12-17)

| Alvo | URL de sonda | Vivo quando | Hospeda |
|---|---|---|---|
| Gossnab | `https://gossnab.lohn.in/healthz` | 200 + corpo `OK` | obizero |
| Lauda | `https://lauda.lohn.in/healthz` | 200 + corpo `ok` | obizero |
| Gambi | `https://gambi.2lp.in/api/healthz` | 200 + corpo contém `"pass"` | obizero |
| Home Assistant | `https://home.lohn.in/api/` | **401 sem token** | obizero |
| Trama | `https://trama.2lp.in/healthz` | 200 + corpo `ok` | obizero |
| ntfy | `https://ntfy.2lp.in/v1/health` | 200 + corpo contém `"healthy":true` | obione |
| Banca | `https://banca.2lp.in/` | 200 + corpo contém `BANCA //` | externo (Cloudflare/Worker) |

Notas por alvo:

- **Home Assistant**: a sonda é sem token, de propósito — 401 prova
  que o core responde e desacopla a sonda da credencial do canal de
  alerta. Se o token do canal revogar, a sonda não grita "HA caído".
- **Banca**: site estático em Worker na Cloudflare; a sonda vigia a
  vitrine pública, não a saúde de um app. Queda dela é incidente de
  terceiro e nunca entra na conta de "host caiu" de um obi.
- **Gambi**: `/api/healthz` prova processo + DB + cache, não prova
  git servindo. Suficiente pra v1.1.
- **Trama**: o healthz é do processo e não resolve tenant; tenant
  como alvo separado é assunto de v1.2.

Em `ESPORO_TARGETS`, a lista acima é:

```
gossnab|https://gossnab.lohn.in/healthz|200|=OK|obizero;lauda|https://lauda.lohn.in/healthz|200|=ok|obizero;gambi|https://gambi.2lp.in/api/healthz|200|"pass"|obizero;home_assistant|https://home.lohn.in/api/|401||obizero;trama|https://trama.2lp.in/healthz|200|=ok|obizero;ntfy|https://ntfy.2lp.in/v1/health|200|"healthy":true|obione;banca|https://banca.2lp.in/|200|BANCA //|externo
```

## Máquina de estados (por nó observador, por alvo)

- Intervalo de sondagem: 60 s (configurável), timeout curto — os
  mesmos limiares pra todos os alvos na v1.1.
- **3 falhas seguidas** → transição para `Down`.
- **2 sucessos seguidos** → transição para `Up`.
- Sucesso zera a contagem de falhas e vice-versa: piscada isolada
  não gera evento.
- Cada alvo tem a sua máquina: a queda de um não vaza pro estado
  de outro.
- Toda transição gera uma linha de log estruturada (JSON) com
  instante, serviço (nome do alvo), estado anterior e novo estado.
- Falha de transporte (DNS, conexão, timeout) conta como falha.

## Portas (GOST-27)

- `Clock` — relógio injetável.
- `HealthFetcher` — GET cru do alvo; quem julga o contrato é o
  domínio, não o transporte (status 4xx/5xx chegam como resposta).
- `HttpPoster` — POST genérico usado pelos canais (tickets #5–#9).

O domínio não faz I/O: adaptadores reais em `src/adapters.rs`,
fakes em memória nas suítes de contrato em `tests/`.
