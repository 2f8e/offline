FROM rust:1.100-slim-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential && rm -rf /var/lib/apt/lists/*
WORKDIR /src/server
# The dependencies in a layer of their own, so that a change to the server does not compile them again.
COPY server/Cargo.toml server/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' | tee src/main.rs build.rs && touch src/lib.rs && cargo build --release --locked && rm -rf src build.rs
COPY engine /src/engine
COPY server ./
RUN touch build.rs src/lib.rs src/main.rs && cargo build --release --locked && cp target/release/offline /offline

FROM debian:trixie-slim
LABEL org.opencontainers.image.source=https://github.com/2f8e/offline org.opencontainers.image.licenses=MIT
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 1000 --no-create-home --home-dir /app offline \
    && install -d -o offline -g offline /data
WORKDIR /app
COPY --from=build /offline /usr/local/bin/offline
COPY server/public public
COPY server/resources/views resources/views
ENV APP_NAME=Offline APP_ENV=production APP_DEBUG=false APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 SERVER_PORT=8000 SERVER_SHUTDOWN_TIMEOUT=30 \
    LOG_CHANNEL=stderr LOG_LEVEL=info \
    OFFLINE_DATA=/data DB_CONNECTION=sqlite \
    DATABASE_URL="sqlite:///data/offline.sqlite?mode=rwc&journal_mode=wal&synchronous=normal" \
    SESSION_DRIVER=database CACHE_STORE=memory QUEUE_CONNECTION=sync BROADCAST_CONNECTION=log FILESYSTEM_DISK=local MAIL_MAILER=log
USER offline
VOLUME /data
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD ["offline", "health"]
ENTRYPOINT ["offline"]
CMD ["start"]
