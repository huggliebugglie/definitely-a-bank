FROM rust:1.82-slim as builder

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    librdkafka-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/app
COPY . .

RUN cargo build --release --bin api

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    libssl3 \
    librdkafka1 \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /usr/src/app/target/release/api /app/core-banking-api

EXPOSE 8080

CMD ["./core-banking-api"]