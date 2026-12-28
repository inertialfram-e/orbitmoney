# Multi-stage build for OrbitMoney (zero external crate dependencies)
FROM rust:1.83-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends libsqlite3-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml build.rs ./
COPY src ./src
COPY static ./static

RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    libsqlite3-0 curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/orbitmoney /usr/local/bin/orbitmoney

RUN mkdir -p /data
ENV ORBITMONEY_HOST=0.0.0.0
ENV ORBITMONEY_PORT=8080
ENV ORBITMONEY_DB=/data/orbitmoney.db

EXPOSE 8080
VOLUME ["/data"]

CMD ["orbitmoney"]
