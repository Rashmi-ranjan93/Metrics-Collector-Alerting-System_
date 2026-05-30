# ── Stage 1: Build Rust parser ──────────────────────────────────────────────
FROM rust:1.78-alpine AS rust-builder

RUN apk add --no-cache musl-dev

WORKDIR /app
COPY rust-parser/Cargo.toml rust-parser/Cargo.lock* ./
# Pre-cache deps with dummy main
RUN mkdir src && echo 'fn main() {}' > src/main.rs
RUN cargo build --release 2>/dev/null || true
RUN rm src/main.rs

# Real build
COPY rust-parser/src ./src
RUN cargo build --release

# ── Stage 2: Build Go aggregator ────────────────────────────────────────────
FROM golang:1.22-alpine AS go-builder

RUN apk add --no-cache git ca-certificates

WORKDIR /app
COPY go-aggregator/go.mod go-aggregator/go.sum* ./
RUN go mod download

COPY go-aggregator/ .
RUN CGO_ENABLED=0 GOOS=linux go build -ldflags="-w -s" \
    -o /bin/aggregator ./cmd/aggregator

# ── Stage 3: Combined runtime image ─────────────────────────────────────────
FROM alpine:3.20

RUN apk add --no-cache ca-certificates

COPY --from=rust-builder /app/target/release/log-parser /usr/local/bin/log-parser
COPY --from=go-builder   /bin/aggregator                /usr/local/bin/aggregator

# Pipeline wrapper script
COPY docker/entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh

RUN addgroup -S appgroup && adduser -S appuser -G appgroup
USER appuser

WORKDIR /data

ENTRYPOINT ["/entrypoint.sh"]
