FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/target/release/kin_agri_tech /app/kin_agri_tech
COPY frontend /app/frontend
ENV FRONTEND_DIR=/app/frontend
CMD ["/app/kin_agri_tech"]
