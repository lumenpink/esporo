# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Múltiplos alvos com contrato por alvo (ticket #28): `ESPORO_TARGETS` lista os alvos vigiados (`nome|url|status|trecho|no_hospedeiro`, separados por `;`) e cada alvo tem contrato próprio — status esperado + corpo igual (`=OK`, `=ok`), contido (`"pass"`, `"healthy":true`, `BANCA //`) ou só status (Home Assistant pelo 401 sem token) — com máquina de estados, quórum 2 de 3, classificação e lembrete independentes por alvo. O heartbeat passa a publicar o mapa de estado por alvo (lendo o formato antigo como `gossnab` na transição) e hospedeiro externo (Banca, Cloudflare) nunca classifica como queda de host. Configuração inválida aborta a subida com `ERR_CONFIG`; `ESPORO_TARGETS` junto do legado de alvo único é hard fail, e o legado sozinho preserva o comportamento da v1. Contratos permanentes em `docs/dev/contrato-sonda.md` e `docs/dev/quorum.md`; suíte em `tests/targets_contract.rs` com as fixtures dos corpos reais conferidos em 2026-12-17.

### Added
- Pipeline da imagem no GHCR (ticket #26): workflow dedicado `.github/workflows/image.yml`, só no GitHub (guarda de `github.server_url`), que constrói a imagem do `Dockerfile` como check em PR e publica em `ghcr.io/lumenpink/esporo:<VERSÃO>-<sha-curto>` em push na main, com login pelo `GITHUB_TOKEN` (`packages: write`) — mesmo desenho do `build-images.yml` da família gost-ci. Sem tag flutuante proibida pela GOST. Contrato permanente em `docs/dev/conteiner.md` e contrato estático em `tests/image_ci_contract.rs`; o canônico da Forgejo segue sem job de imagem.

### Fixed
- Espelho de checks no GitHub (ticket #22): removida a chave `NO_PROXY` do `env:` do job de conformidade no `.github/workflows/ci.yml` — o compilador de workflows do GitHub trata chaves de `env` sem distinguir maiúsculas de minúsculas e rejeitava o arquivo inteiro com o par `no_proxy`/`NO_PROXY` presente (runs falhando em 0s, sem jobs). O espelho fica só com `no_proxy` em minúsculas; o workflow canônico da Forgejo mantém o par. Contrato e teste estático atualizados.

### Added
- CI externa no GitHub, onda 1 (ticket #22): espelho público `lumenpink/esporo` alimentado por push mirror da Gambi e workflow `.github/workflows/ci.yml` só de checks (jobs de conformidade e de código espelhados do canônico, imagem `ghcr.io/lumenpink/gost-ci-rust:latest`, guarda de `github.server_url` e passo de `safe.directory`); publish/deploy continuam exclusivos da Gambi. Contrato permanente em `docs/dev/ci-e-espelho-github.md` e contrato estático em `tests/github_ci_contract.rs`.

### Added
- Conteinerização (ticket #21): `Dockerfile` multi-stage (builder Rust em release, runtime debian slim), processo como usuário não-root dedicado (uid 1000), `EXPOSE 8471` e `HEALTHCHECK` em `/healthz`; contrato estático da imagem em `tests/container_contract.rs` e desenho em `docs/dev/conteiner.md`. Sem `compose.yaml` no repo — a stack de implantação mora no tulipa-infra#140.

### Added
- Política de alerta (ticket #10): um aviso por borda confirmada, lembrete configurável em queda longa e janela de silêncio configurável (22h–06h) com registro imediato e entrega empurrada ao fim da janela; despacho integrado no loop (quórum → política → todos os canais, emissor único por canal).

### Added
- Canal bot de Telegram (ticket #9): segundo push por caminho independente, via sendMessage da API do bot, com token apenas por configuração.

### Added
- Canal ntfy (ticket #8): push no Android via ntfy autohospedado no obione, com tópico autenticado e prioridade por tipo de alerta.

### Added
- Canal direto smtp2go → caixa externa (ticket #7): envio de e-mail pelos esporos sem depender do Lauda, via API HTTP do smtp2go.

### Added
- Canal Lauda (ticket #6): e-mail de alerta em Markdown via POST /compose da API do Lauda, com credencial apenas por configuração.

### Added
- Canal Home Assistant (ticket #5): notificação persistente e push opcional via API REST do HA, pedidos puros e envio pela porta HttpPoster.

### Added
- Heartbeat cruzado, quórum 2 de 3 e classificação de incidentes (ticket #4): cada esporo serve e lê heartbeats, confirma por quórum e classifica serviço/host/observador; emissor único por canal com failover.

### Added
- Fundação do repositório: README com o desenho do monitoramento triangulado.
- Adequação à governança Lilya 2.3.0 (`.cccprc`, `.gost/profile.toml`, `.gost/metadata.json`, `.gost/delivery.toml`).
- Montagem normativa gerada pelo cccp versionada: `.gost/GOST.md` e `.gost/rules.toml` (Lilya 2.3.0).
- Licença do código: GPL-3.0 (decisão da Lumen, 2026-12-14); banner institucional em `site/assets/banner.png` sob CC-BY-SA-4.0 (`LICENSE-MEDIA`).
- CI de conformidade em `.forgejo/workflows/ci.yml` (imagem hermética `gost-ci-rust`, auditoria `cccp check --strict`); a CI de código nasce com o primeiro `Cargo.toml` (ticket #3).
- Fechamento do Dia Zero (ticket #1) com laudo de quatro seções na fase 9.
- Fechamento do ticket #21 (conteinerização) com laudo na fase 9.
- Fechamento do ticket #10 (política de alerta) com laudo na fase 9.
- Fechamento do ticket #9 com laudo na fase 9.
- Fechamento do ticket #8 com laudo na fase 9.
- Fechamento do ticket #7 com laudo na fase 9.
- Fechamento do ticket #6 com laudo na fase 9.
- Fechamento do ticket #3 (sonda do Gossnab) com laudo na fase 9.
- Fechamento do ticket #4 (quórum) com laudo na fase 9.
- Fechamento do ticket #5 com laudo na fase 9.
- Fechamento do ticket #22 (CI externa no GitHub, onda 1) com laudo na fase 9.
- Correção do ticket #22 (par `no_proxy`/`NO_PROXY` no `env` do espelho) com laudo na fase 9.
- Fechamento do ticket #26 (pipeline da imagem no GHCR) com laudo na fase 9.
