# Build
FROM rust:1-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build
COPY . .
RUN cargo build --release --bin server

# Runtime
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --uid 1000 appuser

WORKDIR /usr/local/bin/rust-app
COPY --from=builder /build/target/release/server ./server

RUN chown -R appuser:appuser /usr/local/bin/rust-app

USER appuser
EXPOSE 8080

CMD ["./server"]
