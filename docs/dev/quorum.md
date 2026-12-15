# Heartbeat cruzado, quórum e classificação

Documento permanente do Esporo.

## Heartbeat

- Cada esporo expõe `GET /heartbeat` (porta configurável) com
  `{node, ts, up}`: identidade, instante e a visão local do alvo.
- Os pares são lidos a cada ciclo de sondagem. Heartbeat com mais
  de 90 s é silêncio (TTL configurado em `quorum.rs`).

## Quórum 2 de 3

- Observações por nó: `Up`, `Down` ou sem leitura.
- 2+ votos `Down` → queda confirmada; 2+ votos `Up` → de pé
  confirmado; um único voto `Down` contra 2 `Up` é divergência
  solitária: o suspeito é o observador, não o serviço.
- Menos de 2 votos = indeterminado: nada se afirma.
- O `VerdictTracker` só emite evento nas bordas confirmadas
  (sobe/desce), nunca a cada ciclo.

## Classificação

- Queda confirmada + heartbeat do host do alvo vivo → **serviço**.
- Queda confirmada + host do alvo mudo → **host**.
- Divergência solitária → **observador**.

## Emissor único

O quórum escolhe um emissor por canal (primeiro nó vivo na ordem
canônica); se o envio falhar, o próximo assume (failover). A
política de quando enviar é do ticket #10.
