# One image with everything: the Next.js site is built to static files and
# served by the Rust backend, so the whole game is a single web service.

# 1. Build the frontend to plain HTML/JS (out/)
FROM node:22-alpine AS front
WORKDIR /front
COPY blindtest-front/package.json blindtest-front/package-lock.json ./
RUN npm ci
COPY blindtest-front/ ./
RUN npm run build

# 2. Build the backend
FROM rust:1-slim-bookworm AS back
WORKDIR /back
# Dependencies first, with empty sources, so they are only rebuilt when they change
COPY blindtest-back-rs/Cargo.toml blindtest-back-rs/Cargo.lock ./
RUN mkdir src && touch src/lib.rs && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked
COPY blindtest-back-rs/src ./src
# Newer timestamps make cargo replace the empty build
RUN touch src/lib.rs src/main.rs && cargo build --release --locked

# 3. Small runtime image (same Debian version as the build)
FROM debian:bookworm-slim
WORKDIR /app
COPY --from=back /back/target/release/blindtest ./
COPY --from=front /front/out ./static
USER nobody
EXPOSE 7070
CMD ["./blindtest"]
