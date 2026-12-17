# Heartbeat cruzado, quórum e classificação

Documento permanente do Esporo.

## Heartbeat

- Cada esporo expõe `GET /heartbeat` (porta configurável) com
  `{node, ts, up, targets}`: identidade, instante, a visão local
  agregada e o **mapa de estado por alvo** (`nome -> up/down`),
  desde a v1.1 (ticket #28).
- `up` (agregado) é o estado do alvo primário — o primeiro da
  lista configurada, que no legado é o `gossnab`.
- Os pares são lidos a cada ciclo de sondagem. Heartbeat com mais
  de 90 s é silêncio (TTL configurado em `quorum.rs`).

### Transição entre formatos

Na janela em que os três nós ainda não subiram juntos na v1.1, a
leitura é tolerante: heartbeat antigo (sem `targets`) é lido como
o estado do alvo `gossnab` a partir do campo `up`. Heartbeat novo
sem um alvo no mapa = sem leitura pra aquele alvo (`None`), nunca
um chute.

## Quórum 2 de 3 — por alvo

- Observações por nó e **por alvo**: `Up`, `Down` ou sem leitura.
  Cada alvo tem o seu quórum e o seu `VerdictTracker`: a queda de
  um alvo não vaza pro veredito de outro.
- 2+ votos `Down` → queda confirmada; 2+ votos `Up` → de pé
  confirmado; um único voto `Down` contra 2 `Up` é divergência
  solitária: o suspeito é o observador, não o serviço.
- Menos de 2 votos = indeterminado: nada se afirma.
- O `VerdictTracker` só emite evento nas bordas confirmadas
  (sobe/desce), nunca a cada ciclo.

## Classificação

- Queda confirmada + heartbeat do host **do alvo** vivo → **serviço**.
- Queda confirmada + host do alvo mudo → **host**.
- Divergência solitária → **observador**.
- Alvo de **hospedeiro externo** (fora do conjunto de nós, ex.:
  Banca na Cloudflare) nunca classifica como queda de host: queda
  confirmada dele é **serviço** (incidente de terceiro), porque
  não há host nosso pra culpar.

## Emissor único

O quórum escolhe um emissor por canal (primeiro nó vivo na ordem
canônica); se o envio falhar, o próximo assume (failover). A
política de quando enviar é do ticket #10; os alertas nomeiam o
alvo e o lembrete de queda longa é por alvo.
