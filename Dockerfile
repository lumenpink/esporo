FROM rust:1-bookworm AS builder

WORKDIR /src
COPY . .

RUN cargo build --release --bin esporo

FROM debian:bookworm-slim

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 -s /usr/sbin/nologin esporo

COPY --from=builder /src/target/release/esporo /usr/local/bin/esporo

USER 1000:1000
EXPOSE 8471

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8471/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/esporo"]
