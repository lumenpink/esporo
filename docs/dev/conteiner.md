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

## Rede e saúde

- `EXPOSE 8471`: a mesma porta serve o heartbeat entre pares e
  o `GET /healthz` (`200 OK`, sem autenticação), como declara o
  `.gost/delivery.toml`.
- `HEALTHCHECK` consulta `http://127.0.0.1:8471/healthz` com
  `curl`, no espírito do healthcheck que o Gossnab já usa no
  compose dele.

## Fora deste repo

- Não há `compose.yaml` aqui: os repositórios irmãos não
  carregam a stack, e a stack de verdade (um esporo por obi,
  identidade por configuração) mora no tulipa-infra#140, que
  também guarda os aceites ao vivo da imagem.
