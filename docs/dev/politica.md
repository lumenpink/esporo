# Política de alerta

Documento permanente do Esporo (ticket #10, decisão da Lumen em
2026-12-14).

## Regras

- Alerta confirmado pelo quórum gera **um** aviso ao cair e
  **um** ao voltar. Nada de aviso por ciclo de sondagem.
- Queda longa gera **lembrete** a cada intervalo configurável
  (`ESPORO_REMINDER_SECS`, padrão 4 h), nunca por minuto.
- **Janela de silêncio configurável** (padrão 22h–06h,
  `ESPORO_SILENCE_START`/`ESPORO_SILENCE_END`): o registro do
  incidente é imediato; só a **entrega** espera. Ao fim da
  janela, os retidos são empurrados em ordem, e essa entrega
  reinicia o relógio do lembrete.
- Horário local = UTC + `ESPORO_UTC_OFFSET_MIN` (padrão -180,
  America/Sao_Paulo). Sem banco de fusos no domínio.
- Anúncio por voz é camada futura (Iransé) e é o único canal
  que respeitaria a janela por natureza; nesta política, todos
  os canais de texto seguem a mesma regra.

## Despacho

- Alerta crítico sai por **todos os canais ao mesmo tempo**.
- Dentro de cada canal, **um único emissor**: o quórum escolhe
  o primeiro nó vivo na ordem canônica; se esse nó silenciar, o
  próximo ciclo escolhe o seguinte (failover natural).
- Falha de um canal é registrada e não bloqueia os demais.
