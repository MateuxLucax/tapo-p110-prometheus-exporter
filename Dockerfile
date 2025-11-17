FROM rust:1.88-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release

FROM alpine:latest

RUN apk add --no-cache ca-certificates

COPY --from=builder /app/target/release/tapo-p110-prometheus-exporter /usr/local/bin/tapo-exporter

EXPOSE 9100

CMD ["tapo-exporter"]
