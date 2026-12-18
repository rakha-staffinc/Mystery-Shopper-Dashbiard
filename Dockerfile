# Vercel builds this file (Container preset, see vercel.json) and sends traffic to $PORT (80).
# It works the same with plain Docker: docker build -t msiqos . && docker run -p 8080:80 --env-file .env msiqos

# 1. Frontend assets (Inertia + React, built with Vite Plus)
FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN npm ci --no-audit --no-fund
COPY vite.config.ts tsconfig.json ./
COPY resources ./resources
RUN npm run build

# 2. Rust release build, with dependencies cached in their own layer
FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release --bin msiqos-dashboard

# 3. Runtime: the binary plus the directories it reads while running
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=builder /app/target/release/msiqos-dashboard /app/server
COPY public ./public
COPY --from=assets /app/public/build ./public/build
COPY resources/views ./resources/views
COPY --chown=nonroot:nonroot storage ./storage
ENV APP_NAME="IQOS Mystery Shopping" \
    APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    INERTIA_SSR=false \
    SESSION_DRIVER=cookie \
    CACHE_STORE=memory \
    SERVER_HOST=0.0.0.0 \
    PORT=80
EXPOSE 80
ENTRYPOINT ["/app/server"]
