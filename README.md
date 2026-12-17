# Esporo

**Esporo** — nome em homenagem à paródia do Spawn nas Meninas Superpoderosas — é o agente de monitoramento contínuo da infra autohospedada do ecossistema Tulipa. Cada nó monitor é um esporo: pequeno, resistente, espalhado.

## Desenho

- Um esporo em cada obi (obizero, obione, obitwo): o mesmo binário Rust, só muda a identidade do nó na configuração.
- Cada esporo sonda os serviços vigiados e troca heartbeat com os outros dois.
- Alerta confirmado só com concordância de **2 de 3**. Divergência solitária é problema do observador, não do serviço.
- Classificação do incidente: serviço caiu (host vivo), host caiu (tudo mudo visto de fora) ou observador com problema.

## Alvos vigiados

- Primeiro alvo: **Gossnab** — sonda `GET https://gossnab.2lp.in/healthz` a cada 60 s (contrato: 200, corpo `OK`, sem autenticação).
- Desde a v1.1, a lista de alvos é configuração (`ESPORO_TARGETS`) e cada alvo tem **contrato próprio** (status esperado + trecho de corpo): Gossnab, Lauda, Gambi, Home Assistant, Trama, ntfy e Banca, cada um com máquina de estados e quórum próprios.
- 3 falhas seguidas = caiu; 2 sucessos seguidos = voltou. Log estruturado de cada transição. Desenho completo em `docs/dev/contrato-sonda.md`.

## Canais de alerta

Nenhum canal é confiável sozinho; alerta crítico sai por todos, com emissor único por canal escolhido pelo quórum:

1. Home Assistant — canal principal em casa (mora no obizero).
2. Lauda — e-mail em Markdown (mora no obizero).
3. smtp2go → caixa externa — envio direto dos esporos, fecha o circuito sem o Lauda.
4. ntfy (autohospedado no obione) — push no Android.
5. Bot de Telegram — segundo push, por caminho independente.

Credenciais reais entram só por variáveis de ambiente na implantação; nada de segredo neste repositório.

## Política de alerta

- Um aviso ao cair, um ao voltar, lembrete só se a queda durar horas.
- Janela de silêncio configurável (22h–06h): o registro do incidente é imediato, a entrega espera e é empurrada ao fim da janela.
- Anúncio por voz é camada futura (Iransé), nunca fundação.

## Contêiner

O Esporo roda em contêiner OCI: `Dockerfile` multi-stage (builder Rust, runtime mínimo), processo como usuário não-root, `EXPOSE 8471` e healthcheck em `/healthz`. Um contêiner por obi, identidade por configuração — desenho em `docs/dev/conteiner.md`; a stack de implantação mora no tulipa-infra.

## Licença

Código: GPL-3.0 — ver `LICENSE`. Mídia (banner em `site/assets/`): CC-BY-SA-4.0 — ver `LICENSE-MEDIA`.

---

Desenvolvido com autonomia tecnológica travesti por [lumen.pink](https://lumen.pink).
