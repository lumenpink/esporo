# Contêiner do Esporo

Documento permanente do Esporo (ticket #21).

## Imagem

- `Dockerfile` multi-stage, no padrão dos serviços irmãos da
  fábrica (ex.: trama):
  - **builder**: `rust:1-bookworm`, compila o binário `esporo`
    em release a partir do contexto completo do repo.
  - **runtime**: `debian:bookworm-slim`, só com o binário,
    `ca-certificates` (as sondas e os canais falam HTTPS) e
    `curl` (cliente do healthcheck).
- Nenhum passo baixa nem instala nada em tempo de execução do
  serviço; a instalação de pacotes acontece só na construção da
  imagem, como nos irmãos.

## Processo

- Usuário dedicado `esporo`, uid 1000, sem login; o processo
  nunca roda como root (`USER 1000:1000`).
- `ENTRYPOINT` é o próprio binário. Configuração 100% por
  variáveis de ambiente `ESPORO_*` (ver `src/main.rs` e
  `docs/dev/canais.md`); nenhum segredo entra na imagem.
- Sem configuração obrigatória: com zero variáveis, o nó sobe,
  registra os canais desligados e sonda em loop.
- Exceção deliberada (v1.1, ticket #28): `ESPORO_TARGETS`
  presente mas inválido **aborta a subida** com `ERR_CONFIG`
  ruidoso — configuração de alvo não tem fallback silencioso.
  Formato e contratos em `docs/dev/contrato-sonda.md`.

## Rede e saúde

- `EXPOSE 8471`: a mesma porta serve o heartbeat entre pares e
  o `GET /healthz` (`200 OK`, sem autenticação), como declara o
  `.gost/delivery.toml`.
- `HEALTHCHECK` consulta `http://127.0.0.1:8471/healthz` com
  `curl`, no espírito do healthcheck que o Gossnab já usa no
  compose dele.

## Pipeline da imagem (ticket #26)

- A imagem é construída e publicada por um workflow dedicado,
  `.github/workflows/image.yml`, **só no GitHub** — o mesmo
  desenho que a família `gost-ci` usa pra publicar no GHCR
  (workflow `build-images.yml` deles, ticket #66):
  - guarda `if: github.server_url == 'https://github.com'` no
    job, pra Forgejo nunca executar este arquivo pelo fallback;
  - `permissions: contents: read` + `packages: write`, com
    login no GHCR pelo **GITHUB_TOKEN** do próprio Actions —
    nenhuma credencial pessoal, nenhum segredo de repo;
  - `docker/setup-buildx-action` + `docker/build-push-action`
    sobre o `Dockerfile` da raiz.
- Gatilhos:
  - `pull_request` pra main: constrói a imagem como **check**,
    sem publicar (`push: false`) — PR vermelho se o Dockerfile
    quebrar;
  - `push` na main: constrói e **publica**;
  - `workflow_dispatch`: republicação manual sob demanda.
- Tag publicada: `ghcr.io/lumenpink/esporo:<VERSÃO>-<sha-curto>`,
  onde `<VERSÃO>` é o conteúdo do arquivo `VERSION` (calculado
  pelo cccp) e `<sha-curto>` são os 7 primeiros caracteres do
  commit. Tag imutável e rastreável por construção. **Nada de
  `:latest`** (GOST): quem consome fixa a tag exata.
- O canônico `.forgejo/workflows/ci.yml` segue intocado e sem
  job de imagem: publicar no GHCR a partir da Forgejo exigiria
  uma credencial pessoal como segredo, enquanto no GitHub o
  GITHUB_TOKEN resolve — e o GHCR é o destino justamente pela
  leitura pública/anônima das imagens da fábrica.
- O pacote é público: qualquer um puxa a tag publicada sem
  autenticação (`docker pull ghcr.io/lumenpink/esporo:<tag>`),
  como nas imagens `gost-ci-*`.

## Fora deste repo

- Não há `compose.yaml` aqui: os repositórios irmãos não
  carregam a stack, e a stack de verdade (um esporo por obi,
  identidade por configuração) mora no tulipa-infra#140, que
  também guarda os aceites ao vivo da imagem.
