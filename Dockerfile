# carbem MCP server (mcp/carbem-mcp), stdio. Run with `docker run -i --rm carbem-mcp`.
# Built from the repository root because the server depends on the carbem crate by path.

FROM rust:1.94-slim AS builder
# pyo3 (pulled in by carbem's Python bindings) needs an interpreter at build time.
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY Cargo.toml README.md ./
COPY src ./src
COPY mcp/carbem-mcp ./mcp/carbem-mcp
RUN cargo build --release --locked --manifest-path mcp/carbem-mcp/Cargo.toml

FROM debian:trixie-slim
# reqwest's rustls verifier uses the system trust store.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home carbem

COPY --from=builder /build/mcp/carbem-mcp/target/release/carbem-mcp /usr/local/bin/carbem-mcp

USER carbem
ENTRYPOINT ["/usr/local/bin/carbem-mcp"]
