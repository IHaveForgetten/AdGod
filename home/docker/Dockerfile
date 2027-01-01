# syntax=docker/dockerfile:1.7

# Stage 1: Bundle embedded Web UI with Python + esbuild (works on amd64 & arm64)
FROM --platform=$BUILDPLATFORM alpine:3.21 AS frontend
RUN apk add --no-cache python3 esbuild
WORKDIR /src/web
COPY web/build.py web/index.html web/favicon.svg ./
COPY web/src ./src
RUN python3 build.py

# Stage 2: Build static Rust binary (musl) for target platform
FROM rust:alpine AS builder
ARG CARGO_FEATURES=""
RUN apk add --no-cache musl-dev gcc g++ cmake make perl pkgconfig
WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY assets ./assets
COPY src ./src
COPY --from=frontend /src/web/dist ./web/dist

ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static" \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static"
RUN TARGET="$(rustc -vV | sed -n 's/^host: //p')" && \
    if [ -n "$CARGO_FEATURES" ]; then \
      cargo build --release --locked --target "$TARGET" --no-default-features --features "$CARGO_FEATURES"; \
    else \
      cargo build --release --locked --target "$TARGET"; \
    fi && \
    cp "target/${TARGET}/release/adgod-home" /tmp/adgod-home

# Stage 3: Minimal runtime image
FROM alpine:3.21
RUN apk add --no-cache ca-certificates tzdata curl \
 && mkdir -p /opt/adgod-home/work /opt/adgod-home/conf

COPY --from=builder /tmp/adgod-home /usr/local/bin/adgod-home

ENV TZ=Asia/Shanghai

# DNS (UDP/TCP), Web/DoH (HTTP/HTTPS), DoT (TCP), DoQ (UDP), Setup Wizard
EXPOSE 53/tcp 53/udp 80/tcp 443/tcp 853/tcp 853/udp 3000/tcp

VOLUME ["/opt/adgod-home/conf", "/opt/adgod-home/work"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD sh -c 'curl -fsS http://127.0.0.1:3000/api/v1/info >/dev/null || curl -fsS http://127.0.0.1:80/api/v1/info >/dev/null || exit 1'

ENTRYPOINT ["/usr/local/bin/adgod-home"]
CMD ["--config", "/opt/adgod-home/conf/AdGodHome.yaml", "--work-dir", "/opt/adgod-home/work"]
