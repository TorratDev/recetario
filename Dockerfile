# syntax=docker/dockerfile:1

FROM rust:1.90-bookworm AS build
WORKDIR /src

RUN rustup target add wasm32-unknown-unknown && cargo install wasm-pack --locked

COPY Cargo.toml ./
COPY crates ./crates

RUN wasm-pack build --target web --out-dir ../../target/site/pkg --out-name recetario-web crates/web -- --no-default-features --features hydrate \
    && cp target/site/pkg/recetario-web_bg.wasm target/site/pkg/recetario-web.wasm \
    && cargo build --release -p recetario-server

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app

COPY --from=build /src/target/release/recetario-server ./recetario-server
COPY --from=build /src/target/site ./site

VOLUME ["/app/data"]

ENV DATABASE_URL=sqlite:///app/data/recetario.db
ENV SITE_ROOT=/app/site
ENV PORT=8080

EXPOSE 8080
USER nonroot:nonroot

ENTRYPOINT ["./recetario-server"]
