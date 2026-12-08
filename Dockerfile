# syntax=docker/dockerfile:1
# Multi-stage build: compile with the full Rust toolchain, ship only the binary.
# cargo-chef caches the dependency build in its own layer, so a code-only change
# rebuilds in seconds instead of recompiling every crate.

FROM lukemathwalker/cargo-chef:latest-rust-100 AS chef

WORKDIR /app

# 1. reduce the workspace to a recipe
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

#2. build dependencies from the recipe (cached until Cargo.toml/Cargo.lock change),
#    then the app itself.
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .

# check query! macros against the saved `.sqlx/` data instead of a live database
ENV SQLX_OFFLINE=true
RUN cargo build --release --locked --bin portfolio-api

#3. Runtime: distroless = glibc + libgcc, no shell or package manager.
#    `nonroot` runs as uid 65532. TLS uses rustls + webpki-roots, so no OpenSSL or CA package needed.
FROM gcr.io/distroless/cc-debian13:nonroot AS Runtime
COPY --from=builder /app/target/release/portfolio-api /usr/local/bin/portfolio-api
EXPOSE 8081
ENV APP_LOG__FORMAT=json
ENTRYPOINT [ "/usr/local/bin/portfolio" ]