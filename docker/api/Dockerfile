FROM rust:1-bookworm

WORKDIR /app
COPY backend /app/backend
WORKDIR /app/backend

RUN cargo build --bin api

CMD ["cargo", "run", "--bin", "api"]

