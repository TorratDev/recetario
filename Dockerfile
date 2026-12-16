# syntax=docker/dockerfile:1

FROM rust:1.90-bookworm AS build
WORKDIR /src

COPY Cargo.toml ./
COPY crates ./crates

RUN cargo build --release -p recetario-server

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app

COPY --from=build /src/target/release/recetario-server ./recetario-server

VOLUME ["/app/data"]

ENV DATABASE_URL=sqlite:///app/data/recetario.db
ENV PORT=8080

EXPOSE 8080
USER nonroot:nonroot

ENTRYPOINT ["./recetario-server"]
