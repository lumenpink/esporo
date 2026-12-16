# CI e espelho no GitHub

Contrato permanente de como a CI do Esporo se divide entre as duas
forjas. Nasce da onda 1 da CI externa, ticket #22.

## Canônica

A forja canônica é a Gambi (`gambi.2lp.in/lumen/esporo`): tickets, PRs,
ciclo cccp e merges nascem e fecham lá. O GitHub
(`github.com/lumenpink/esporo`) é espelho público (vitrine) e runner
externo de checks, alimentado por push mirror da Gambi
(`sync_on_commit`, sem erro). Issues e PRs vivem na Gambi. Há também um
segundo espelho, só de vitrine, no Codeberg — sem CI.

## Workflows

- `.forgejo/workflows/ci.yml` — workflow canônico da Gambi. Roda os jobs
  de conformidade (`cccp hook --install`, format check condicional e
  `cccp check --strict`) e de código (`cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` e `cargo test`) dentro da
  imagem hermética `gambi.2lp.in/lumen/gost-ci-rust:latest`. Não muda
  neste ciclo.
- `.github/workflows/ci.yml` — espelho de checks pro GitHub Actions.
  Contém **os mesmos dois jobs** do canônico (conformidade e código),
  sem segredos e sem nenhum job de publicação ou deploy (publicar
  continua exclusivo de casa). Diferenças admitidas em relação ao
  canônico:
  - a imagem é `ghcr.io/lumenpink/gost-ci-rust:latest` — a mesma imagem
    da família gost-ci, publicada no GHCR com pull anônimo;
  - cada job tem a guarda `if: github.server_url == 'https://github.com'`:
    se a Forgejo ler este arquivo pelo fallback, os jobs são pulados sem
    custo, e a CI da Gambi não duplica;
  - logo depois do checkout, um passo extra registra o workspace como
    `safe.directory` do git (`git config --global --add
    safe.directory "$GITHUB_WORKSPACE"`): em job de contêiner no GitHub
    Actions, o registro que o `actions/checkout` faz vale só pra HOME
    temporária dele, e sem este passo o git do contêiner recusa o
    workspace por dubious ownership — foi a causa da falha do primeiro
    run do piloto do iranse (ticket #17 dele);
  - no `env:` do job de conformidade, só `no_proxy` em minúsculas, sem
    o `NO_PROXY` que o canônico traz junto: o compilador de workflows
    do GitHub trata chaves de `env` sem distinguir maiúsculas de
    minúsculas e rejeita o arquivo inteiro com o par presente — foi a
    causa da falha dos primeiros runs do Esporo no Actions (ticket
    #22), diagnosticada por bisect. A Forgejo aceita o par, e o
    canônico o mantém.

## Regra de sincronia

Quem muda um dos dois jobs muda os dois arquivos no mesmo ciclo,
mantendo passos, comandos e ordem idênticos — fora as diferenças
admitidas acima (host da imagem, a guarda, o passo de
`safe.directory` e o `env` só com `no_proxy`). O contrato é afirmado
por teste estático em `tests/github_ci_contract.rs`.

## Registro

Onda 1 executada no ticket #22 (2026-12-15): repo criado no GitHub,
push mirrors (GitHub e Codeberg) sincronizando com heads idênticos,
Actions habilitado desde a criação. Os primeiros runs do Actions
falharam sem criar job nenhum (arquivo rejeitado pelo par
`no_proxy`/`NO_PROXY` no `env`); a correção entrou no mesmo ticket,
com a armadilha registrada neste contrato e afirmada no teste
estático. As provas (SHAs e links dos runs) ficam nos laudos e nos
comentários de fechamento do ticket #22.
