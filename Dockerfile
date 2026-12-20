# syntax=docker/dockerfile:1
FROM rust:1.100.1-bookworm AS rust
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY math/Cargo.toml ./math/
COPY engine/Cargo.toml ./engine/
COPY backend/Cargo.toml ./backend/
RUN mkdir -p math/src engine/src backend/src && touch math/src/lib.rs engine/src/lib.rs backend/src/main.rs && cargo fetch --locked
COPY math/src ./math/src

FROM rust AS server-build
COPY engine/src ./engine/src
COPY rules/events.json rules/bots.json ./rules/
COPY rules/bots/patterns.json rules/bots/ratings.json ./rules/bots/
COPY backend/src ./backend/src
# An archive or a checkout of an earlier commit can have older mtimes than
# the previous build in the shared target cache. Refresh local dependencies
# when this layer changes so Cargo cannot reuse a stale server executable.
RUN --mount=type=cache,target=/app/target,sharing=locked \
    find backend/src engine/src math/src rules -type f -exec touch {} + && \
    cargo build --release --locked -p qk-server -j 2 && cp target/release/qk-server /qk-server

FROM debian:bookworm-slim AS backend
COPY --from=server-build /qk-server /usr/local/bin/qk-server
ENV QK_BIND=0.0.0.0:34157
USER 65534:65534
EXPOSE 34157
CMD ["qk-server"]

FROM rust AS wasm
RUN rustup target add wasm32-unknown-unknown && cargo build --release --locked --target wasm32-unknown-unknown -p qk-math -j 1

FROM node:24.21.0-bookworm-slim AS compiler
WORKDIR /app/rules
COPY rules/package*.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --ignore-scripts && \
    install -d -o 65534 -g 65534 -m 0700 /run/qk-compiler
COPY rules/compiler ./compiler
COPY rules/bots/sdk.ts ./bots/sdk.ts
COPY frontend/src/rules/events/sdk.as /app/frontend/src/rules/events/sdk.as
ENV QK_COMPILER_SOCKET=/run/qk-compiler/compiler.sock
USER 65534:65534
CMD ["node", "compiler/server.mjs"]

FROM node:24.21.0-bookworm-slim AS ui
WORKDIR /app/frontend
COPY frontend/package*.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY frontend/ ./
COPY rules/presets/ /app/rules/presets/
COPY rules/bots/ /app/rules/bots/
COPY --from=wasm /app/target/wasm32-unknown-unknown/release/qk_math.wasm public/qk_math.wasm
ARG VITE_FEATURES=""
# Vite preserves the source mode of public assets. nginx workers must be
# able to serve them even from a checkout made with a restrictive umask.
RUN VITE_FEATURES="$VITE_FEATURES" npm run build && chmod -R a+rX dist

FROM nginx:stable-alpine AS frontend
COPY deploy/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=ui /app/frontend/dist /usr/share/nginx/html
EXPOSE 8080
